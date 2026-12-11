use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::savings::accounts;
use crate::modules::savings::models::{SavingsAccount, SavingsInterestPayout};
use crate::modules::savings::plans;
use crate::shared::DomainError;

#[laravel::input]
#[validate(authenticated)]
pub struct OpenSavingsAccountInput {
    #[validate(required, min_value(1))]
    pub savings_plan_id: i64,
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(min_value(1))]
    pub initial_deposit_minor: Option<i64>,
    #[validate(max_length(128))]
    pub idempotency_key: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SavingsTransferInput {
    #[validate(required, min_value(1))]
    pub amount_minor: i64,
    #[validate(max_length(128))]
    pub idempotency_key: Option<String>,
}

fn extract_idempotency_key(request: &Request, body_key: Option<String>) -> Result<String, DomainError> {
    let from_header = request
        .header("idempotency-key")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let from_body = body_key.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());

    from_header.or(from_body).ok_or(DomainError::DuplicateRequest)
}

pub async fn list_plans(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let plans = plans::list_active_plans_for_currency(&user.default_currency).await?;
    Ok(Json(json!({ "plans": plans })))
}

pub async fn list_accounts(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let items = accounts::list_user_accounts(&user).await?;
    Ok(Json(json!({ "accounts": items })))
}

pub async fn show_account(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let view = accounts::show_user_account(&user, id).await?;
    Ok(Json(json!({ "account": view })))
}

pub async fn list_account_payouts(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Paginator<SavingsInterestPayout>>> {
    let account = SavingsAccount::find_or_fail(id).await?;
    if account.user_id != user.id {
        return Err(laravel::abort(403));
    }

    let payouts = SavingsInterestPayout::query()
        .filter(SavingsInterestPayout::savings_account_id.eq(account.id))
        .order_by(SavingsInterestPayout::id.desc())
        .paginate(25)
        .await?;

    Ok(Json(payouts))
}

pub async fn open_account(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<OpenSavingsAccountInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);
    let header_key = request
        .header("idempotency-key")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let idem_key = header_key.or(form.idempotency_key);

    let view = accounts::open_savings_account(
        &user,
        form.savings_plan_id,
        form.name,
        form.initial_deposit_minor,
        idem_key,
        ctx,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "account": view }))))
}

pub async fn fund_account(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<SavingsTransferInput>,
) -> laravel::Result<Json<Value>> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);
    let idem_key = extract_idempotency_key(&request, form.idempotency_key)?;

    let view = accounts::fund_savings_account(&user, id, form.amount_minor, idem_key, ctx).await?;
    Ok(Json(json!({ "account": view })))
}

pub async fn withdraw_account(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<SavingsTransferInput>,
) -> laravel::Result<Json<Value>> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);
    let idem_key = extract_idempotency_key(&request, form.idempotency_key)?;

    let view = accounts::withdraw_from_savings_account(&user, id, form.amount_minor, idem_key, ctx).await?;
    Ok(Json(json!({ "account": view })))
}

pub async fn close_account(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let ctx = RequestContext::from_request(&request);
    let view = accounts::close_savings_account(&user, id, ctx).await?;
    Ok(Json(json!({ "account": view })))
}
