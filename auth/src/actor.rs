use shared::ids::UserId;
use shared::modules::users::{permissions_for, Role};

use crate::error::{AuthError, AuthResult};

/// Who is calling a service: built by the gateway from the session, never from the request body.
#[derive(Clone, Debug)]
pub struct Actor {
    pub user_id: UserId,
    pub username: String,
    pub role: Role,
    pub session_id: i64,
    pub request_id: String,
    pub ip: Option<String>,
}

impl Actor {
    pub fn can(&self, permission: &str) -> bool {
        permissions_for(self.role).contains(&permission)
    }

    /// Deny by default: services call this first.
    pub fn require(&self, permission: &str) -> AuthResult<()> {
        if self.can(permission) {
            Ok(())
        } else {
            Err(AuthError::Forbidden)
        }
    }

    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::modules::users::perm;

    fn actor(role: Role) -> Actor {
        Actor { user_id: UserId(1), username: "u".into(), role, session_id: 1, request_id: "r".into(), ip: None }
    }

    #[test]
    fn deny_by_default() {
        assert!(actor(Role::Member).require(perm::RECORDS).is_ok());
        assert!(matches!(actor(Role::Member).require(perm::USERS), Err(AuthError::Forbidden)));
        assert!(actor(Role::Admin).require(perm::BACKUP).is_ok());
        assert!(!actor(Role::Member).can("anything.else"));
    }
}
