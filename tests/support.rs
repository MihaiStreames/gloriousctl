use std::collections::BTreeMap;
use std::fmt::Write;

// fixtures hold the packets glorious core's own js builds for the same inputs (see tools/golden_*.ts)
pub fn golden(json: &str) -> BTreeMap<String, Vec<String>> {
    serde_json::from_str(json).expect("fixture parses")
}

pub fn hexes<P: AsRef<[u8]>>(packets: &[P]) -> Vec<String> {
    packets
        .iter()
        .map(|packet| {
            packet.as_ref().iter().fold(String::new(), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");
                text
            })
        })
        .collect()
}
