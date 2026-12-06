use crate::startup::new_test_app;
use axum::http::StatusCode;
use axum_test::TestServer;
use sqlx::types::Uuid;

const OLD_PASSWORD: &str = "password123";
const NEW_PASSWORD: &str = "brandNewPassword456";

const RESET_EMAIL_SENT_MESSAGE: &str =
    "If that email address is registered, we've sent a link to reset your password.";
const INVALID_TOKEN_MESSAGE: &str =
    "This password reset link is invalid or has expired. Please request a new one.";

async fn sign_up(server: &TestServer, username: &str) {
    server
        .post("/users")
        .form(&serde_json::json!({
            "username": username,
            "email": format!("{username}@example.com"),
            "password": OLD_PASSWORD,
        }))
        .await;
}

// Signs in and checks the response status. Because the test server saves
// cookies, a successful sign-in also makes later requests in the same test
// send the session cookie automatically.
async fn assert_sign_in(server: &TestServer, username: &str, password: &str, expected: StatusCode) {
    let request = server.post("/sign-in").form(&serde_json::json!({
        "username": username,
        "password": password,
    }));
    // The test server fails any non-2xx response by default, so tell it
    // when we expect a failure.
    let request = if expected.is_success() {
        request.expect_success()
    } else {
        request.expect_failure()
    };
    assert_eq!(request.await.status_code(), expected);
}

// Asks for a reset email for `{username}@example.com`, and returns the
// newest reset token for that user, read straight from the database (the
// real token only travels by email, which tests don't receive).
async fn request_reset_and_get_token(app: &crate::startup::TestApp, username: &str) -> Uuid {
    request_reset(app, username).await;

    sqlx::query_scalar!(
        r#"SELECT t.id as "id!" FROM password_reset_tokens t
           JOIN users u ON u.id = t.user_id
           WHERE u.username = $1
           ORDER BY t.created_at DESC
           LIMIT 1"#,
        username
    )
    .fetch_one(&app._db_pool)
    .await
    .expect("Failed to fetch reset token")
}

// Sends a reset request for `{username}@example.com` and returns the
// response, which should always be a 200 with the generic message.
async fn request_reset(app: &crate::startup::TestApp, username: &str) -> axum_test::TestResponse {
    app.server
        .post("/password-reset")
        .form(&serde_json::json!({ "email": format!("{username}@example.com") }))
        .await
}

// Counts every reset token the user has ever been issued, i.e. how many reset
// emails were actually sent.
async fn token_count(app: &crate::startup::TestApp, username: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) as "count!" FROM password_reset_tokens t
           JOIN users u ON u.id = t.user_id
           WHERE u.username = $1"#,
        username
    )
    .fetch_one(&app._db_pool)
    .await
    .expect("Failed to count reset tokens")
}

#[tokio::test]
async fn unknown_and_registered_emails_get_identical_responses() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;

    let registered = app
        .server
        .post("/password-reset")
        .form(&serde_json::json!({ "email": "thaiChessMaster@example.com" }))
        .await;
    let unknown = app
        .server
        .post("/password-reset")
        .form(&serde_json::json!({ "email": "nobody@example.com" }))
        .await;

    // Same status and same body, so the endpoint doesn't reveal which
    // emails have accounts.
    assert_eq!(registered.status_code(), StatusCode::OK);
    assert_eq!(unknown.status_code(), StatusCode::OK);
    assert_eq!(registered.text(), unknown.text());

    let body: serde_json::Value = registered.json();
    assert_eq!(body["message"], RESET_EMAIL_SENT_MESSAGE);
}

#[tokio::test]
async fn request_creates_a_token() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;

    let token = request_reset_and_get_token(&app, "thaiChessMaster").await;

    // The token is fresh: not used, and expires in about an hour.
    let (used_at, expires_at) = sqlx::query!(
        "SELECT used_at, expires_at FROM password_reset_tokens WHERE id = $1",
        token
    )
    .fetch_one(&app._db_pool)
    .await
    .map(|row| (row.used_at, row.expires_at))
    .expect("Failed to fetch reset token row");
    assert!(used_at.is_none());
    assert!(expires_at > chrono::Utc::now() + chrono::Duration::minutes(55));

    assert_eq!(token_count(&app, "thaiChessMaster").await, 1);
}

