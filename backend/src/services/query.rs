//! Thin service layer over the Universal Data Query Engine: every list, grid and dashboard goes through here.

use auth::Actor;
use shared::query::{ModuleSchema, QueryRequest, QueryResponse, SavedQuery, SavedQueryInput};

use crate::core::{App, ServiceResult};

pub async fn schema(app: &App, actor: &Actor, module: &str) -> ServiceResult<ModuleSchema> {
    Ok(app.engine.schema(actor, module)?)
}

pub async fn execute(app: &App, actor: &Actor, module: &str, req: &QueryRequest) -> ServiceResult<QueryResponse> {
    let conn = app.db.conn().await?;
    Ok(app.engine.execute(&conn, actor, module, req).await?)
}

pub async fn save(app: &App, actor: &Actor, module: &str, input: SavedQueryInput) -> ServiceResult<SavedQuery> {
    let conn = app.db.conn().await?;
    Ok(app.engine.save_query(&conn, actor, module, &input.name, &input.request).await?)
}

pub async fn list_saved(app: &App, actor: &Actor, module: &str) -> ServiceResult<Vec<SavedQuery>> {
    let conn = app.db.conn().await?;
    Ok(app.engine.list_saved(&conn, actor, module).await?)
}

pub async fn delete_saved(app: &App, actor: &Actor, id: i64) -> ServiceResult<()> {
    let conn = app.db.conn().await?;
    Ok(app.engine.delete_saved(&conn, actor, id).await?)
}
