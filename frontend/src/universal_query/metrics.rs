//! Dashboard numbers are requested by metric id (never computed from rows in the browser). The same
//! filter applies as in the grid, so a dashboard and its grid always agree.

use serde::de::DeserializeOwned;
use shared::query::{FilterNode, MetricsRequest, MetricsResponse};

use crate::services::api::{Api, ApiResult, Opts};

pub async fn fetch(api: Api, module: &'static str, ids: &[&str], filter: Option<FilterNode>) -> ApiResult<MetricsResponse> {
    let req = MetricsRequest { metrics: ids.iter().map(|s| s.to_string()).collect(), filter };
    api.post(&format!("/query/{module}/metrics"), &req, Opts::default()).await
}

pub fn value<T: DeserializeOwned>(resp: &MetricsResponse, id: &str) -> Option<T> {
    resp.get(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_access() {
        let mut values = serde_json::Map::new();
        values.insert("years".into(), serde_json::json!([2025, 2026]));
        let r = MetricsResponse { values };
        assert_eq!(value::<Vec<i32>>(&r, "years"), Some(vec![2025, 2026]));
        assert_eq!(value::<Vec<i32>>(&r, "nope"), None);
        assert_eq!(value::<String>(&r, "years"), None);
    }
}