#[tokio::test]
async fn email_lookup_ignores_letter_case() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;

    // Different capitalisation from the sign-up email.
    app.server
        .post("/password-reset")
        .form(&serde_json::json!({ "email": "THAICHESSMASTER@EXAMPLE.COM" }))
        .await;

    assert_eq!(token_count(&app, "thaiChessMaster").await, 1);
}

#[tokio::test]
async fn fourth_request_in_the_window_is_silently_dropped() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;

    // The first three requests each send an email.
    for _ in 0..3 {
        request_reset(&app, "thaiChessMaster").await;
    }
    assert_eq!(token_count(&app, "thaiChessMaster").await, 3);

    // The fourth gets the exact same answer as an unknown email, so the
    // limit doesn't reveal that the account exists...
    let limited = request_reset(&app, "thaiChessMaster").await;
    let unknown = request_reset(&app, "nobody").await;
    assert_eq!(limited.status_code(), StatusCode::OK);
    assert_eq!(limited.text(), unknown.text());

    // ...but no token was created, so no email went out.
    assert_eq!(token_count(&app, "thaiChessMaster").await, 3);
}

#[tokio::test]
async fn requests_older_than_the_window_stop_counting() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;

    // Use up the limit.
    for _ in 0..3 {
        request_reset(&app, "thaiChessMaster").await;
    }

    // Pretend those requests happened over a day ago instead of waiting.
    sqlx::query!("UPDATE password_reset_tokens SET created_at = now() - interval '25 hours'")
        .execute(&app._db_pool)
        .await
        .expect("Failed to backdate reset tokens");

    // The account can request a reset again without an admin stepping in.
    request_reset(&app, "thaiChessMaster").await;
    assert_eq!(token_count(&app, "thaiChessMaster").await, 4);
}

#[tokio::test]
async fn rate_limit_is_per_account() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;
    sign_up(&app.server, "anotherPlayer").await;

    // Use up the first account's limit.
    for _ in 0..3 {
        request_reset(&app, "thaiChessMaster").await;
    }

    // A different account is unaffected.
    request_reset(&app, "anotherPlayer").await;
    assert_eq!(token_count(&app, "anotherPlayer").await, 1);
}

#[tokio::test]
async fn malformed_email_is_a_bad_request() {
    let app = new_test_app().await;

    let response = app
        .server
        .post("/password-reset")
        .form(&serde_json::json!({ "email": "not-an-email" }))
        .expect_failure()
        .await;
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn confirm_changes_the_password_and_signs_out_every_session() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;
    // Signing in saves a session cookie on the test server.
    assert_sign_in(&app.server, "thaiChessMaster", OLD_PASSWORD, StatusCode::OK).await;
    assert_eq!(
        app.server.get("/users/me").await.status_code(),
        StatusCode::OK
    );

    let token = request_reset_and_get_token(&app, "thaiChessMaster").await;
    let response = app
        .server
        .post("/password-reset/confirm")
        .form(&serde_json::json!({
            "token": token.to_string(),
            "password": NEW_PASSWORD,
        }))
        .await;
    assert_eq!(response.status_code(), StatusCode::OK);

    // The old session cookie has been revoked.
    let response = app.server.get("/users/me").expect_failure().await;
    assert_eq!(response.status_code(), StatusCode::UNAUTHORIZED);

    // The old password no longer works, the new one does.
    assert_sign_in(
        &app.server,
        "thaiChessMaster",
        OLD_PASSWORD,
        StatusCode::UNAUTHORIZED,
    )
    .await;
    assert_sign_in(&app.server, "thaiChessMaster", NEW_PASSWORD, StatusCode::OK).await;
}

