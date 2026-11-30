use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Member,
}

impl Role {
    pub const ALL: [Role; 2] = [Role::Admin, Role::Member];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Member => "member",
        }
    }

    pub fn parse(text: &str) -> Option<Role> {
        match text {
            "admin" => Some(Role::Admin),
            "member" => Some(Role::Member),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Role::Admin => "Admin",
            Role::Member => "Member",
        }
    }
}

/// Permission names. The server enforces them; the UI only uses them to hide controls.
pub mod perm {
    pub const RECORDS: &str = "records.manage";
    pub const DATA_IO: &str = "data.import_export";
    pub const SETTINGS: &str = "settings.manage";
    pub const USERS: &str = "users.manage";
    pub const AUDIT: &str = "audit.read";
    pub const BACKUP: &str = "backup.manage";
    pub const ALL: [&str; 6] = [RECORDS, DATA_IO, SETTINGS, USERS, AUDIT, BACKUP];
}

pub fn permissions_for(role: Role) -> Vec<&'static str> {
    let mut list = vec![perm::RECORDS, perm::DATA_IO, perm::SETTINGS];
    if role == Role::Admin {
        list.extend([perm::USERS, perm::AUDIT, perm::BACKUP]);
    }
    list
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserView {
    pub id: i64,
    pub username: String,
    pub role: Role,
    pub active: bool,
    pub mfa_enabled: bool,
    pub created_at: String,
    pub last_login_at: Option<String>,
    pub row_version: i64,
}

impl UserView {
    pub fn initials(&self) -> String {
        self.username.chars().filter(|c| c.is_alphanumeric()).take(2).collect::<String>().to_uppercase()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewUser {
    pub username: String,
    pub password: String,
    pub role: Role,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserPatch {
    #[serde(default)]
    pub role: Option<Role>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub password: Option<String>,
}

/// A role shown as a card with its permission tags and how many people hold it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoleCard {
    pub role: Role,
    pub description: String,
    pub permissions: Vec<String>,
    pub user_count: u32,
}

/// Body of dangerous commands (erase, restore, clear).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirm {
    pub confirm: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_has_more_permissions_than_member() {
        let member = permissions_for(Role::Member);
        let admin = permissions_for(Role::Admin);
        assert!(member.iter().all(|p| admin.contains(p)));
        assert!(admin.contains(&perm::USERS) && !member.contains(&perm::USERS));
        assert_eq!(perm::ALL.len(), admin.len());
    }

    #[test]
    fn initials() {
        let u = UserView {
            id: 1,
            username: "memon.k".into(),
            role: Role::Admin,
            active: true,
            mfa_enabled: false,
            created_at: String::new(),
            last_login_at: None,
            row_version: 1,
        };
        assert_eq!(u.initials(), "ME");
    }
}
