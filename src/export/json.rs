use serde::Serialize;

/// Serialize any report struct into pretty-printed JSON.
pub fn render<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|e| format!("failed to serialize JSON: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SystemReport;

    #[test]
    fn test_json_render_roundtrip() {
        let report = SystemReport::default();
        let json = render(&report).expect("json serialization succeeds");
        let parsed: SystemReport = serde_json::from_str(&json).expect("valid json");
        assert_eq!(parsed, report);
    }
}
