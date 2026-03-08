use std::net::SocketAddr;

use axum::extract::FromRef;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod config;
mod db;
mod error;
mod handlers;
mod middleware;
mod models;
mod routes;

use config::Config;

/// Shared application state injected into every handler via `State<AppState>`.
#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::SqlitePool,
    pub config: Config,
}

/// Allow extractors to pull `Config` out of `AppState` using `FromRef`.
/// This is what makes `AuthUser` extractor work generically.
impl FromRef<AppState> for Config {
    fn from_ref(state: &AppState) -> Self {
        state.config.clone()
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env file (silently ignored if not present)
    dotenvy::dotenv().ok();

    // Structured logging with per-crate level control via RUST_LOG
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "taskflow_api=debug,tower_http=debug,axum::rejection=trace".into()
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env()?;
    tracing::info!("Starting taskflow-api v{}", env!("CARGO_PKG_VERSION"));

    let pool = db::create_pool(&config.database_url).await?;
    db::run_migrations(&pool).await?;

    let state  = AppState { pool, config: config.clone() };
    let router = routes::create_router(state);
    let addr   = SocketAddr::from(([0, 0, 0, 0], config.server_port));

    tracing::info!("Listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router).await?;

    Ok(())
}
