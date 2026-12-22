#[derive(Clone, Debug, Default)]
pub struct MineralEntry {
    pub name: String,
    pub classification: String,
    pub fluorescence: Vec<(u32, Vec<String>)>,
}

pub fn load_catalog() -> Vec<MineralEntry> {
    let source = include_str!("../mineral_catalog.txt");
    let mut entries = Vec::new();
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let fields: Vec<&str> = line.split('|').map(str::trim).collect();
        let Some(name) = fields.first().filter(|s| !s.is_empty()) else { continue; };
        let classification = fields.get(1).copied().unwrap_or("VARIETY").to_ascii_uppercase();
        let mut fluorescence = Vec::new();
        for field in fields.iter().skip(2) {
            if let Some((wave, colors)) = field.split_once(':') {
                if let Ok(wavelength) = wave.trim().parse::<u32>() {
                    let mut unique = Vec::new();
                    for color in colors.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                        if !unique.iter().any(|v: &String| v.eq_ignore_ascii_case(color)) {
                            unique.push(color.to_string());
                        }
                    }
                    if !unique.is_empty() { fluorescence.push((wavelength, unique)); }
                }
            }
        }
        entries.push(MineralEntry { name: (*name).to_string(), classification, fluorescence });
    }
    entries.sort_by(|a,b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.name.cmp(&b.name)));
    entries
}

pub fn color_hex(color: &str) -> [u8; 3] {
    match color.to_ascii_lowercase().as_str() {
        "red" => [255,0,0], "pink" => [255,191,191], "pinkish white" => [255,239,239],
        "white" => [255,255,255], "bluish white" => [222,232,255], "yellowish white" | "cream" => [255,255,239],
        "yellow" => [255,255,0], "pale yellow" => [255,255,164], "yellowish" => [240,230,140],
        "orangy yellow" => [255,176,0], "orange" => [255,128,0], "orange red" => [255,69,0],
        "tawn" => [184,134,11], "violet red" => [255,0,128], "violet pink" => [255,189,223],
        "salmon pink" => [250,128,114], "purple pink" => [221,160,221], "blue" => [0,0,255],
        "bluish" => [65,72,122], "bluish green" => [0,168,107], "green" => [0,255,0],
        "greenish" => [96,128,96], "greenish white" => [239,255,239], "greenish yellow" => [173,255,47],
        "yellowish green" => [154,205,50], "greenish blue" => [32,178,170], "blue-green" => [0,255,128],
        "green-blue" => [0,128,255], "sky-blue" => [135,206,235], "violet" => [159,64,255],
        "violet blue" => [102,51,255], "dark orange /tawn" => [181,106,0],
        _ => [125,132,146],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_catalog_is_unique_and_keeps_old_uv_data() {
        let entries = load_catalog();
        let unique: std::collections::BTreeSet<_> = entries.iter().map(|e| e.name.to_lowercase()).collect();
        assert_eq!(entries.len(), 1153);
        assert_eq!(unique.len(), entries.len());
        let calcite = entries.iter().find(|e| e.name == "Calcite").unwrap();
        assert!(!calcite.fluorescence.is_empty());
        let adolfpateraite = entries.iter().find(|e| e.name == "Adolfpateraite").unwrap();
        assert_eq!(adolfpateraite.classification, "IMA");
        assert!(adolfpateraite.fluorescence.is_empty());
        assert!(entries.iter().any(|e| e.name == "Spinel"));
        assert!(entries.iter().any(|e| e.name == "Lizardite" && e.classification == "IMA"));
    }
}
