//! Query-engine registrations: every module describes its fields, scope and permissions here.
//! No module implements its own search, filter, sort, paging or analytics.

use query_engine::registry::{FieldDef, MetricDef, ModuleDef, OwnerScope, Registry};
use shared::modules::dashboard::metric;
use shared::modules::users::perm;
use shared::query::{FieldKind, SortKey};

pub const PRAYERS: &str = "prayers";
pub const SADAQAH: &str = "sadaqah";
pub const USERS: &str = "users";
pub const AUDIT_LOG: &str = "audit_log";
pub const CHANGE_LOG: &str = "change_log";

fn sort(field: &str, descending: bool) -> SortKey {
    SortKey { field: field.to_string(), descending }
}

fn prayers() -> ModuleDef {
    let flag = |id: &'static str, label: &'static str| FieldDef::new(id, label, FieldKind::Boolean, id);
    ModuleDef {
        id: PRAYERS,
        label: "Daily records",
        table: "prayer_records",
        primary_key: "id",
        row_version: Some("row_version"),
        scope: OwnerScope::Owner("user_id"),
        read_permission: perm::RECORDS,
        export_permission: Some(perm::DATA_IO),
        fields: vec![
            FieldDef::new("date", "Date", FieldKind::Date, "prayer_date").searchable(),
            flag("fajr", "Fajr"),
            flag("dhuhr", "Dhuhr"),
            flag("asr", "Asr"),
            flag("maghrib", "Maghrib"),
            flag("isha", "Isha"),
            FieldDef::new("completed", "Completed", FieldKind::Integer, "fajr + dhuhr + asr + maghrib + isha").summable(),
            FieldDef::new("notes", "Notes", FieldKind::Text, "notes").searchable(),
        ],
        default_sort: vec![sort("date", true)],
        max_page_size: 200,
        max_filter_depth: 3,
        metrics: vec![
            MetricDef { id: metric::OVERVIEW, label: "Overall completion", permission: perm::RECORDS },
            MetricDef { id: metric::YEARLY_TREND, label: "Yearly trend", permission: perm::RECORDS },
            MetricDef { id: metric::YEARS, label: "Years with records", permission: perm::RECORDS },
            MetricDef { id: metric::SUMMARY_DATE, label: "Day to open the summary on", permission: perm::RECORDS },
            MetricDef { id: metric::MISSING_DATES, label: "Days without a record", permission: perm::RECORDS },
        ],
    }
}

fn sadaqah() -> ModuleDef {
    ModuleDef {
        id: SADAQAH,
        label: "Sadaqah plan",
        table: "sadaqah_records",
        primary_key: "id",
        row_version: Some("row_version"),
        scope: OwnerScope::Owner("user_id"),
        read_permission: perm::RECORDS,
        export_permission: Some(perm::DATA_IO),
        fields: vec![
            FieldDef::new("month", "Month", FieldKind::Date, "month").searchable(),
            FieldDef::new("salary", "Salary", FieldKind::Money, "salary").summable(),
            FieldDef::new("sadaqah_rate", "Rate", FieldKind::Decimal, "sadaqah_rate"),
            FieldDef::new("planned_sadaqah", "Planned sadaqah", FieldKind::Money, "planned_sadaqah").summable(),
            FieldDef::new("payment_date", "Payment date", FieldKind::Date, "payment_date"),
            FieldDef::new("paid", "Paid", FieldKind::Boolean, "payment_date IS NOT NULL"),
            FieldDef::new("notes", "Notes", FieldKind::Text, "notes").searchable(),
        ],
        default_sort: vec![sort("month", true)],
        max_page_size: 100,
        max_filter_depth: 3,
        metrics: vec![
            MetricDef { id: metric::SADAQAH_SUMMARY, label: "Plan and annual estimate", permission: perm::RECORDS },
            MetricDef { id: metric::YEARS, label: "Years with months", permission: perm::RECORDS },
        ],
    }
}