#[tokio::test]
async fn successful_reset_invalidates_older_unused_tokens() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;

    // Two reset emails were sent; the user clicks the newer one.
    let older = request_reset_and_get_token(&app, "thaiChessMaster").await;
    let newer = request_reset_and_get_token(&app, "thaiChessMaster").await;
    assert_ne!(older, newer);

    app.server
        .post("/password-reset/confirm")
        .form(&serde_json::json!({
            "token": newer.to_string(),
            "password": NEW_PASSWORD,
        }))
        .await;

    // The older link can't be used to change the password again.
    let response = app
        .server
        .post("/password-reset/confirm")
        .form(&serde_json::json!({
            "token": older.to_string(),
            "password": "yetAnotherPassword789",
        }))
        .expect_failure()
        .await;
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn used_token_is_rejected() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;
    let token = request_reset_and_get_token(&app, "thaiChessMaster").await;

    // First use works.
    app.server
        .post("/password-reset/confirm")
        .form(&serde_json::json!({
            "token": token.to_string(),
            "password": NEW_PASSWORD,
        }))
        .await;

    // Second use of the same token is refused.
    let response = app
        .server
        .post("/password-reset/confirm")
        .form(&serde_json::json!({
            "token": token.to_string(),
            "password": "yetAnotherPassword789",
        }))
        .expect_failure()
        .await;
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
    let body: serde_json::Value = response.json();
    assert_eq!(body["message"], INVALID_TOKEN_MESSAGE);
}

#[tokio::test]
async fn expired_token_is_rejected() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;
    let token = request_reset_and_get_token(&app, "thaiChessMaster").await;

    // Push the token's expiry into the past instead of waiting an hour.
    sqlx::query!(
        "UPDATE password_reset_tokens SET expires_at = now() - interval '1 minute' WHERE id = $1",
        token
    )
    .execute(&app._db_pool)
    .await
    .expect("Failed to expire reset token");

    let response = app
        .server
        .post("/password-reset/confirm")
        .form(&serde_json::json!({
            "token": token.to_string(),
            "password": NEW_PASSWORD,
        }))
        .expect_failure()
        .await;
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
    let body: serde_json::Value = response.json();
    assert_eq!(body["message"], INVALID_TOKEN_MESSAGE);

    // The password didn't change.
    assert_sign_in(&app.server, "thaiChessMaster", OLD_PASSWORD, StatusCode::OK).await;
}

#[tokio::test]
async fn malformed_and_unknown_tokens_are_rejected() {
    let app = new_test_app().await;

    // Not a UUID at all, and a UUID that was never issued.
    for token in ["not-a-uuid".to_string(), Uuid::nil().to_string()] {
        let response = app
            .server
            .post("/password-reset/confirm")
            .form(&serde_json::json!({
                "token": token,
                "password": NEW_PASSWORD,
            }))
            .expect_failure()
            .await;
        assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
        let body: serde_json::Value = response.json();
        assert_eq!(body["message"], INVALID_TOKEN_MESSAGE);
    }
}

#[tokio::test]
async fn weak_new_password_is_rejected_and_token_stays_usable() {
    let app = new_test_app().await;
    sign_up(&app.server, "thaiChessMaster").await;
    let token = request_reset_and_get_token(&app, "thaiChessMaster").await;

    // Too short for the sign-up password rules.
    let response = app
        .server
        .post("/password-reset/confirm")
        .form(&serde_json::json!({
            "token": token.to_string(),
            "password": "short",
        }))
        .expect_failure()
        .await;
    assert_eq!(response.status_code(), StatusCode::BAD_REQUEST);
    let body: serde_json::Value = response.json();
    assert_eq!(body["error"], "password");

    // The failed attempt didn't use up the token, so the user can retry.
    let response = app
        .server
        .post("/password-reset/confirm")
        .form(&serde_json::json!({
            "token": token.to_string(),
            "password": NEW_PASSWORD,
        }))
        .await;
    assert_eq!(response.status_code(), StatusCode::OK);
}
