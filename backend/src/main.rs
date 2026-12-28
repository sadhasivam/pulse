mod checker;
mod errors;
mod routes;
mod state;
mod telemetry;

use std::error::Error;

use crate::state::AppState;
use axum::Router;
use axum::http::{HeaderName, Method, header::CONTENT_TYPE};
use axum::middleware;
use axum::routing::{delete, get, post};
use sqlx::postgres::PgPoolOptions;

use tower_http::cors::{Any, CorsLayer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt::init();
    let metrics_handle = telemetry::install_recorder();

    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL")?;
    println!("{}", database_url);

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::DELETE])
        .allow_headers([CONTENT_TYPE, HeaderName::from_static("x-client")]);

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    let app_state = AppState {
        pool: pool,
        http: checker::http_client(),
    };
    println!("Going to invoke Spawn");
    checker::spawn(app_state.clone());
    println!("Checker Spwaned");

    let app = Router::new()
        .route(
            "/monitors",
            get(routes::list_monitors).post(routes::create_monitors),
        )
        .route("/monitors/{id}", delete(routes::delete_monitor))
        .route_layer(middleware::from_fn(telemetry::track_http))
        .route(
            "/metrics",
            get(move || std::future::ready(metrics_handle.render())),
        )
        .layer(cors)
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    println!("Pluse backend is running on http://localhost:3000");
    axum::serve(listener, app).await?;
    Ok(())
}
