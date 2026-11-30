use serde::{Deserialize, Serialize};

use crate::modules::users::UserView;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub user: UserView,
    pub csrf_token: String,
    pub permissions: Vec<String>,
    pub idle_timeout_secs: u64,
    pub idle_expires_at: String,
    pub hard_expires_at: String,
}

impl SessionInfo {
    pub fn can(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
    }
}
