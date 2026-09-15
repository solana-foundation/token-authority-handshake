// Frozen examples from docs/spec.md, Appendix A and the 192-byte account layout.
// Shared with both client suites; never regenerate from a codec under test.
pub fn values() -> serde_json::Value {
    serde_json::from_str(include_str!("wire.json")).unwrap()
}

pub fn bytes(name: &str) -> Vec<u8> {
    let values = values();
    let hex = values[name].as_str().unwrap();
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}
