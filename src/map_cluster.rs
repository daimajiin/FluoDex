//! Screen-space clustering of visible geographic markers.
//!
//! The inputs are rebuilt from geographic coordinates for each map frame,
//! so zooming changes the grouping without modifying stored localities.

#[derive(Debug)]
pub struct ScreenCluster {
    pub x: f32,
    pub y: f32,
    pub specimen_ids: Vec<i64>,
    pub exact_count: usize,
    pub approximate_count: usize,
    pub location_count: usize,
}

impl ScreenCluster {
    pub fn new(x: f32, y: f32, specimen_ids: Vec<i64>, approximate: bool) -> Self {
        let count = specimen_ids.len();
        Self {
            x, y, specimen_ids,
            exact_count: if approximate { 0 } else { count },
            approximate_count: if approximate { count } else { 0 },
            location_count: 1,
        }
    }

    pub fn radius(&self) -> f32 {
        let digits = self.specimen_ids.len().to_string().len() as f32;
        let base = (10.0 + digits * 1.4).clamp(11.5, 17.0);
        if self.location_count > 1 { base + 2.0 } else { base }
    }

    pub fn halo_radius(&self) -> f32 { self.radius() + 5.0 }

    /// A focused specimen remains selected even as its screen cluster changes.
    pub fn contains_specimen(&self, specimen_id: Option<i64>) -> bool {
        specimen_id.map_or(false, |id| self.specimen_ids.contains(&id))
    }

    fn overlaps(&self, other: &Self) -> bool {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let threshold = self.halo_radius() + other.halo_radius() + 2.0;
        dx * dx + dy * dy < threshold * threshold
    }

    fn merge(&mut self, mut other: Self) {
        let a = self.location_count as f32;
        let b = other.location_count as f32;
        self.x = (self.x * a + other.x * b) / (a + b);
        self.y = (self.y * a + other.y * b) / (a + b);
        self.location_count += other.location_count;
        self.exact_count += other.exact_count;
        self.approximate_count += other.approximate_count;
        self.specimen_ids.append(&mut other.specimen_ids);
    }
}

/// Merge overlapping markers, rechecking after every center/radius change.
/// The result has no overlapping halos; every input specimen is kept once.
pub fn cluster_markers(mut markers: Vec<ScreenCluster>) -> Vec<ScreenCluster> {
    // Stable ordering makes the outcome independent of database row order.
    markers.sort_by(|a, b| a.x.total_cmp(&b.x)
        .then_with(|| a.y.total_cmp(&b.y))
        .then_with(|| a.specimen_ids.cmp(&b.specimen_ids)));
    let mut clusters: Vec<ScreenCluster> = Vec::new();
    for mut marker in markers {
        // Restart the search after merging: the centroid may move into another
        // marker's halo, and extra count digits can increase the radius.
        while let Some(index) = clusters.iter().position(|other| marker.overlaps(other)) {
            marker.merge(clusters.remove(index));
        }
        marker.specimen_ids.sort_unstable();
        clusters.push(marker);
    }
    clusters
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(x: f32, y: f32, id: i64, approx: bool) -> ScreenCluster {
        ScreenCluster::new(x, y, vec![id], approx)
    }

    #[test]
    fn nearby_merge_and_separate_at_higher_zoom() {
        let low = cluster_markers(vec![m(100.0, 100.0, 1, false), m(110.0, 100.0, 2, false)]);
        assert_eq!(low.len(), 1);
        assert_eq!(low[0].specimen_ids, vec![1, 2]);
        assert_eq!(low[0].location_count, 2);
        assert_eq!(low[0].x, 105.0);
        let high = cluster_markers(vec![m(100.0, 100.0, 1, false), m(180.0, 100.0, 2, false)]);
        assert_eq!(high.len(), 2);
    }

    #[test]
    fn focus_follows_specimen_when_clusters_merge_and_split() {
        let low = cluster_markers(vec![m(100.0, 100.0, 1, false), m(110.0, 100.0, 2, true)]);
        assert_eq!(low.len(), 1);
        assert!(low[0].contains_specimen(Some(2)));
        assert!(!low[0].contains_specimen(None));
        assert!(!low[0].contains_specimen(Some(99)));
        let high = cluster_markers(vec![m(100.0, 100.0, 1, false), m(180.0, 100.0, 2, true)]);
        assert_eq!(high.len(), 2);
        assert_eq!(high.iter().filter(|c| c.contains_specimen(Some(2))).count(), 1);
        let focused = high.iter().find(|c| c.contains_specimen(Some(2))).unwrap();
        assert_eq!(focused.specimen_ids, vec![2]);
        assert_eq!(focused.approximate_count, 1);
    }

    #[test]
    fn mixed_group_preserves_counts_and_members() {
        let groups = cluster_markers(vec![
            ScreenCluster::new(0.0, 0.0, vec![4, 2], true),
            ScreenCluster::new(5.0, 5.0, vec![3, 1, 5], false),
        ]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].specimen_ids, vec![1, 2, 3, 4, 5]);
        assert_eq!((groups[0].exact_count, groups[0].approximate_count), (3, 2));
    }

    #[test]
    fn colocated_specimens_remain_one_location() {
        let groups = cluster_markers(vec![ScreenCluster::new(10.0, 10.0, vec![1, 2, 3], false)]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].location_count, 1);
        assert_eq!(groups[0].specimen_ids.len(), 3);
    }

    #[test]
    fn dense_groups_do_not_overlap_and_keep_all_specimens() {
        let groups = cluster_markers((0..200).map(|i| {
            m((i % 20) as f32 * 13.0, (i / 20) as f32 * 15.0, i, i % 3 == 0)
        }).collect());
        let mut ids: Vec<_> = groups.iter().flat_map(|g| g.specimen_ids.iter().copied()).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..200).collect::<Vec<i64>>());
        for (i, a) in groups.iter().enumerate() {
            for b in &groups[i + 1..] { assert!(!a.overlaps(b)); }
        }
    }
}
