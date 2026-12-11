use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::modules::identity::models::User;
use crate::shared::DomainError;

#[middleware]
pub async fn ensure_active_user(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if user.is_deactivated() {
        return Err(DomainError::AccountDeactivated.into());
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn ensure_verified_email(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !user.has_verified_email() {
        return Err(DomainError::EmailNotVerified.into());
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn ensure_not_frozen(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if user.is_frozen() {
        return Err(DomainError::AccountFrozen {
            reason: user
                .frozen_reason
                .clone()
                .unwrap_or_else(|| "Account frozen by administration.".to_owned()),
        }
        .into());
    }

    Ok(next.run(request).await)
}
