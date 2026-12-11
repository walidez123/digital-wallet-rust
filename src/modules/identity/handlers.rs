use laravel::hash::Password;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::modules::admin::rbac;
use crate::modules::identity::actions::{self, RequestContext};
use crate::modules::identity::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, min_length(3), max_length(40), alpha_dash, unique(User::username))]
    pub username: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    pub email: String,
    #[validate(required, max_length(20), unique(User::mobile))]
    pub mobile: String,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub default_currency: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
    #[validate(max_length(100))]
    pub device_name: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[validate(required, max_length(255))]
    pub identifier: String,
    #[validate(required)]
    pub password: Password,
    #[validate(max_length(100))]
    pub device_name: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPasswordInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPasswordInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub token: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::input]
#[validate(authenticated)]
pub struct VerifyEmailInput {
    #[validate(required, min_length(6), max_length(12))]
    pub code: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfileInput {
    #[validate(max_length(120))]
    pub name: Option<String>,
    #[validate(one_of("en", "ar"))]
    pub locale: Option<String>,
    #[validate(one_of("light", "dark", "system"))]
    pub theme: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePasswordInput {
    #[validate(required)]
    pub current_password: Password,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SetPinInput {
    #[validate(required)]
    pub current_password: Password,
    #[validate(required, min_length(4), max_length(6))]
    pub pin: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeactivateAccountInput {
    #[validate(required)]
    pub password: Password,
    pub pin: Option<String>,
}

pub async fn register(input: ValidRequest<RegisterInput>) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);
    let device_name = form.device_name.unwrap_or_else(|| "api".to_owned());

    let (user, token) = actions::register_user(
        form.name,
        form.username,
        form.email,
        form.mobile,
        form.default_currency,
        form.password,
        device_name,
        ctx,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "token": token,
            "token_type": "Bearer",
            "user": user_summary(&user, Vec::new()),
        })),
    ))
}

pub async fn login(input: ValidRequest<LoginInput>) -> laravel::Result<Json<Value>> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);
    let device_name = form.device_name.unwrap_or_else(|| "api".to_owned());

    let (user, token) = actions::login_user(&form.identifier, &form.password, &device_name, ctx).await?;
    let permissions = rbac::user_permission_keys(&user).await?;

    Ok(Json(json!({
        "token": token,
        "token_type": "Bearer",
        "user": user_summary(&user, permissions),
    })))
}

pub async fn logout(request: Request) -> laravel::Result<Json<Value>> {
    if let Some(bearer) = request.bearer_token() {
        actions::revoke_token(bearer).await?;
    }

    Ok(Json(json!({ "message": "Logged out." })))
}

pub async fn logout_other_devices(
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let Some(bearer) = request.bearer_token() else {
        return Ok(Json(json!({ "message": "No active bearer token." })));
    };

    actions::revoke_other_tokens(user.id, bearer).await?;

    Ok(Json(json!({ "message": "Logged out from all other devices." })))
}

pub async fn resend_verification(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    actions::issue_email_verification(&user).await?;

    Ok(Json(json!({
        "message": "If your email is unverified, a verification code has been sent.",
    })))
}

pub async fn verify_email(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<VerifyEmailInput>,
) -> laravel::Result<Json<Value>> {
    let user = actions::verify_email_code(user, &form.code).await?;
    let permissions = rbac::user_permission_keys(&user).await?;

    Ok(Json(json!({
        "message": "Email verified.",
        "user": user_summary(&user, permissions),
    })))
}

pub async fn forgot_password(Valid(form): Valid<ForgotPasswordInput>) -> laravel::Result<Json<Value>> {
    actions::send_password_reset(&form.email).await?;

    Ok(Json(json!({
        "message": "If that email has an account, we have sent a password reset token.",
    })))
}

pub async fn reset_password(input: ValidRequest<ResetPasswordInput>) -> laravel::Result<Json<Value>> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    actions::reset_password(&form.email, &form.token, &form.password, ctx).await?;

    Ok(Json(json!({
        "message": "Password has been reset. Please log in again.",
    })))
}

pub async fn me(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let permissions = rbac::user_permission_keys(&user).await?;

    Ok(Json(json!({
        "user": user_summary(&user, permissions),
    })))
}

pub async fn update_profile(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfileInput>,
) -> laravel::Result<Json<Value>> {
    let name = form.name.unwrap_or_else(|| user.name.clone());
    let locale = form.locale.unwrap_or_else(|| user.locale.clone());
    let theme = form.theme.unwrap_or_else(|| user.theme.clone());

    update!(user { name, locale, theme }).await?;

    let permissions = rbac::user_permission_keys(&user).await?;

    Ok(Json(json!({
        "user": user_summary(&user, permissions),
    })))
}

pub async fn update_password(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<UpdatePasswordInput>,
) -> laravel::Result<Json<Value>> {
    let (form, request) = input.into_parts();
    let current_bearer = request.bearer_token().map(str::to_owned);
    let ctx = RequestContext::from_request(&request);

    actions::update_password(
        user,
        &form.current_password,
        &form.password,
        current_bearer.as_deref(),
        ctx,
    )
    .await?;

    Ok(Json(json!({
        "message": "Password updated and other sessions revoked.",
    })))
}

pub async fn set_pin(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<SetPinInput>,
) -> laravel::Result<Json<Value>> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    actions::set_pin(user, &form.current_password, &form.pin, ctx).await?;

    Ok(Json(json!({
        "message": "Transaction PIN updated.",
    })))
}

pub async fn deactivate(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<DeactivateAccountInput>,
) -> laravel::Result<Json<Value>> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    actions::deactivate_account(user, &form.password, form.pin.as_deref(), ctx).await?;

    Ok(Json(json!({
        "message": "Account deactivated.",
    })))
}

pub fn user_summary(user: &User, permissions: Vec<String>) -> Value {
    json!({
        "id": user.id,
        "name": user.name,
        "username": user.username,
        "email": user.email,
        "mobile": user.mobile,
        "default_currency": user.default_currency,
        "email_verified": user.has_verified_email(),
        "email_verified_at": user.email_verified_at,
        "has_pin": user.has_pin(),
        "status": user.status,
        "frozen_reason": user.frozen_reason,
        "is_super_admin": user.is_super_admin,
        "locale": user.locale,
        "theme": user.theme,
        "permissions": permissions,
        "created_at": user.created_at,
    })
}
