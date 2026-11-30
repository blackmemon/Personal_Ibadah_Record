//! Saved searches and filters: run, delete and name them.

use shared::query::{QueryRequest, SavedQuery};

pub fn request_of(q: &SavedQuery) -> Result<QueryRequest, String> {
    serde_json::from_value(q.request.clone()).map_err(|_| "That saved search can no longer be read.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_requests_are_read_back() {
        let q = SavedQuery {
            id: 1,
            module: "prayers".into(),
            name: "n".into(),
            request: serde_json::json!({"totals": true}),
            created_at: "t".into(),
            row_version: 1,
        };
        assert!(request_of(&q).unwrap().totals);
        let bad = SavedQuery { request: serde_json::json!({"sql": "x"}), ..q };
        assert!(request_of(&bad).is_err());
    }
}
