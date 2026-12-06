use chrono::{DateTime, Duration, Utc};
use sqlx::types::Uuid;

pub const MAX_RESET_REQUESTS_PER_WINDOW: i64 = 3;
pub const RESET_REQUEST_WINDOW: chrono::Duration = Duration::hours(24);
pub const RESET_TOKEN_TTL: chrono::Duration = Duration::hours(1);
pub const RESET_EMAIL_SUBJECT: &str = "Reset your thaichess.org password";

#[derive(Debug, PartialEq, Eq)]
pub enum PasswordResetTokenError {
    Expired,
    AlreadyUsed,
}

// Mirrors one row of the `password_reset_tokens` table 1:1
pub struct PasswordResetToken {
    pub id: Uuid, // this is the reset email token
    pub user_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
}

impl PasswordResetToken {
    pub fn validate(&self, now: DateTime<Utc>) -> Result<(), PasswordResetTokenError> {
        if self.used_at.is_some() {
            return Err(PasswordResetTokenError::AlreadyUsed);
        }
        if self.expires_at < now {
            return Err(PasswordResetTokenError::Expired);
        }
        Ok(())
    }
}

pub fn is_rate_limited(recent_requests: i64) -> bool {
    recent_requests >= MAX_RESET_REQUESTS_PER_WINDOW
}

pub fn build_reset_email_body(reset_link: &str) -> String {
    format!(
        "Please click the following link to reset your password: {}\n\nThis link is only valid for {} minutes. If you didn't request a password reset, you can ignore this email.",
        reset_link,
        RESET_TOKEN_TTL.num_minutes()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(
        created_at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
        used_at: Option<DateTime<Utc>>,
    ) -> PasswordResetToken {
        PasswordResetToken {
            id: Uuid::nil(),
            user_id: Uuid::nil(),
            created_at,
            expires_at,
            used_at,
        }
    }

    #[test]
    fn token_is_valid_when_not_used_and_not_expired() {
        let now = Utc::now();
        let token = sample(now - Duration::hours(1), now + Duration::hours(1), None);
        assert!(token.validate(now).is_ok());
    }

    #[test]
    fn token_is_not_valid_when_already_used() {
        let now = Utc::now();
        let token = sample(
            now - Duration::hours(1),
            now + Duration::hours(1),
            Some(now - Duration::minutes(10)),
        );
        assert_eq!(
            token.validate(now),
            Err(PasswordResetTokenError::AlreadyUsed)
        );
    }

    #[test]
    fn token_is_not_valid_when_expired() {
        let now = Utc::now();
        let token = sample(now - Duration::hours(2), now - Duration::seconds(1), None);
        assert_eq!(token.validate(now), Err(PasswordResetTokenError::Expired));
    }

    #[test]
    fn already_used_fails_first() {
        let now = Utc::now();
        let token = sample(
            now - Duration::hours(2),
            now - Duration::hours(1),
            Some(now - Duration::minutes(30)),
        );

        assert_eq!(
            token.validate(now),
            Err(PasswordResetTokenError::AlreadyUsed)
        );
    }

    #[test]
    fn valid_when_expires_at_equals_now() {
        let now = Utc::now();
        // token is still considered valid at the exact instant it expires.
        let token = sample(now - Duration::hours(1), now, None);
        assert!(token.validate(now).is_ok());
    }

    #[test]
    fn is_rate_limited_false_below_max_requests() {
        assert!(!is_rate_limited(MAX_RESET_REQUESTS_PER_WINDOW - 1));
    }

    #[test]
    fn is_rate_limited_true_at_max_requests() {
        assert!(is_rate_limited(MAX_RESET_REQUESTS_PER_WINDOW));
    }

    #[test]
    fn is_rate_limited_true_above_max_requests() {
        assert!(is_rate_limited(MAX_RESET_REQUESTS_PER_WINDOW + 1));
    }

    #[test]
    fn build_reset_email_body_includes_link_and_ttl() {
        let link = "https://thaichess.org/reset?token=abc123";
        let body = build_reset_email_body(link);
        assert!(body.contains(link));
        assert!(body.contains(&format!("{} minutes", RESET_TOKEN_TTL.num_minutes())));
    }
}
