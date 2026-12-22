//! Collection-local mineral co-occurrence graph. No catalogue or DB writes.
use crate::model::Specimen;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, PartialEq, Eq)]
struct MineralNode {
    key: String,
    name: String,
    specimens: Vec<i64>,
}

#[derive(Debug, PartialEq, Eq)]
struct MineralEdge {
    a: usize,
    b: usize,
    count: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Graph {
    nodes: Vec<MineralNode>,
    edges: Vec<MineralEdge>,
}

fn mineral_key(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Graph {
    fn from_specimens(specimens: &[Specimen]) -> Self {
        let mut names: BTreeMap<String, MineralNode> = BTreeMap::new();
        let mut pairs: BTreeMap<(String, String), usize> = BTreeMap::new();
        for specimen in specimens {
            // A mineral is counted once per specimen even when it appears in
            // both the primary and secondary fields. Additional names and
            // varieties are descriptors, not separate associated minerals.
            let mut in_sample = BTreeMap::new();
            for name in std::iter::once(&specimen.mineral_name).chain(specimen.secondary_minerals.iter()) {
                let key = mineral_key(name);
                if !key.is_empty() {
                    in_sample.entry(key).or_insert_with(|| name.split_whitespace().collect::<Vec<_>>().join(" "));
                }
            }
            for (key, name) in &in_sample {
                let node = names.entry(key.clone()).or_insert_with(|| MineralNode {
                    key: key.clone(), name: name.clone(), specimens: Vec::new(),
                });
                node.specimens.push(specimen.id);
            }
            let keys: Vec<_> = in_sample.keys().collect();
            for (i, a) in keys.iter().enumerate() {
                for b in keys.iter().skip(i + 1) {
                    *pairs.entry((a.as_str().to_owned(), b.as_str().to_owned())).or_default() += 1;
                }
            }
        }
        let mut nodes: Vec<_> = names.into_values().collect();
        nodes.sort_by(|a,b| b.specimens.len().cmp(&a.specimens.len()).then_with(|| a.key.cmp(&b.key)));
        let index: BTreeMap<&str, usize> = nodes.iter().enumerate().map(|(i,node)| (node.key.as_str(),i)).collect();
        let edges = pairs.into_iter().map(|((a,b),count)| {
            let (a,b) = (index[a.as_str()], index[b.as_str()]);
            MineralEdge {a:a.min(b), b:a.max(b), count}
        }).collect();
        Self { nodes, edges }
    }

    /// Keep the query matches AND their immediate neighbors so that searching
    /// for one mineral still shows its associations, not an isolated label.
    fn visible(&self, query: &str) -> Vec<usize> {
        if query.is_empty() { return (0..self.nodes.len()).collect(); }
        let matches: BTreeSet<_> = self.nodes.iter().enumerate()
            .filter(|(_,n)| n.key.contains(query)).map(|(i,_)| i).collect();
        let mut visible = matches.clone();
        for edge in &self.edges {
            if matches.contains(&edge.a) || matches.contains(&edge.b) {
                visible.insert(edge.a);
                visible.insert(edge.b);
            }
        }
        visible.into_iter().collect()
    }
}

fn label_size(count: usize, largest: usize) -> f32 {
    if largest <= 1 { 18.0 }
    else { 14.0 + 25.0 * (count.max(1) as f32).ln() / (largest as f32).ln() }
}

fn edge_width(count: usize, largest: usize) -> f32 {
    if largest <= 1 { 1.0 }
    else { 0.9 + 4.5 * (count.max(1) as f32).ln() / (largest as f32).ln() }
}

#[derive(Debug)]
struct PlacedNode {
    index: usize,
    pos: Vec2,
    size: Vec2,
    font: f32,
}

#[derive(Debug)]
struct Layout {
    nodes: Vec<PlacedNode>,
    bounds: Rect,
}

impl Layout {
    fn build(graph: &Graph, query: &str, painter: &egui::Painter) -> Self {
        let visible = graph.visible(query);
        let max_count = graph.nodes.first().map_or(1, |n| n.specimens.len());
        let mut nodes: Vec<_> = visible.iter().map(|&index| {
            let n = &graph.nodes[index];
            let font = label_size(n.specimens.len(), max_count);
            let galley = painter.layout_no_wrap(n.name.clone(), FontId::proportional(font), Color32::WHITE);
            PlacedNode {index, pos: Vec2::ZERO, size: galley.size() + Vec2::new(22.0, 15.0), font}
        }).collect();
        if nodes.is_empty() { return Self { nodes, bounds: Rect::NOTHING }; }

        // Stable, irregular starting positions (golden-angle spiral).
        for (i,n) in nodes.iter_mut().enumerate() {
            let angle = i as f32 * 2.399963;
            let radius = 65.0 * (i as f32).sqrt();
            n.pos = Vec2::new(angle.cos() * radius * 1.3, angle.sin() * radius);
        }

        // Force-directed layout for normal collections. Bound the quadratic
        // relaxation work; very large graphs use non-overlapping packed rows.
        if nodes.len() <= 240 {
            let local: BTreeMap<usize, usize> = nodes.iter().enumerate().map(|(i,n)|(n.index,i)).collect();
            let links: Vec<_> = graph.edges.iter().filter_map(|e| {
                Some((*local.get(&e.a)?, *local.get(&e.b)?, e.count))
            }).collect();
            for step in 0..110 {
                let mut forces = vec![Vec2::ZERO; nodes.len()];
                for i in 0..nodes.len() {
                    for j in i+1..nodes.len() {
                        let delta = nodes[j].pos - nodes[i].pos;
                        let distance = delta.length().max(1.0);
                        let unit = if delta.length_sq() < 0.01 { Vec2::new(1.0,0.0) } else { delta / distance };
                        let mut force = unit * (24000.0 / (distance * distance).max(400.0));
                        let overlap = (nodes[i].size + nodes[j].size) * 0.5
                            + Vec2::new(11.0, 10.0) - Vec2::new(delta.x.abs(), delta.y.abs());
                        if overlap.x > 0.0 && overlap.y > 0.0 {
                            if overlap.x < overlap.y {
                                force.x += overlap.x * 0.6 * if delta.x >= 0.0 {1.0} else {-1.0};
                            } else {
                                force.y += overlap.y * 0.6 * if delta.y >= 0.0 {1.0} else {-1.0};
                            }
                        }
                        forces[i] -= force;
                        forces[j] += force;
                    }
                }
                for &(a,b,count) in &links {
                    let delta = nodes[b].pos - nodes[a].pos;
                    let distance = delta.length().max(1.0);
                    let desired = 55.0 + (nodes[a].size.x + nodes[b].size.x) * 0.28;
                    let strength = 0.024 * (1.0 + (count as f32).ln()).min(4.0);
                    let force = delta / distance * (distance - desired) * strength;
                    forces[a] += force;
                    forces[b] -= force;
                }
                let cap = 16.0 - 12.0 * step as f32 / 110.0;
                for (n,force) in nodes.iter_mut().zip(forces) {
                    let force = force - n.pos * 0.003;
                    n.pos += force * (cap / force.length().max(cap));
                }
            }
            // Final collision pass: the most frequent names keep their
            // preferred position; later labels move to the nearest free slot.
            let mut occupied: Vec<Rect> = Vec::new();
            for n in &mut nodes {
                let original = n.pos;
                let padded = n.size + Vec2::splat(9.0);
                let mut placed = false;
                for attempt in 0..1800 {
                    let angle = attempt as f32 * 2.399963;
                    let radius = 10.0 * (attempt as f32).sqrt();
                    let candidate = original + Vec2::new(angle.cos() * radius, angle.sin() * radius);
                    let rect = Rect::from_center_size(Pos2::new(candidate.x,candidate.y), padded);
                    if occupied.iter().all(|other| !other.intersects(rect)) {
                        n.pos = candidate;
                        occupied.push(rect);
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    let right = occupied.iter().map(|r|r.max.x).fold(0.0_f32,f32::max);
                    n.pos = Vec2::new(right + padded.x * 0.5 + 12.0, original.y);
                    occupied.push(Rect::from_center_size(Pos2::new(n.pos.x,n.pos.y),padded));
                }
            }
        } else {
            let area: f32 = nodes.iter().map(|n|(n.size.x+18.0)*(n.size.y+18.0)).sum();
            let width = (area * 1.6).sqrt().max(480.0);
            let (mut x,mut y,mut row_height) = (0.0,0.0,0.0_f32);
            for n in &mut nodes {
                if x > 0.0 && x + n.size.x > width {
                    x = 0.0; y += row_height + 18.0; row_height = 0.0;
                }
                n.pos = Vec2::new(x+n.size.x*0.5,y+n.size.y*0.5);
                x += n.size.x+18.0;
                row_height = row_height.max(n.size.y);
            }
        }
        let bounds = nodes.iter().map(|n| Rect::from_center_size(Pos2::new(n.pos.x,n.pos.y),n.size))
            .fold(Rect::NOTHING, |acc, r| acc.union(r));
        Self { nodes, bounds }
    }
}

#[derive(Default)]
pub struct MineralNetwork {
    graph: Option<Graph>,
    layout: Option<Layout>,
    query: String,
    selected: Option<usize>,
    zoom: f32,
    pan: Vec2,
}

impl MineralNetwork {
    pub fn invalidate(&mut self) {
        // Rebuild lazily following a successful DB reload; specimen IDs and
        // relationships cannot leak into a different collection.
        self.graph = None;
        self.layout = None;
        self.selected = None;
        self.reset_view();
    }

    fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, specimens: &[Specimen]) -> Option<i64> {
        if self.graph.is_none() {
            self.graph = Some(Graph::from_specimens(specimens));
            self.reset_view();
        }
        ui.heading(RichText::new("Minerals").size(26.0).strong());
        ui.label(RichText::new("Mineral frequency and associations within the active collection.").size(11.0).color(Color32::GRAY));
        ui.add_space(8.0);
        let mut query_changed = false;
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            query_changed |= ui.add_sized([220.0, 28.0], egui::TextEdit::singleline(&mut self.query)
                .hint_text("Find mineral and its associations…")).changed();
            if !self.query.is_empty() && ui.small_button("Clear").clicked() {
                self.query.clear();
                query_changed = true;
            }
            if ui.button("−").on_hover_text("Zoom out").clicked() { self.zoom = (self.zoom / 1.3).max(0.3); }
            if ui.button("+").on_hover_text("Zoom in").clicked() { self.zoom = (self.zoom * 1.3).min(16.0); }
            reset = ui.button("Fit graph").clicked();
        });
        if query_changed {
            self.layout = None;
            self.selected = None;
            self.reset_view();
        }
        if reset { self.reset_view(); }
        let query = mineral_key(&self.query);
        let graph = self.graph.as_ref().expect("graph initialized");
        if self.layout.is_none() {
            self.layout = Some(Layout::build(graph, &query, ui.painter()));
        }
        let layout = self.layout.as_ref().expect("layout initialized");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} minerals · {} associations · {} specimens",
                graph.nodes.len(),graph.edges.len(),specimens.len())).size(11.0).color(Color32::LIGHT_GRAY));
            if !query.is_empty() {
                ui.label(RichText::new(format!("{} shown",layout.nodes.len())).size(11.0).color(Color32::GRAY));
            }
        });
        ui.add_space(5.0);
        let detail_height = 148.0;
        let size = Vec2::new(ui.available_width().max(1.0), (ui.available_height()-detail_height-12.0).max(140.0));
        let (rect,response) = ui.allocate_exact_size(size,egui::Sense::click_and_drag());
        let painter = ui.painter().with_clip_rect(rect);
        let canvas = Color32::from_rgb(20,23,30);
        painter.rect_filled(rect,egui::Rounding::same(7.0),canvas);
        painter.rect_stroke(rect,egui::Rounding::same(7.0),Stroke::new(1.0,Color32::from_rgb(43,50,65)));
        if layout.nodes.is_empty() {
            let message = if graph.nodes.is_empty() {"Add specimens to see the mineral network."} else {"No matching mineral names."};
            painter.text(rect.center(),Align2::CENTER_CENTER,message,FontId::proportional(16.0),Color32::GRAY);
        } else {
            let bounds = layout.bounds;
            let fit = ((rect.width()-30.0).max(1.0)/bounds.width().max(1.0))
                .min((rect.height()-30.0).max(1.0)/bounds.height().max(1.0)).min(1.65).max(0.001);
            // Avoid generating enormous font atlas glyphs on small graphs.
            let max_zoom = (3.0 / fit).clamp(1.0, 16.0);
            self.zoom = self.zoom.clamp(0.3, max_zoom);
            if response.dragged() { self.pan += ui.input(|i|i.pointer.delta()); }
            if response.hovered() {
                let wheel = ui.input(|i|i.smooth_scroll_delta.y);
                if wheel.abs() > 0.01 {
                    let old = self.zoom;
                    self.zoom = (old*(wheel*0.0025).exp()).clamp(0.3,max_zoom);
                    if let Some(mouse) = ui.input(|i|i.pointer.hover_pos()) {
                        self.pan = mouse-rect.center()-(mouse-rect.center()-self.pan)*(self.zoom/old);
                    }
                }
            }
            let scale = fit*self.zoom;
            let center = bounds.center().to_vec2();
            let screen = |n: &PlacedNode| rect.center()+self.pan+(n.pos-center)*scale;
            let mut positions = vec![None;graph.nodes.len()];
            let mut hit = None;
            let pointer = ui.input(|i|i.pointer.hover_pos()).filter(|p|rect.contains(*p));
            for n in &layout.nodes {
                let p = screen(n);
                let r = Rect::from_center_size(p,n.size*scale);
                positions[n.index] = Some((p,r));
                if response.hovered() && pointer.is_some_and(|p|r.contains(p)) {hit = Some(n.index);}
            }
            if response.clicked() { self.selected = hit; }
            let focus = hit.or(self.selected);
            let max_edge = graph.edges.iter().map(|e|e.count).max().unwrap_or(1);
            let mut neighbors = BTreeSet::new();
            for e in &graph.edges {
                let (Some((a,_)),Some((b,_))) = (positions[e.a],positions[e.b]) else {continue;};
                let active = focus.is_some_and(|f| f==e.a || f==e.b);
                if active { neighbors.insert(e.a); neighbors.insert(e.b); }
                let alpha = if active {205} else if focus.is_some() {25} else {92};
                let color = Color32::from_rgba_unmultiplied(152,143,225,alpha);
                let width = edge_width(e.count,max_edge);
                painter.line_segment([a,b],Stroke::new(width,color));
            }
            for n in &layout.nodes {
                let Some((pos,label_rect)) = positions[n.index] else {continue;};
                if !rect.intersects(label_rect) {continue;}
                let node = &graph.nodes[n.index];
                let selected = focus == Some(n.index);
                let matched = !query.is_empty() && node.key.contains(&query);
                let muted = focus.is_some() && !selected && !neighbors.contains(&n.index);
                let fill = if selected {Color32::from_rgb(53,45,91)} else {canvas};
                painter.rect_filled(label_rect,egui::Rounding::same(5.0),fill);
                let color = if selected || matched {Color32::from_rgb(201,190,255)}
                    else if muted {Color32::from_rgb(109,115,130)} else {Color32::from_rgb(224,229,239)};
                // Keep the actual font proportional to the node weight. At
                // very small scales use a dot until the user zooms in.
                if n.font*scale >= 4.0 {
                    painter.text(pos,Align2::CENTER_CENTER,&node.name,FontId::proportional(n.font*scale),color);
                } else {
                    painter.circle_filled(pos, (n.font*scale*0.27).max(1.0),color);
                }
            }
            if let Some(i) = hit {
                let node = &graph.nodes[i];
                let relations = graph.edges.iter().filter(|e|e.a==i || e.b==i).count();
                response.clone().on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{} · {} specimens · {} associated minerals",node.name,node.specimens.len(),relations));
            }
        }
        ui.add_space(6.0);
        let mut chosen = None;
        let mut expand_for_selection = false;
        egui::Frame::group(ui.style()).fill(Color32::from_rgb(27,32,41)).show(ui, |ui| {
            ui.set_min_height(118.0);
            if let Some(i) = self.selected.filter(|i| *i<graph.nodes.len()) {
                let n=&graph.nodes[i];
                let mut associations: Vec<_> = graph.edges.iter().filter_map(|e| {
                    if e.a==i {Some((e.b,e.count))} else if e.b==i {Some((e.a,e.count))} else {None}
                }).collect();
                associations.sort_by(|a,b| b.1.cmp(&a.1).then_with(||graph.nodes[a.0].key.cmp(&graph.nodes[b.0].key)));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} · {} specimens",n.name,n.specimens.len())).strong().color(Color32::from_rgb(201,190,255)));
                    if ui.small_button("Clear selection").clicked() {self.selected=None;}
                });
                ui.columns(2,|cols| {
                    cols[0].label(RichText::new("Associated minerals · shared specimens").size(11.0).color(Color32::GRAY));
                    egui::ScrollArea::vertical().id_salt("network_associations").max_height(90.0).show(&mut cols[0],|ui| {
                        if associations.is_empty() {ui.label("No recorded associations.");}
                        for (other,count) in associations {
                            if ui.button(format!("{} · {}",graph.nodes[other].name,count)).clicked() {
                                self.selected=Some(other);
                                if !layout.nodes.iter().any(|n|n.index==other) {expand_for_selection = true;}
                            }
                        }
                    });
                    cols[1].label(RichText::new("Specimens · open card").size(11.0).color(Color32::GRAY));
                    egui::ScrollArea::vertical().id_salt("network_specimens").max_height(90.0).show(&mut cols[1],|ui| {
                        for s in specimens.iter().filter(|s|n.specimens.contains(&s.id)) {
                            let label = if s.specimen_code.is_empty() {s.mineral_name.clone()} else {format!("{} · {}",s.specimen_code,s.mineral_name)};
                            if ui.button(label).clicked() {chosen=Some(s.id);}
                        }
                    });
                });
            } else {
                ui.label("Select a mineral to see its specimens and associated minerals.");
                ui.label(RichText::new("Larger name = more specimens · Thicker line = more shared specimens").size(11.0).color(Color32::GRAY));
                ui.label(RichText::new("Drag to pan · Scroll to zoom").size(11.0).color(Color32::GRAY));
            }
        });
        if expand_for_selection {
            self.query.clear();
            self.layout = None;
            self.reset_view();
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn specimen(id:i64, primary:&str, secondary:&[&str]) -> Specimen {
        Specimen {id, mineral_name:primary.into(),secondary_minerals:secondary.iter().map(|s|s.to_string()).collect(),
            additional_names:vec!["Alias".into()],variety:Some("Variety".into()),..Default::default()}
    }
    #[test]
    fn counts_primary_and_secondary_once_per_sample_and_builds_all_pairs() {
        let graph=Graph::from_specimens(&[
            specimen(1,"Calcite",&["Fluorite"," calcite ","Willemite","fluorite"]),
            specimen(2,"FLUORITE",&["Calcite"]),specimen(3,"Quartz",&[]),
        ]);
        let counts: BTreeMap<_,_> = graph.nodes.iter().map(|n|(n.key.as_str(),n.specimens.len())).collect();
        assert_eq!(counts,BTreeMap::from([("calcite",2),("fluorite",2),("quartz",1),("willemite",1)]));
        assert_eq!(graph.edges.len(),3);
        let pair=graph.edges.iter().find(|e|graph.nodes[e.a].key=="calcite" && graph.nodes[e.b].key=="fluorite").unwrap();
        assert_eq!(pair.count,2);
        let visible=graph.visible("fluorite");
        assert_eq!(visible.len(),3);
        assert!(visible.iter().all(|&i|graph.nodes[i].key!="quartz"));
    }
    #[test]
    fn empty_and_case_whitespace() {
        assert!(Graph::from_specimens(&[]).nodes.is_empty());
        let graph=Graph::from_specimens(&[specimen(1,"  ",&["  Sodium  Autunite ","SODIUM AUTUNITE",""])]);
        assert_eq!(graph.nodes.len(),1);
        assert_eq!(graph.nodes[0].key,"sodium autunite");
        assert!(graph.edges.is_empty());
    }
    #[test]
    fn size_and_stroke_are_monotonic() {
        assert!(label_size(3,10)>label_size(2,10));
        assert!(edge_width(3,10)>edge_width(2,10));
        assert!(label_size(1,1)>0.0 && edge_width(1,1)>0.0);
    }
}
