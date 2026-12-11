use laravel::db::{self, values};
use laravel::hash::{self, Password};
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::str;
use laravel::time::ToSpan;
use serde_json::json;

use crate::config::wallet::WalletConfig;
use crate::modules::identity::guard::hash_token;
use crate::modules::identity::mail::{EmailVerificationCodeMail, PasswordResetCodeMail};
use crate::modules::identity::models::{PersonalAccessToken, User, UserStatus, VerificationCode, VerificationPurpose};
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

const MAX_PIN_ATTEMPTS: i32 = 5;
const PIN_LOCKOUT_MINUTES: i64 = 15;

pub struct RequestContext {
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

impl RequestContext {
    pub fn from_request(request: &Request) -> Self {
        Self {
            ip_address: Some(request.ip().to_string()),
            user_agent: request.header("user-agent").map(str::to_owned),
        }
    }
}

pub fn normalize_username(raw: &str) -> String {
    raw.trim().trim_start_matches('@').to_lowercase()
}

pub fn normalize_mobile(raw: &str) -> Result<String, DomainError> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| *c != ' ' && *c != '-' && *c != '(' && *c != ')')
        .collect();

    let Some(digits) = cleaned.strip_prefix('+') else {
        return Err(DomainError::InvalidStateTransition {
            message: "Mobile number must start with '+' and country code (E.164).".to_owned(),
        });
    };

    if !(8..=15).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DomainError::InvalidStateTransition {
            message: "Mobile number must contain 8 to 15 digits after '+'.".to_owned(),
        });
    }

    Ok(cleaned)
}

pub fn is_valid_pin(pin: &str) -> bool {
    (4..=6).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit())
}

pub async fn issue_token(user_id: i64, device_name: &str, ctx: &RequestContext) -> laravel::Result<String> {
    let cfg = laravel::config();
    let wallet_cfg = cfg.section::<WalletConfig>();
    let plain = format!("vpt_{}", str::random(48));
    let hash = hash_token(&plain);
    let expires_at = laravel::now().plus(wallet_cfg.token_ttl_days.days()).timestamp();

    create!(PersonalAccessToken {
        user_id,
        name: device_name,
        token_hash: hash,
        expires_at: Some(expires_at),
        ip_address: ctx.ip_address.clone(),
        user_agent: ctx.user_agent.clone(),
    })
    .await?;

    Ok(plain)
}

pub async fn revoke_token(plain_bearer: &str) -> laravel::Result<()> {
    let hash = hash_token(plain_bearer);
    let now = laravel::now().timestamp();

    db::table("personal_access_tokens")
        .filter(db::col("token_hash").eq(hash) & db::col("revoked_at").is_null())
        .update(values! { revoked_at: now, updated_at: now })
        .await?;

    Ok(())
}

pub async fn revoke_other_tokens(user_id: i64, current_bearer: &str) -> laravel::Result<()> {
    let current_hash = hash_token(current_bearer);
    let now = laravel::now().timestamp();

    db::table("personal_access_tokens")
        .filter(
            db::col("user_id").eq(user_id) & db::col("revoked_at").is_null() & db::col("token_hash").ne(current_hash),
        )
        .update(values! { revoked_at: now, updated_at: now })
        .await?;

    Ok(())
}

pub async fn revoke_all_tokens(user_id: i64) -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    db::table("personal_access_tokens")
        .filter(db::col("user_id").eq(user_id) & db::col("revoked_at").is_null())
        .update(values! { revoked_at: now, updated_at: now })
        .await?;

    Ok(())
}

