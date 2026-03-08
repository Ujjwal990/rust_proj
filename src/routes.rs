use axum::{
    routing::{delete, get, patch, post, put},
    Router,
};
use tower_http::{
    compression::CompressionLayer,
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};

use crate::{handlers, AppState};

pub fn create_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        // Liveness probe (no auth required)
        .route("/health", get(handlers::health::health_check))
        // Versioned API
        .nest("/api/v1", api_v1_routes())
        // Middleware applied to every request
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

fn api_v1_routes() -> Router<AppState> {
    Router::new()
        .nest("/auth",  auth_routes())
        .nest("/tasks", task_routes())
        .nest("/users", user_routes())
}

fn auth_routes() -> Router<AppState> {
    Router::new()
        .route("/register", post(handlers::auth::register))
        .route("/login",    post(handlers::auth::login))
}

fn task_routes() -> Router<AppState> {
    Router::new()
        .route("/",    get(handlers::tasks::list_tasks).post(handlers::tasks::create_task))
        .route("/:id", get(handlers::tasks::get_task)
                           .put(handlers::tasks::update_task)
                           .delete(handlers::tasks::delete_task))
}

fn user_routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(handlers::users::get_me).patch(handlers::users::update_me))
}
