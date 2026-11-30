//! People and roles (administrators only). Records of other people are never readable here.

use auth::{credentials, hash_password, sessions, Actor};
use query_engine::cache::bump_version;
use shared::modules::users::{perm, NewUser, Role, RoleCard, UserPatch, UserView};

use super::{require, require_version};
use crate::audit;
use crate::core::{App, ServiceError, ServiceResult};
use crate::domain::validation::{validate_password, validate_username};
use crate::modules::USERS;
use crate::repositories::change_log::{self, ChangeLine};
use crate::repositories::{outbox, users as repo};

const LAST_ADMIN: &str = "There must always be at least one active administrator.";

#[allow(clippy::too_many_arguments)]
async fn change(
    conn: &database::Connection,
    app: &App,
    actor: &Actor,
    id: i64,
    action: &str,
    field: Option<&str>,
    old: Option<&str>,
    new: Option<&str>,
) -> ServiceResult<()> {
    change_log::append(
        conn,
        &ChangeLine {
            at: &app.clock.now_text(),
            actor_id: Some(actor.user_id.0),
            actor_name: Some(&actor.username),
            owner_id: None,
            record_type: "user",
            record_id: id,
            action,
            field,
            old_value: old,
            new_value: new,
        },
    )
    .await
}

pub async fn create(app: &App, actor: &Actor, req: NewUser) -> ServiceResult<UserView> {
    require(actor, perm::USERS)?;
    let username = validate_username(&req.username)?;
    validate_password(&req.password)?;
    let hash = hash_password(req.password).await?;
    let conn = app.db.conn().await?;
    let tx = conn.transaction().await?;
    let id = credentials::create_user(&tx, &username, &hash, req.role, &app.clock.now_text()).await.map_err(|e| match e {
        auth::AuthError::Db(database::DbError::Duplicate) => ServiceError::duplicate("That username is already taken."),
        other => other.into(),
    })?;
    change(&tx, app, actor, id, "create", Some("role"), None, Some(req.role.as_str())).await?;
    bump_version(&tx, USERS, 0).await?;
    outbox::emit(&tx, &app.clock.now_text(), "user.created", USERS, None, &format!("{{\"id\":{id}}}")).await?;
    tx.commit().await?;
    audit::log(app, Some(actor), "user_created", "ok", Some(("user", id)), &format!("'{username}' as {}", req.role.as_str())).await;
    Ok(credentials::find_by_id(&conn, id).await?.ok_or(ServiceError::NotFound)?.view)
}

pub async fn get(app: &App, actor: &Actor, id: i64) -> ServiceResult<UserView> {
    require(actor, perm::USERS)?;
    let conn = app.db.conn().await?;
    Ok(credentials::find_by_id(&conn, id).await?.ok_or(ServiceError::NotFound)?.view)
}

pub async fn patch(app: &App, actor: &Actor, id: i64, if_match: Option<i64>, p: UserPatch) -> ServiceResult<UserView> {
    require(actor, perm::USERS)?;
    let expected = require_version(if_match)?;
    let conn = app.db.conn().await?;
    let target = credentials::find_by_id(&conn, id).await?.ok_or(ServiceError::NotFound)?;
    if target.view.row_version != expected {
        return Err(ServiceError::StaleVersion { current: target.view.row_version });
    }
    let loses_admin = target.view.role == Role::Admin && target.view.active && (p.role == Some(Role::Member) || p.active == Some(false));
    if loses_admin && credentials::count_active_admins(&conn).await? <= 1 {
        return Err(ServiceError::conflict(LAST_ADMIN));
    }
    if target.view.username.starts_with("erased-") && p.active == Some(true) {
        return Err(ServiceError::conflict("An erased account cannot be reopened."));
    }
    let password_hash = match &p.password {
        Some(pw) => {
            validate_password(pw)?;
            Some(hash_password(pw.clone()).await?)
        }
        None => None,
    };
    let now = app.clock.now_text();
    let tx = conn.transaction().await?;
    let mut version = expected;
    let mut changes = Vec::new();
    if let Some(role) = p.role.filter(|r| *r != target.view.role) {
        if !repo::set_role(&tx, id, version, role, &now).await? {
            return Err(ServiceError::StaleVersion { current: 0 });
        }
        version += 1;
        change(&tx, app, actor, id, "update", Some("role"), Some(target.view.role.as_str()), Some(role.as_str())).await?;
        changes.push(format!("role={}", role.as_str()));
    }
    if let Some(active) = p.active.filter(|a| *a != target.view.active) {
        if !repo::set_active(&tx, id, version, active, &now).await? {
            return Err(ServiceError::StaleVersion { current: 0 });
        }
        change(&tx, app, actor, id, "update", Some("active"), Some(&target.view.active.to_string()), Some(&active.to_string())).await?;
        if !active {
            sessions::revoke_all_for_user(&tx, id).await?;
        }
        changes.push(format!("active={active}"));
    }
    if let Some(hash) = password_hash {
        credentials::set_password(&tx, id, &hash, &now).await?;
        sessions::revoke_all_for_user(&tx, id).await?;
        change(&tx, app, actor, id, "update", Some("password"), None, Some("(reset)")).await?;
        changes.push("password reset".to_string());
    }
    bump_version(&tx, USERS, 0).await?;
    tx.commit().await?;
    audit::log(app, Some(actor), "user_updated", "ok", Some(("user", id)), &format!("'{}': {}", target.view.username, changes.join(", "))).await;
    Ok(credentials::find_by_id(&conn, id).await?.ok_or(ServiceError::NotFound)?.view)
}

/// Personal-data request: delete one person's records and anonymise the account.
pub async fn erase(app: &App, actor: &Actor, id: i64, confirmed: bool) -> ServiceResult<()> {
    require(actor, perm::USERS)?;
    if !confirmed {
        return Err(ServiceError::validation("confirm", "This action must be confirmed."));
    }
    if id == actor.user_id.0 {
        return Err(ServiceError::conflict("You cannot erase your own account here."));
    }
    let conn = app.db.conn().await?;
    let target = credentials::find_by_id(&conn, id).await?.ok_or(ServiceError::NotFound)?;
    if target.view.role == Role::Admin && target.view.active && credentials::count_active_admins(&conn).await? <= 1 {
        return Err(ServiceError::conflict(LAST_ADMIN));
    }
    let dead = hash_password(auth::new_session_token()).await?;
    repo::erase(&conn, id, &format!("erased-{id}"), &dead, &app.clock.now_text()).await?;
    for module in [crate::modules::PRAYERS, crate::modules::SADAQAH, crate::modules::CHANGE_LOG] {
        bump_version(&conn, module, id).await?;
    }
    bump_version(&conn, USERS, 0).await?;
    audit::log(app, Some(actor), "user_erased", "ok", Some(("user", id)), "").await;
    Ok(())
}

/// Roles as cards: permission tags and how many active people hold each role.
pub async fn roles(app: &App, actor: &Actor) -> ServiceResult<Vec<RoleCard>> {
    require(actor, perm::USERS)?;
    let conn = app.db.conn().await?;
    let counts = repo::role_counts(&conn).await?;
    Ok(counts
        .into_iter()
        .map(|(role, n)| RoleCard {
            role,
            description: match role {
                Role::Admin => "Manages people, the audit log, the change log and backups, plus everything a member can do.".to_string(),
                Role::Member => "Keeps their own prayer and sadaqah records, imports and exports them, and manages their own settings.".to_string(),
            },
            permissions: shared::modules::users::permissions_for(role).into_iter().map(String::from).collect(),
            user_count: n,
        })
        .collect())
}
