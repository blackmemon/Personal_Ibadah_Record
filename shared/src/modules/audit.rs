use serde::{Deserialize, Serialize};

/// One line of the append-only audit log (never contains notes, amounts or passwords).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditView {
    pub id: i64,
    pub at: String,
    pub actor: Option<String>,
    pub role: Option<String>,
    pub ip: Option<String>,
    pub event: String,
    pub result: String,
    pub record_type: Option<String>,
    pub record_id: Option<i64>,
    pub detail: String,
}

/// One field change of a record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChangeView {
    pub id: i64,
    pub at: String,
    pub actor: Option<String>,
    pub record_type: String,
    pub record_id: i64,
    pub action: String,
    pub field: Option<String>,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}
