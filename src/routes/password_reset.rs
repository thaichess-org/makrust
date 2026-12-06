use crate::domain::{
    Password, PasswordError, PasswordResetToken, RESET_EMAIL_SUBJECT, RESET_REQUEST_WINDOW,
    RESET_TOKEN_TTL, UserEmail, build_reset_email_body, is_rate_limited, send_email,
};
use crate::routes::AppState;
use axum::Json;
use axum::extract::{Form, State};
use axum::http::StatusCode;
use chrono::Utc;
use sqlx::postgres::PgPool;
use sqlx::types::Uuid;

const RESET_EMAIL_SENT_MESSAGE: &str =
    "If that email address is registered, we've sent a link to reset your password.";
const INVALID_TOKEN_MESSAGE: &str =
    "This password reset link is invalid or has expired. Please request a new one.";
const INVALID_PASSWORD_MESSAGE: &str =
    "Password must be at least 8 characters long, and no longer than 64. No space allowed.";
const SERVER_ERROR_MESSAGE: &str = "Application error occurred. Please try again";
const PASSWORD_UPDATED_MESSAGE: &str =
    "Your password has been reset. Please sign in with your new password.";

#[derive(serde::Deserialize)]
pub(crate) struct PasswordResetRequest {
    email: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct PasswordResetConfirm {
    token: String,
    password: String,
}

#[derive(Debug, serde::Serialize)]
pub struct MessageResponse {
    message: &'static str,
}

#[derive(Debug, serde::Serialize)]
pub struct ErrorResponse {
    error: &'static str,
    message: &'static str,
}

type ApiError = (StatusCode, Json<ErrorResponse>);

fn api_error(status: StatusCode, error: &'static str, message: &'static str) -> ApiError {
    (status, Json(ErrorResponse { error, message }))
}

// TODO: log error later
fn server_error() -> ApiError {
    api_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "server",
        SERVER_ERROR_MESSAGE,
    )
}

fn invalid_token_error() -> ApiError {
    api_error(StatusCode::BAD_REQUEST, "token", INVALID_TOKEN_MESSAGE)
}

struct ResetCandidate {
    id: Uuid,
    email: String,
}

// Every outcome that must not reveal whether the email has an account
// (unknown email, rate-limited account, email sent) returns this.
fn reset_email_sent() -> Json<MessageResponse> {
    Json(MessageResponse {
        message: RESET_EMAIL_SENT_MESSAGE,
    })
}

pub async fn request_password_reset(
    State(app_state): State<AppState>,
    Form(request): Form<PasswordResetRequest>,
) -> Result<Json<MessageResponse>, ApiError> {
    let db_pool = &app_state.db_pool;

    let email = UserEmail::parse(request.email).map_err(|_| {
        api_error(
            StatusCode::BAD_REQUEST,
            "email",
            "Please use a valid email.",
        )
    })?;

    // Everything below runs in one transaction so the row lock taken on the
    // user (see `FOR UPDATE`) is held until the new token is committed.
    let mut tx = db_pool.begin().await.map_err(|_| server_error())?;

    // `$1::citext` matters: sqlx sends a Rust `&str` as TEXT, and
    // `citext = text` falls back to plain (case-sensitive) text comparison.
    // Casting the parameter keeps the comparison citext = citext, so
    // "Foo@Example.com" finds the account registered as "foo@example.com".
    let user = sqlx::query_as!(
        ResetCandidate,
        r#"SELECT id, email::TEXT as "email!"
           FROM users WHERE email = $1::citext
           FOR UPDATE"#,
        email.as_ref()
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| server_error())?;

    let Some(user) = user else {
        return Ok(reset_email_sent());
    };

    let recent_requests = sqlx::query_scalar!(
        r#"SELECT count(*) as "count!" FROM password_reset_tokens
           WHERE user_id = $1 AND created_at > $2"#,
        user.id,
        Utc::now() - RESET_REQUEST_WINDOW
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| server_error())?;

    // max 3 attemps in 24h
    if is_rate_limited(recent_requests) {
        return Ok(reset_email_sent());
    }

    let token_id = sqlx::query_scalar!(
        r#"INSERT INTO password_reset_tokens (user_id, expires_at)
           VALUES ($1, $2)
           RETURNING id"#,
        user.id,
        Utc::now() + RESET_TOKEN_TTL
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| server_error())?;

    tx.commit().await.map_err(|_| server_error())?;

    let reset_link = format!(
        "{}/reset-password?token={}",
        app_state.auth.frontend_origin, token_id
    );

    let email_settings = app_state.email.clone();

    tokio::spawn(async move {
        // TODO: log error later
        let _ = send_email(
            user.email,
            RESET_EMAIL_SUBJECT.to_string(),
            build_reset_email_body(&reset_link),
            &email_settings,
        )
        .await;
    });

    Ok(reset_email_sent())
}

pub async fn confirm_password_reset(
    State(db_pool): State<PgPool>,
    Form(confirm): Form<PasswordResetConfirm>,
) -> Result<Json<MessageResponse>, ApiError> {
    let token_id = Uuid::parse_str(&confirm.token).map_err(|_| invalid_token_error())?;

    let token = sqlx::query_as!(
        PasswordResetToken,
        r#"SELECT id, user_id, created_at, expires_at, used_at
           FROM password_reset_tokens WHERE id = $1"#,
        token_id
    )
    .fetch_optional(&db_pool)
    .await
    .map_err(|_| server_error())?
    .ok_or_else(invalid_token_error)?;

    token
        .validate(Utc::now())
        .map_err(|_| invalid_token_error())?;

    let password_hash = Password::parse(confirm.password)
        .and_then(|password| password.hash())
        .map_err(|err| match err {
            PasswordError::InvalidPassword => api_error(
                StatusCode::BAD_REQUEST,
                "password",
                INVALID_PASSWORD_MESSAGE,
            ),
            PasswordError::HashingError(_) => server_error(),
        })?;

    let mut tx = db_pool.begin().await.map_err(|_| server_error())?;

    let claimed = sqlx::query!(
        r#"UPDATE password_reset_tokens SET used_at = now()
           WHERE id = $1 AND used_at IS NULL AND expires_at >= now()"#,
        token.id
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| server_error())?
    .rows_affected();

    // Someone else redeemed it (or it expired) since we checked above.
    if claimed == 0 {
        return Err(invalid_token_error());
    }

    // invalidate unused reset tokens
    sqlx::query!(
        r#"UPDATE password_reset_tokens SET used_at = now()
           WHERE user_id = $1 AND used_at IS NULL"#,
        token.user_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| server_error())?;

    sqlx::query!(
        "UPDATE users SET password_hash = $1 WHERE id = $2",
        password_hash,
        token.user_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| server_error())?;

    // Sign the user out on every device, like `sign_out` does but for all
    // of the account's active sessions.
    sqlx::query!(
        r#"UPDATE sessions SET revoked_at = now()
           WHERE user_id = $1 AND revoked_at IS NULL"#,
        token.user_id
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| server_error())?;

    tx.commit().await.map_err(|_| server_error())?;

    Ok(Json(MessageResponse {
        message: PASSWORD_UPDATED_MESSAGE,
    }))
}
