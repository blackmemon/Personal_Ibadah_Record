//! The route state of the signed-in app and its mapping to URL paths, so links, Back and Forward work.

use shared::modules::users::perm;

use crate::theme::IconName;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    Dashboard,
    Daily,
    AddDay,
    Sadaqah,
    Transfer,
    Settings,
    Profile,
    People,
    Roles,
    Security,
    ChangeLog,
    AuditLog,
    Backups,
}

impl Route {
    pub const ALL: [Route; 13] = [
        Route::Dashboard,
        Route::Daily,
        Route::AddDay,
        Route::Sadaqah,
        Route::Transfer,
        Route::Settings,
        Route::Profile,
        Route::People,
        Route::Roles,
        Route::Security,
        Route::ChangeLog,
        Route::AuditLog,
        Route::Backups,
    ];

    pub fn path(self) -> &'static str {
        match self {
            Route::Dashboard => "/",
            Route::Daily => "/daily",
            Route::AddDay => "/daily/new",
            Route::Sadaqah => "/sadaqah",
            Route::Transfer => "/transfer",
            Route::Settings => "/settings",
            Route::Profile => "/profile",
            Route::People => "/admin/people",
            Route::Roles => "/admin/roles",
            Route::Security => "/admin/security",
            Route::ChangeLog => "/admin/change-log",
            Route::AuditLog => "/admin/audit-log",
            Route::Backups => "/admin/backups",
        }
    }

    /// Unknown paths fall back to the dashboard.
    pub fn from_path(path: &str) -> Route {
        let p = if path.len() > 1 { path.trim_end_matches('/') } else { path };
        Route::ALL.into_iter().find(|r| r.path() == p).unwrap_or(Route::Dashboard)
    }

    pub fn title(self) -> &'static str {
        match self {
            Route::Dashboard => "Dashboard",
            Route::Daily => "Daily records",
            Route::AddDay => "Add or edit a day",
            Route::Sadaqah => "Sadaqah plan",
            Route::Transfer => "Import and export",
            Route::Settings => "Settings",
            Route::Profile => "My profile",
            Route::People => "People",
            Route::Roles => "Roles",
            Route::Security => "Security",
            Route::ChangeLog => "Change log",
            Route::AuditLog => "Audit log",
            Route::Backups => "Backups",
        }
    }

    pub fn nav_label(self) -> &'static str {
        match self {
            Route::Daily => "Daily",
            Route::AddDay => "Add a day",
            Route::Transfer => "Import / export",
            other => other.title(),
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Route::Dashboard => IconName::Dashboard,
            Route::Daily => IconName::Calendar,
            Route::AddDay => IconName::Plus,
            Route::Sadaqah => IconName::Sadaqah,
            Route::Transfer => IconName::Transfer,
            Route::Settings => IconName::Settings,
            Route::Profile => IconName::User,
            Route::People => IconName::Users,
            Route::Roles => IconName::Shield,
            Route::Security => IconName::Lock,
            Route::ChangeLog => IconName::ChangeLog,
            Route::AuditLog => IconName::Audit,
            Route::Backups => IconName::Backups,
        }
    }

    /// The permission the screen needs. Hiding is not security: the server checks every call.
    pub fn permission(self) -> Option<&'static str> {
        match self {
            Route::People | Route::Roles | Route::Security => Some(perm::USERS),
            Route::ChangeLog | Route::AuditLog => Some(perm::AUDIT),
            Route::Backups => Some(perm::BACKUP),
            _ => None,
        }
    }

    pub fn is_admin(self) -> bool {
        self.permission().is_some()
    }

    /// Main navigation items (the profile is reached from the user menu, adding a day from Daily).
    pub fn in_navigation(self) -> bool {
        !matches!(self, Route::Profile | Route::AddDay)
    }

    /// The navigation item that stays highlighted while this route is shown.
    pub fn nav_parent(self) -> Route {
        match self {
            Route::AddDay => Route::Daily,
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_round_trip_and_are_unique() {
        for r in Route::ALL {
            assert_eq!(Route::from_path(r.path()), r, "{r:?}");
        }
        let mut paths: Vec<_> = Route::ALL.iter().map(|r| r.path()).collect();
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), Route::ALL.len());
        assert_eq!(Route::from_path("/daily/"), Route::Daily, "trailing slash");
        assert_eq!(Route::from_path("/nowhere"), Route::Dashboard);
    }

    #[test]
    fn admin_routes_declare_permissions() {
        for r in [Route::People, Route::Roles, Route::Security, Route::ChangeLog, Route::AuditLog, Route::Backups] {
            assert!(r.permission().is_some() && r.is_admin());
        }
        assert!(Route::Dashboard.permission().is_none());
        assert_eq!(Route::AddDay.nav_parent(), Route::Daily);
    }
}
