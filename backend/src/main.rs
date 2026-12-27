mod routes;
mod state;

use std::error::Error;

use crate::state::AppState;
use axum::Router;
use axum::routing::{delete, get, post};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL")?;

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;
    sqlx::migrate!().run(&pool).await?;

    println!("Database Migrated Successfull !");

    let app_state = AppState { pool: pool };
    let app = Router::new()
        .route(
            "/monitors",
            get(routes::list_monitors).post(routes::create_monitors),
        )
        .route("/monitors/{id}", delete(routes::delete_monitor))
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    println!("Pluse backend is running on http://localhost:3000");
    axum::serve(listener, app).await?;
    Ok(())
}
