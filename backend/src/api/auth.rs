use crate::{
    auth::{
        authenticate_credentials, bootstrap_admin, build_session_cookie, create_session,
        extract_token_from_headers, has_any_user, resolve_session, revoke_session, AuthUser,
    },
    error::AppError,
    state::AppState,
};
use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Deserialize)]
pub struct BootstrapPayload {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginPayload {
    pub username: String,
    pub password: String,
}

pub async fn health() -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "service": "he-desk",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

pub async fn auth_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let initialized = has_any_user(&state.pool).await?;
    let user = if let Some(tok) = extract_token_from_headers(&headers) {
        resolve_session(&state.pool, &tok).await?
    } else {
        None
    };

    Ok(Json(json!({
        "initialized": initialized,
        "authenticated": user.is_some(),
        "user": user.map(|u| json!({
            "id": u.user_id,
            "username": u.username,
            "is_admin": u.is_admin,
        })),
    })))
}

pub async fn bootstrap(
    State(state): State<AppState>,
    Json(payload): Json<BootstrapPayload>,
) -> Result<Response, AppError> {
    let user = bootstrap_admin(&state.pool, &payload.username, &payload.password).await?;
    let (token, expires_at) = create_session(&state.pool, user.user_id).await?;
    let cookie = build_session_cookie(&token, state.config.cookie_secure, false);

    let mut resp = (
        StatusCode::CREATED,
        Json(json!({
            "user": {
                "id": user.user_id,
                "username": user.username,
                "is_admin": user.is_admin,
            },
            "expires_at": expires_at,
        })),
    )
        .into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        cookie.parse().map_err(|_| AppError::Internal("cookie header".to_string()))?,
    );
    Ok(resp)
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginPayload>,
) -> Result<Response, AppError> {
    if !has_any_user(&state.pool).await? {
        return Err(AppError::BadRequest(
            "admin account not initialized yet".to_string(),
        ));
    }
    let ip_key = headers
        .get("x-real-ip")
        .or_else(|| headers.get("x-forwarded-for"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("local")
        .split(',')
        .next()
        .unwrap_or("local")
        .trim()
        .to_string();

    state.throttle.check_allowed(&ip_key).await?;

    let Some(user) =
        authenticate_credentials(&state.pool, &payload.username, &payload.password).await?
    else {
        state.throttle.record_failure(&ip_key).await;
        return Err(AppError::Unauthorized(
            "invalid username or password".to_string(),
        ));
    };

    state.throttle.clear(&ip_key).await;
    let (token, expires_at) = create_session(&state.pool, user.user_id).await?;
    let cookie = build_session_cookie(&token, state.config.cookie_secure, false);

    let mut resp = Json(json!({
        "user": {
            "id": user.user_id,
            "username": user.username,
            "is_admin": user.is_admin,
        },
        "expires_at": expires_at,
    }))
    .into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        cookie.parse().map_err(|_| AppError::Internal("cookie header".to_string()))?,
    );
    Ok(resp)
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(tok) = extract_token_from_headers(&headers) {
        let _ = revoke_session(&state.pool, &tok).await;
    }
    let cookie = build_session_cookie("", state.config.cookie_secure, true);
    let mut resp = Json(json!({ "ok": true })).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        cookie.parse().map_err(|_| AppError::Internal("cookie header".to_string()))?,
    );
    Ok(resp)
}

pub async fn me(user: AuthUser) -> impl IntoResponse {
    Json(json!({
        "id": user.user_id,
        "username": user.username,
        "is_admin": user.is_admin,
    }))
}