fn users() -> ModuleDef {
    ModuleDef {
        id: USERS,
        label: "People",
        table: "users",
        primary_key: "id",
        row_version: Some("row_version"),
        scope: OwnerScope::Global,
        read_permission: perm::USERS,
        export_permission: Some(perm::USERS),
        fields: vec![
            FieldDef::new("username", "Person", FieldKind::Person, "username").searchable(),
            FieldDef::new("role", "Role", FieldKind::Enumeration, "role").options(vec![("admin", "Admin"), ("member", "Member")]),
            FieldDef::new("active", "Active", FieldKind::Boolean, "active"),
            FieldDef::new("mfa_enabled", "Two-step verification", FieldKind::Boolean, "totp_enabled"),
            FieldDef::new("created_at", "Created", FieldKind::Timestamp, "created_at"),
            FieldDef::new("last_login_at", "Last sign-in", FieldKind::Timestamp, "last_login_at"),
        ],
        default_sort: vec![sort("username", false)],
        max_page_size: 100,
        max_filter_depth: 2,
        metrics: vec![MetricDef { id: metric::USERS_BY_ROLE, label: "People by role", permission: perm::USERS }],
    }
}

fn audit_log() -> ModuleDef {
    ModuleDef {
        id: AUDIT_LOG,
        label: "Audit log",
        table: "audit_log",
        primary_key: "id",
        row_version: None,
        scope: OwnerScope::Global,
        read_permission: perm::AUDIT,
        export_permission: Some(perm::AUDIT),
        fields: vec![
            FieldDef::new("at", "When", FieldKind::Timestamp, "at"),
            FieldDef::new("actor", "User", FieldKind::Person, "actor_name").searchable(),
            FieldDef::new("role", "Role", FieldKind::Text, "role"),
            FieldDef::new("ip", "IP", FieldKind::Text, "ip"),
            FieldDef::new("event", "Event", FieldKind::Text, "event").searchable(),
            FieldDef::new("result", "Result", FieldKind::Enumeration, "result").options(vec![("ok", "OK"), ("denied", "Denied"), ("failed", "Failed")]),
            FieldDef::new("record_type", "Record", FieldKind::Text, "record_type"),
            FieldDef::new("record_id", "Record number", FieldKind::Integer, "record_id"),
            FieldDef::new("session_id", "Session", FieldKind::Integer, "session_id"),
            FieldDef::new("detail", "Details", FieldKind::Text, "detail").searchable(),
        ],
        default_sort: vec![sort("at", true)],
        max_page_size: 200,
        max_filter_depth: 3,
        metrics: vec![],
    }
}

fn change_log() -> ModuleDef {
    ModuleDef {
        id: CHANGE_LOG,
        label: "Change log",
        table: "change_log",
        primary_key: "id",
        row_version: None,
        scope: OwnerScope::OwnerOrSystem("owner_id"),
        read_permission: perm::AUDIT,
        export_permission: Some(perm::AUDIT),
        fields: vec![
            FieldDef::new("at", "When", FieldKind::Timestamp, "at"),
            FieldDef::new("record_type", "Record", FieldKind::Enumeration, "record_type").options(vec![
                ("prayer_record", "Daily record"),
                ("sadaqah_record", "Sadaqah month"),
                ("user", "Person"),
                ("settings", "Settings"),
            ]),
            FieldDef::new("record_id", "Record number", FieldKind::Integer, "record_id"),
            FieldDef::new("actor", "User", FieldKind::Person, "actor_name").searchable(),
            FieldDef::new("action", "Action", FieldKind::Enumeration, "action").options(vec![
                ("create", "Created"),
                ("update", "Changed"),
                ("delete", "Deleted"),
            ]),
            FieldDef::new("field", "Field", FieldKind::Text, "field").searchable(),
            FieldDef::new("old_value", "Old value", FieldKind::Text, "old_value"),
            FieldDef::new("new_value", "New value", FieldKind::Text, "new_value"),
        ],
        default_sort: vec![sort("at", true)],
        max_page_size: 200,
        max_filter_depth: 3,
        metrics: vec![],
    }
}

pub fn registry() -> Registry {
    Registry::new(vec![prayers(), sadaqah(), users(), audit_log(), change_log()])
}
