use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};

use crate::{checker, errors::AppError, state::AppState};
use shared::{Monitor, NewMonitor};
use url::Url;

pub async fn list_monitors(State(state): State<AppState>) -> Result<Json<Vec<Monitor>>, AppError> {
    let monitors = sqlx::query_as!(
        Monitor,
        r#"
        SELECT id, url, is_up, status_code, response_ms,
              EXTRACT(EPOCH FROM now() - last_checked_at)::BIGINT AS "checked_secs_ago?"
         FROM monitors
     ORDER BY id
        "#
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(monitors))
}

pub async fn create_monitors(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(new_monitor): Json<NewMonitor>,
) -> Result<(StatusCode, Json<Monitor>), AppError> {
    let url = validate_url(&new_monitor.url.to_string())?;

    let monitors = sqlx::query_as!(
        Monitor,
        r#"
            INSERT INTO monitors(url) VALUES($1)
            RETURNING id, url, is_up , status_code, response_ms,
            EXTRACT(EPOCH FROM now() - last_checked_at)::BIGINT as "checked_secs_ago?"
        "#,
        url
    )
    .fetch_one(&state.pool)
    .await?;

    tracing::info!(client = %client_name(&headers), url = url, "Monitor Added");
    tokio::spawn(async move {
        let id = monitors.id;
        if let Err(err) = checker::check_one(&state, id, &url, None).await {
            tracing::error!("error checking monitor {id}: {err} ");
        };
    });
    Ok((StatusCode::OK, Json(monitors)))
}

pub async fn delete_monitor(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let result = sqlx::query!("DELETE FROM monitors WHERE id=$1", id)
        .execute(&state.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    };
    tracing::info!(id, "monitor removed");
    Ok(StatusCode::NO_CONTENT)
}

pub fn client_name(headers: &HeaderMap) -> String {
    headers
        .get("x-client")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("Unknown")
        .to_string()
}

pub fn validate_url(url: &str) -> Result<String, AppError> {
    let input = url.trim();
    if input.is_empty() {
        return Err(AppError::BadRequest("URL Can't be emtpy".to_string()));
    }
    if input.len() > 1024 {
        return Err(AppError::BadRequest(
            "URL can't be longer than 1024 Characters".to_string(),
        ));
    }
    let url = Url::parse(input).map_err(|_| AppError::BadRequest("Invalid URL".to_string()))?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err(AppError::BadRequest(
            "URL needs to be HTTP/HTTPS".to_string(),
        ));
    }
    Ok(url.to_string())
}
