use std::sync::Arc;

use minijinja::Environment;
use sqlx::PgPool;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub templates: Arc<Environment<'static>>,
}