pub async fn issue_email_verification(user: &User) -> laravel::Result<()> {
    if user.has_verified_email() {
        return Ok(());
    }

    let cfg = laravel::config();
    let wallet_cfg = cfg.section::<WalletConfig>();
    let ttl_minutes = wallet_cfg.verification_code_ttl_minutes;
    let uuid = str::uuid();
    let bytes = uuid.as_bytes();
    let n = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 900_000 + 100_000;
    let code = format!("{n:06}");
    let now = laravel::now();
    let now_ts = now.timestamp();
    let expires_at = now.plus(ttl_minutes.minutes()).timestamp();

    db::table("verification_codes")
        .filter(
            db::col("user_id").eq(user.id)
                & db::col("purpose").eq(VerificationPurpose::EmailVerification)
                & db::col("consumed_at").is_null(),
        )
        .update(values! { consumed_at: now_ts })
        .await?;

    create!(VerificationCode {
        user_id: user.id,
        purpose: VerificationPurpose::EmailVerification,
        code_hash: hash_token(&code),
        expires_at,
        created_at: now_ts,
    })
    .await?;

    mail::to(user)
        .queue(EmailVerificationCodeMail {
            name: user.name.clone(),
            code,
            expires_minutes: ttl_minutes,
        })
        .await?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn register_user(
    name: String,
    username: String,
    email: String,
    mobile: String,
    default_currency: String,
    password: Password,
    device_name: String,
    ctx: RequestContext,
) -> laravel::Result<(User, String)> {
    let username = normalize_username(&username);
    let email = email.trim().to_lowercase();
    let mobile = normalize_mobile(&mobile)?;
    let currency = default_currency.trim().to_uppercase();

    let active_currency = crate::modules::ledger::fx::get_active_currency(&currency).await?;
    let currency_code = active_currency.code;

    let user = db::transaction(async |_| {
        let user = create!(User {
            name: &name,
            username: &username,
            email: &email,
            mobile: &mobile,
            default_currency: &currency_code,
            password: &password,
            locale: "en",
            theme: "system",
        })
        .await?;

        crate::modules::ledger::engine::provision_user_core_accounts(user.id, &currency_code).await?;

        Ok(user)
    })
    .await?;

    let token = issue_token(user.id, &device_name, &ctx).await?;
    issue_email_verification(&user).await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "identity.registered".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(user.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "username": user.username,
            "default_currency": user.default_currency,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok((user, token))
}

pub async fn find_by_identifier(identifier: &str) -> laravel::Result<Option<User>> {
    let trimmed = identifier.trim();
    if trimmed.contains('@') && !trimmed.starts_with('@') {
        return User::first_where(User::email.eq(trimmed.to_lowercase())).await;
    }

    if (trimmed.starts_with('+') || trimmed.chars().all(|c| c.is_ascii_digit() || c == ' ' || c == '-'))
        && let Ok(mobile) = normalize_mobile(trimmed)
    {
        return User::first_where(User::mobile.eq(mobile)).await;
    }

    let uname = normalize_username(trimmed);
    User::first_where(User::username.eq(uname)).await
}

pub async fn login_user(
    identifier: &str,
    password: &Password,
    device_name: &str,
    ctx: RequestContext,
) -> laravel::Result<(User, String)> {
    let limit = Limit::per_minute(5);
    let ip = ctx.ip_address.as_deref().unwrap_or("unknown");
    let key = format!("api_login:{}|{}", identifier.trim().to_lowercase(), ip);

    rate_limit::check(&key, limit).await??;

    let Some(mut user) = find_by_identifier(identifier).await? else {
        rate_limit::hit(&key, limit).await?;
        return Err(DomainError::InvalidCredentials.into());
    };

    if !hash::check(password, &user.password).await {
        rate_limit::hit(&key, limit).await?;
        return Err(DomainError::InvalidCredentials.into());
    }

    if user.is_deactivated() {
        return Err(DomainError::AccountDeactivated.into());
    }

    if hash::needs_rehash(&user.password) {
        let new_hash = hash::make(password).await?;
        update!(user { password: new_hash }).await?;
    }

    rate_limit::clear(&key).await?;

    let token = issue_token(user.id, device_name, &ctx).await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "identity.logged_in".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(user.id.to_string()),
        before_json: None,
        after_json: Some(json!({ "device_name": device_name })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok((user, token))
}

pub async fn verify_email_code(mut user: User, code: &str) -> laravel::Result<User> {
    if user.has_verified_email() {
        return Ok(user);
    }

    let now = laravel::now().timestamp();
    let code_hash = hash_token(code.trim());

    let Some(record) = VerificationCode::query()
        .filter(
            VerificationCode::user_id.eq(user.id)
                & VerificationCode::purpose.eq(VerificationPurpose::EmailVerification)
                & VerificationCode::code_hash.eq(&code_hash)
                & VerificationCode::consumed_at.is_null()
                & VerificationCode::expires_at.gt(now),
        )
        .first()
        .await?
    else {
        return Err(DomainError::InvalidStateTransition {
            message: "Verification code is invalid or expired.".to_owned(),
        }
        .into());
    };

    db::transaction(async |_| {
        db::table("verification_codes")
            .filter(db::col("id").eq(record.id))
            .update(values! { consumed_at: now })
            .await?;

        update!(user {
            email_verified_at: Some(now),
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(user)
}

pub async fn send_password_reset(email: &str) -> laravel::Result<()> {
    let email = email.trim().to_lowercase();
    let Some(user) = User::first_where(User::email.eq(&email)).await? else {
        return Ok(());
    };

    if user.is_deactivated() {
        return Ok(());
    }

    let cfg = laravel::config();
    let wallet_cfg = cfg.section::<WalletConfig>();
    let ttl_minutes = wallet_cfg.password_reset_ttl_minutes;
    let plain_token = str::random(32);
    let now = laravel::now();
    let now_ts = now.timestamp();
    let expires_at = now.plus(ttl_minutes.minutes()).timestamp();

    db::table("verification_codes")
        .filter(
            db::col("user_id").eq(user.id)
                & db::col("purpose").eq(VerificationPurpose::PasswordReset)
                & db::col("consumed_at").is_null(),
        )
        .update(values! { consumed_at: now_ts })
        .await?;

    create!(VerificationCode {
        user_id: user.id,
        purpose: VerificationPurpose::PasswordReset,
        code_hash: hash_token(&plain_token),
        expires_at,
        created_at: now_ts,
    })
    .await?;

    mail::to(&user)
        .queue(PasswordResetCodeMail {
            name: user.name.clone(),
            token: plain_token,
            expires_minutes: ttl_minutes,
        })
        .await?;

    Ok(())
}

pub async fn reset_password(
    email: &str,
    token: &str,
    new_password: &Password,
    ctx: RequestContext,
) -> laravel::Result<()> {
    let email = email.trim().to_lowercase();
    let Some(mut user) = User::first_where(User::email.eq(&email)).await? else {
        return Err(DomainError::InvalidStateTransition {
            message: "Password reset token is invalid or expired.".to_owned(),
        }
        .into());
    };

    let now = laravel::now().timestamp();
    let code_hash = hash_token(token.trim());

    let Some(record) = VerificationCode::query()
        .filter(
            VerificationCode::user_id.eq(user.id)
                & VerificationCode::purpose.eq(VerificationPurpose::PasswordReset)
                & VerificationCode::code_hash.eq(&code_hash)
                & VerificationCode::consumed_at.is_null()
                & VerificationCode::expires_at.gt(now),
        )
        .first()
        .await?
    else {
        return Err(DomainError::InvalidStateTransition {
            message: "Password reset token is invalid or expired.".to_owned(),
        }
        .into());
    };

    let new_hash = hash::make(new_password).await?;
    let user_id = user.id;

    db::transaction(async |_| {
        db::table("verification_codes")
            .filter(db::col("id").eq(record.id))
            .update(values! { consumed_at: now })
            .await?;

        update!(user { password: new_hash }).await?;
        revoke_all_tokens(user_id).await?;

        Ok(())
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user_id),
        action: "identity.password_reset".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(user_id.to_string()),
        before_json: None,
        after_json: None,
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(())
}

pub async fn update_password(
    mut user: User,
    current_password: &Password,
    new_password: &Password,
    current_bearer: Option<&str>,
    ctx: RequestContext,
) -> laravel::Result<()> {
    if !hash::check(current_password, &user.password).await {
        return Err(DomainError::InvalidCredentials.into());
    }

    let new_hash = hash::make(new_password).await?;
    let user_id = user.id;

    db::transaction(async |_| {
        update!(user { password: new_hash }).await?;

        if let Some(bearer) = current_bearer {
            revoke_other_tokens(user_id, bearer).await?;
        }

        Ok(())
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user_id),
        action: "identity.password_updated".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(user_id.to_string()),
        before_json: None,
        after_json: None,
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(())
}

pub async fn set_pin(
    mut user: User,
    current_password: &Password,
    pin: &str,
    ctx: RequestContext,
) -> laravel::Result<()> {
    if !hash::check(current_password, &user.password).await {
        return Err(DomainError::InvalidCredentials.into());
    }

    if !is_valid_pin(pin) {
        return Err(DomainError::InvalidStateTransition {
            message: "Transaction PIN must be 4 to 6 digits.".to_owned(),
        }
        .into());
    }

    let pin_hash = hash::make(pin).await?;
    let user_id = user.id;

    update!(user {
        transaction_pin_hash: Some(pin_hash),
        pin_failed_attempts: 0,
        pin_locked_until: None::<laravel::time::Timestamp>,
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user_id),
        action: "identity.pin_updated".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(user_id.to_string()),
        before_json: None,
        after_json: None,
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(())
}

pub async fn verify_pin(user: &mut User, pin: &str) -> laravel::Result<()> {
    let Some(ref stored_hash) = user.transaction_pin_hash else {
        return Err(DomainError::PinNotSet.into());
    };

    if user.is_pin_locked() {
        return Err(DomainError::PinLocked.into());
    }

    if hash::check(pin, stored_hash).await {
        if user.pin_failed_attempts > 0 || user.pin_locked_until.is_some() {
            db::table("users")
                .filter(db::col("id").eq(user.id))
                .update(values! {
                    pin_failed_attempts: 0,
                    pin_locked_until: None::<laravel::time::Timestamp>,
                })
                .await?;
            user.pin_failed_attempts = 0;
            user.pin_locked_until = None;
        }
        return Ok(());
    }

    let next_attempts = user.pin_failed_attempts + 1;
    if next_attempts >= MAX_PIN_ATTEMPTS {
        let locked_until = laravel::now().plus(PIN_LOCKOUT_MINUTES.minutes()).timestamp();
        db::table("users")
            .filter(db::col("id").eq(user.id))
            .update(values! {
                pin_failed_attempts: next_attempts,
                pin_locked_until: Some(locked_until),
            })
            .await?;
        return Err(DomainError::PinLocked.into());
    }

    db::table("users")
        .filter(db::col("id").eq(user.id))
        .update(values! { pin_failed_attempts: next_attempts })
        .await?;

    Err(DomainError::InvalidPin {
        remaining_attempts: MAX_PIN_ATTEMPTS - next_attempts,
    }
    .into())
}

pub async fn deactivate_account(
    mut user: User,
    password: &Password,
    pin: Option<&str>,
    ctx: RequestContext,
) -> laravel::Result<()> {
    if user.is_super_admin {
        return Err(DomainError::DeactivationBlocked {
            reason: "Super Admin account cannot be self-deactivated.".to_owned(),
        }
        .into());
    }

    if !hash::check(password, &user.password).await {
        return Err(DomainError::InvalidCredentials.into());
    }

    if user.has_pin() {
        let Some(pin_value) = pin else {
            return Err(DomainError::InvalidPin {
                remaining_attempts: MAX_PIN_ATTEMPTS - user.pin_failed_attempts,
            }
            .into());
        };
        verify_pin(&mut user, pin_value).await?;
    }

    ensure_zero_obligations(user.id).await?;

    let now = laravel::now().timestamp();
    let user_id = user.id;

    db::transaction(async |_| {
        update!(user {
            status: UserStatus::Deactivated,
            deactivated_at: Some(now),
        })
        .await?;

        revoke_all_tokens(user_id).await?;
        Ok(())
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user_id),
        action: "identity.deactivated".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(user_id.to_string()),
        before_json: None,
        after_json: Some(json!({ "status": "deactivated" })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(())
}

/// Verifies the user holds zero funds or pending obligations before deactivation.
/// Phase 4 will extend this for savings accounts.
async fn ensure_zero_obligations(user_id: i64) -> laravel::Result<()> {
    let total_balance = crate::modules::ledger::engine::total_user_balance_minor(user_id).await?;
    if total_balance > 0 {
        return Err(DomainError::DeactivationBlocked {
            reason: "Withdraw or transfer your remaining wallet and savings balances before deactivating.".to_owned(),
        }
        .into());
    }

    if let Some(reason) = crate::modules::wallet::limits::has_pending_obligations(user_id).await? {
        return Err(DomainError::DeactivationBlocked { reason }.into());
    }

    Ok(())
}
