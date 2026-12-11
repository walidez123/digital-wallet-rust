use laravel::hash::Password;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::modules::admin::actions;
use crate::modules::admin::models::{AuditLog, Permission, Role};
use crate::modules::admin::permissions::seed_permissions_and_default_roles;
use crate::modules::admin::rbac::AdminPolicy;
use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::handlers::user_summary;
use crate::modules::identity::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct CreateRoleInput {
    #[transform(lowercase)]
    #[validate(required, min_length(2), max_length(64), alpha_dash, unique(Role::slug))]
    pub slug: String,
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(500))]
    pub description: Option<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateRoleInput {
    #[validate(max_length(100))]
    pub name: Option<String>,
    #[validate(max_length(500))]
    pub description: Option<String>,
    pub permissions: Option<Vec<String>>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateStaffInput {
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
    #[validate(required, password)]
    pub password: Password,
    #[serde(default)]
    pub role_ids: Vec<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct AssignUserRolesInput {
    pub role_ids: Vec<i64>,
}

pub async fn list_permissions(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_roles, ()).await?;
    seed_permissions_and_default_roles().await?;

    let permissions = Permission::query()
        .order_by(Permission::group_name.asc())
        .order_by(Permission::key.asc())
        .get()
        .await?;

    Ok(Json(json!({ "permissions": permissions })))
}

pub async fn list_roles(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_roles, ()).await?;
    seed_permissions_and_default_roles().await?;

    let roles = Role::query()
        .with(Role::permissions)
        .order_by(Role::id.asc())
        .get()
        .await?;

    Ok(Json(json!({ "roles": roles })))
}

pub async fn store_role(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<CreateRoleInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    user.authorize(AdminPolicy::manage_roles, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let role = actions::create_role(&user, form.slug, form.name, form.description, form.permissions, ctx).await?;

    let hydrated = Role::query().with(Role::permissions).find_or_fail(role.id).await?;

    Ok((StatusCode::CREATED, Json(json!({ "role": hydrated }))))
}

pub async fn update_role(
    Authenticated(user): Authenticated<User>,
    role: Role,
    input: ValidRequest<UpdateRoleInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_roles, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let role = actions::update_role(&user, role, form.name, form.description, form.permissions, ctx).await?;

    let hydrated = Role::query().with(Role::permissions).find_or_fail(role.id).await?;

    Ok(Json(json!({ "role": hydrated })))
}

pub async fn destroy_role(
    Authenticated(user): Authenticated<User>,
    role: Role,
    request: Request,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_roles, ()).await?;
    let ctx = RequestContext::from_request(&request);

    actions::delete_role(&user, role, ctx).await?;

    Ok(Json(json!({ "message": "Role deleted." })))
}

pub async fn list_staff(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_staff, ()).await?;

    let staff: Vec<User> = laravel::db::query!(
        "SELECT DISTINCT u.*
         FROM users u
         LEFT JOIN user_roles ur ON ur.user_id = u.id
         WHERE u.is_super_admin = true OR ur.role_id IS NOT NULL
         ORDER BY u.id ASC"
    )
    .select_as()
    .await?;

    let items: Vec<Value> = staff.iter().map(|u| user_summary(u, Vec::new())).collect();

    Ok(Json(json!({ "staff": items })))
}

pub async fn store_staff(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<CreateStaffInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    user.authorize(AdminPolicy::manage_staff, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let staff = actions::create_staff_user(
        &user,
        form.name,
        form.username,
        form.email,
        form.mobile,
        form.password,
        form.role_ids,
        ctx,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({ "staff": user_summary(&staff, Vec::new()) })),
    ))
}

pub async fn assign_staff_roles(
    Authenticated(user): Authenticated<User>,
    target: User,
    input: ValidRequest<AssignUserRolesInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_staff, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    actions::assign_user_roles(&user, &target, form.role_ids, ctx).await?;
    let perms = crate::modules::admin::rbac::user_permission_keys(&target).await?;

    Ok(Json(json!({
        "staff": user_summary(&target, perms),
    })))
}

pub async fn list_audit_logs(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Paginator<AuditLog>>> {
    user.authorize(AdminPolicy::view_audit_logs, ()).await?;

    let logs = AuditLog::query().order_by(AuditLog::id.desc()).paginate(25).await?;

    Ok(Json(logs))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateCurrencyInput {
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub code: String,
    #[validate(required, max_length(64))]
    pub name: String,
    #[validate(required, max_length(8))]
    pub symbol: String,
    pub minor_unit_digits: Option<i16>,
    pub is_active: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateCurrencyInput {
    #[validate(max_length(64))]
    pub name: Option<String>,
    #[validate(max_length(8))]
    pub symbol: Option<String>,
    pub is_active: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpsertExchangeRateInput {
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub base_currency: String,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub quote_currency: String,
    #[validate(required)]
    pub rate: laravel::numeric::Decimal,
    pub spread_bps: Option<i32>,
    pub is_active: Option<bool>,
    #[validate(max_length(500))]
    pub reason: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSettingsInput {
    pub p2p_fee_bps: Option<i32>,
    pub withdrawal_fee_bps: Option<i32>,
    pub withdrawal_fixed_fee_minor: Option<i64>,
    pub daily_limit_usd_minor: Option<i64>,
    pub monthly_limit_usd_minor: Option<i64>,
    pub savings_default_apy_bps: Option<i32>,
    pub admin_interest_share_bps: Option<i32>,
    pub savings_min_balance_usd_minor: Option<i64>,
    pub deposit_bank_accounts: Option<Vec<crate::modules::admin::settings::DepositBankAccount>>,
    #[validate(max_length(500))]
    pub reason: Option<String>,
}

pub async fn list_currencies(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_fx, ()).await?;

    let currencies = crate::modules::ledger::models::Currency::query()
        .order_by(crate::modules::ledger::models::Currency::code)
        .get()
        .await?;

    Ok(Json(json!({ "currencies": currencies })))
}

pub async fn store_currency(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<CreateCurrencyInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    user.authorize(AdminPolicy::manage_fx, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let currency = crate::modules::admin::fx_actions::create_currency(
        &user,
        form.code,
        form.name,
        form.symbol,
        form.minor_unit_digits.unwrap_or(2),
        form.is_active.unwrap_or(true),
        ctx,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "currency": currency }))))
}

pub async fn update_currency(
    Authenticated(user): Authenticated<User>,
    Params(code): Params<String>,
    input: ValidRequest<UpdateCurrencyInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_fx, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let currency =
        crate::modules::admin::fx_actions::update_currency(&user, code, form.name, form.symbol, form.is_active, ctx)
            .await?;

    Ok(Json(json!({ "currency": currency })))
}

pub async fn list_exchange_rates(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_fx, ()).await?;

    let rates = crate::modules::ledger::models::ExchangeRate::query()
        .order_by(crate::modules::ledger::models::ExchangeRate::base_currency)
        .get()
        .await?;

    Ok(Json(json!({ "exchange_rates": rates })))
}

pub async fn upsert_exchange_rate(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<UpsertExchangeRateInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_fx, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let rate = crate::modules::admin::fx_actions::upsert_exchange_rate(
        &user,
        form.base_currency,
        form.quote_currency,
        form.rate,
        form.spread_bps.unwrap_or(0),
        form.is_active.unwrap_or(true),
        form.reason,
        ctx,
    )
    .await?;

    Ok(Json(json!({ "exchange_rate": rate })))
}

pub async fn list_exchange_rate_revisions(
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<Json<Paginator<crate::modules::ledger::models::ExchangeRateRevision>>> {
    user.authorize(AdminPolicy::manage_fx, ()).await?;

    let revisions = crate::modules::ledger::models::ExchangeRateRevision::query()
        .order_by(crate::modules::ledger::models::ExchangeRateRevision::id.desc())
        .paginate(25)
        .await?;

    Ok(Json(revisions))
}

pub async fn show_settings(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_settings, ()).await?;

    let settings = crate::modules::admin::settings::get_settings().await?;
    Ok(Json(json!({ "settings": settings })))
}

pub async fn update_settings(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<UpdateSettingsInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_settings, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let updated = crate::modules::admin::settings::update_settings(
        &user,
        crate::modules::admin::settings::UpdateSettingsPatch {
            p2p_fee_bps: form.p2p_fee_bps,
            withdrawal_fee_bps: form.withdrawal_fee_bps,
            withdrawal_fixed_fee_minor: form.withdrawal_fixed_fee_minor,
            daily_limit_usd_minor: form.daily_limit_usd_minor,
            monthly_limit_usd_minor: form.monthly_limit_usd_minor,
            savings_default_apy_bps: form.savings_default_apy_bps,
            admin_interest_share_bps: form.admin_interest_share_bps,
            savings_min_balance_usd_minor: form.savings_min_balance_usd_minor,
            deposit_bank_accounts: form.deposit_bank_accounts,
            reason: form.reason,
        },
        ctx,
    )
    .await?;

    Ok(Json(json!({ "settings": updated })))
}

pub async fn list_setting_revisions(
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<Json<Paginator<crate::modules::admin::settings::WalletSettingRevision>>> {
    user.authorize(AdminPolicy::manage_settings, ()).await?;

    let revisions = crate::modules::admin::settings::WalletSettingRevision::query()
        .order_by(crate::modules::admin::settings::WalletSettingRevision::id.desc())
        .paginate(25)
        .await?;

    Ok(Json(revisions))
}

pub async fn reconcile_ledger(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::view_treasury, ()).await?;

    let report = crate::modules::ledger::reconciliation::reconcile_all().await?;
    Ok(Json(json!({ "reconciliation": report })))
}

#[laravel::query]
pub struct StatusFilterQuery {
    pub status: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RejectReasonInput {
    #[validate(required, max_length(500))]
    pub reason: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CompleteWithdrawalInput {
    #[validate(required, max_length(120))]
    pub bank_reference: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct FreezeUserInput {
    #[validate(required, max_length(500))]
    pub reason: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateUserLimitsInput {
    pub custom_daily_limit_minor: Option<i64>,
    pub custom_monthly_limit_minor: Option<i64>,
}

pub async fn list_deposits(
    Authenticated(user): Authenticated<User>,
    Query(filter): Query<StatusFilterQuery>,
) -> laravel::Result<Json<Paginator<crate::modules::wallet::models::BankDeposit>>> {
    user.authorize(AdminPolicy::review_deposits, ()).await?;

    use crate::modules::wallet::models::{BankDeposit, DepositStatus};

    let page = match filter.status.as_deref() {
        Some("pending") => {
            BankDeposit::query()
                .filter(BankDeposit::status.eq(DepositStatus::Pending))
                .order_by(BankDeposit::id.desc())
                .paginate(25)
                .await?
        }
        Some("approved") => {
            BankDeposit::query()
                .filter(BankDeposit::status.eq(DepositStatus::Approved))
                .order_by(BankDeposit::id.desc())
                .paginate(25)
                .await?
        }
        Some("rejected") => {
            BankDeposit::query()
                .filter(BankDeposit::status.eq(DepositStatus::Rejected))
                .order_by(BankDeposit::id.desc())
                .paginate(25)
                .await?
        }
        _ => {
            BankDeposit::query()
                .order_by(BankDeposit::id.desc())
                .paginate(25)
                .await?
        }
    };

    Ok(Json(page))
}

pub async fn download_deposit_receipt(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<laravel::storage::FileResponse> {
    user.authorize(AdminPolicy::review_deposits, ()).await?;

    let deposit = crate::modules::wallet::models::BankDeposit::find_or_fail(id).await?;
    laravel::storage::disk(&deposit.receipt_disk)?.download(&deposit.receipt_path)
}

pub async fn approve_deposit(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::review_deposits, ()).await?;
    let ctx = RequestContext::from_request(&request);

    let deposit = crate::modules::wallet::deposits::approve_deposit(&user, id, ctx).await?;
    Ok(Json(json!({ "deposit": deposit })))
}

pub async fn reject_deposit(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<RejectReasonInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::review_deposits, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let deposit = crate::modules::wallet::deposits::reject_deposit(&user, id, form.reason, ctx).await?;
    Ok(Json(json!({ "deposit": deposit })))
}

pub async fn list_withdrawals(
    Authenticated(user): Authenticated<User>,
    Query(filter): Query<StatusFilterQuery>,
) -> laravel::Result<Json<Paginator<crate::modules::wallet::models::WithdrawalRequest>>> {
    user.authorize(AdminPolicy::review_withdrawals, ()).await?;

    use crate::modules::wallet::models::{WithdrawalRequest, WithdrawalStatus};

    let page = match filter.status.as_deref() {
        Some("pending") => {
            WithdrawalRequest::query()
                .filter(WithdrawalRequest::status.eq(WithdrawalStatus::Pending))
                .order_by(WithdrawalRequest::id.desc())
                .paginate(25)
                .await?
        }
        Some("completed") => {
            WithdrawalRequest::query()
                .filter(WithdrawalRequest::status.eq(WithdrawalStatus::Completed))
                .order_by(WithdrawalRequest::id.desc())
                .paginate(25)
                .await?
        }
        Some("rejected") => {
            WithdrawalRequest::query()
                .filter(WithdrawalRequest::status.eq(WithdrawalStatus::Rejected))
                .order_by(WithdrawalRequest::id.desc())
                .paginate(25)
                .await?
        }
        Some("cancelled") => {
            WithdrawalRequest::query()
                .filter(WithdrawalRequest::status.eq(WithdrawalStatus::Cancelled))
                .order_by(WithdrawalRequest::id.desc())
                .paginate(25)
                .await?
        }
        _ => {
            WithdrawalRequest::query()
                .order_by(WithdrawalRequest::id.desc())
                .paginate(25)
                .await?
        }
    };

    Ok(Json(page))
}

pub async fn complete_withdrawal(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<CompleteWithdrawalInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::review_withdrawals, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let withdrawal =
        crate::modules::wallet::withdrawals::complete_withdrawal(&user, id, form.bank_reference, ctx).await?;

    Ok(Json(json!({ "withdrawal": withdrawal })))
}

pub async fn reject_withdrawal(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<RejectReasonInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::review_withdrawals, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let withdrawal = crate::modules::wallet::withdrawals::reject_withdrawal(&user, id, form.reason, ctx).await?;

    Ok(Json(json!({ "withdrawal": withdrawal })))
}

pub async fn list_users(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Paginator<User>>> {
    user.authorize(AdminPolicy::view_users, ()).await?;

    let page = User::query().order_by(User::id.desc()).paginate(25).await?;
    Ok(Json(page))
}

pub async fn freeze_user(
    Authenticated(user): Authenticated<User>,
    target: User,
    input: ValidRequest<FreezeUserInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::freeze_users, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let updated = crate::modules::admin::wallet_ops::freeze_user(&user, target, form.reason, ctx).await?;
    Ok(Json(json!({ "user": user_summary(&updated, Vec::new()) })))
}

pub async fn unfreeze_user(
    Authenticated(user): Authenticated<User>,
    target: User,
    request: Request,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::freeze_users, ()).await?;
    let ctx = RequestContext::from_request(&request);

    let updated = crate::modules::admin::wallet_ops::unfreeze_user(&user, target, ctx).await?;
    Ok(Json(json!({ "user": user_summary(&updated, Vec::new()) })))
}

pub async fn update_user_limits(
    Authenticated(user): Authenticated<User>,
    target: User,
    input: ValidRequest<UpdateUserLimitsInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_settings, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let updated = crate::modules::admin::wallet_ops::update_user_limits(
        &user,
        target,
        form.custom_daily_limit_minor,
        form.custom_monthly_limit_minor,
        ctx,
    )
    .await?;

    Ok(Json(json!({ "user": user_summary(&updated, Vec::new()) })))
}

pub async fn treasury_summary(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::view_treasury, ()).await?;

    let summary = crate::modules::admin::wallet_ops::treasury_summary().await?;
    Ok(Json(json!({ "treasury": summary })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateSavingsPlanInput {
    #[transform(lowercase)]
    #[validate(
        required,
        min_length(2),
        max_length(64),
        alpha_dash,
        unique(crate::modules::savings::models::SavingsPlan::slug)
    )]
    pub slug: String,
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(500))]
    pub description: Option<String>,
    #[validate(required)]
    pub payout_frequency: crate::modules::savings::models::PayoutFrequency,
    #[validate(required, min_value(0), max_value(10000))]
    pub annual_interest_rate_bps: i32,
    #[validate(required, min_value(0), max_value(10000))]
    pub admin_share_bps: i32,
    #[validate(required, min_value(0))]
    pub min_balance_usd_minor: i64,
    pub is_active: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSavingsPlanInput {
    #[validate(max_length(100))]
    pub name: Option<String>,
    #[validate(max_length(500))]
    pub description: Option<String>,
    pub annual_interest_rate_bps: Option<i32>,
    pub admin_share_bps: Option<i32>,
    pub min_balance_usd_minor: Option<i64>,
    pub is_active: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpsertSavingsMinimumInput {
    #[validate(required, min_value(0))]
    pub min_balance_minor: i64,
}

pub async fn list_savings_plans(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_savings, ()).await?;

    let plans = crate::modules::savings::plans::list_all_plans().await?;
    Ok(Json(json!({ "plans": plans })))
}

pub async fn store_savings_plan(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<CreateSavingsPlanInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    user.authorize(AdminPolicy::manage_savings, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let plan = crate::modules::savings::plans::create_plan(
        &user,
        form.slug,
        form.name,
        form.description,
        form.payout_frequency,
        form.annual_interest_rate_bps,
        form.admin_share_bps,
        form.min_balance_usd_minor,
        form.is_active.unwrap_or(true),
        ctx,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "plan": plan }))))
}

pub async fn update_savings_plan(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<UpdateSavingsPlanInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_savings, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let plan = crate::modules::savings::plans::update_plan(
        &user,
        id,
        crate::modules::savings::plans::UpdatePlanPatch {
            name: form.name,
            description: form.description,
            annual_interest_rate_bps: form.annual_interest_rate_bps,
            admin_share_bps: form.admin_share_bps,
            min_balance_usd_minor: form.min_balance_usd_minor,
            is_active: form.is_active,
        },
        ctx,
    )
    .await?;

    Ok(Json(json!({ "plan": plan })))
}

pub async fn upsert_savings_minimum(
    Authenticated(user): Authenticated<User>,
    Params((id, currency)): Params<(i64, String)>,
    input: ValidRequest<UpsertSavingsMinimumInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_savings, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let minimum =
        crate::modules::savings::plans::upsert_plan_currency_minimum(&user, id, currency, form.min_balance_minor, ctx)
            .await?;

    Ok(Json(json!({ "minimum": minimum })))
}

pub async fn trigger_savings_accrual(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_savings, ()).await?;

    let summary = crate::modules::savings::interest::process_due_accruals().await?;
    Ok(Json(json!({ "accrual": summary })))
}

#[laravel::query]
pub struct AdminSupportQuery {
    pub status: Option<crate::modules::support::models::TicketStatus>,
    pub priority: Option<crate::modules::support::models::TicketPriority>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct AdminSupportReplyInput {
    #[validate(required, max_length(5000))]
    pub body: String,
    pub is_internal_note: Option<bool>,
    #[validate(mimes("png", "jpg", "jpeg", "webp", "pdf"), max_kilobytes(5120))]
    pub attachment: Option<laravel::http::UploadedFile>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct AdminUpdateTicketInput {
    pub status: Option<crate::modules::support::models::TicketStatus>,
    pub priority: Option<crate::modules::support::models::TicketPriority>,
    pub assigned_to_user_id: Option<i64>,
}

pub async fn list_support_tickets(
    Authenticated(user): Authenticated<User>,
    Query(filter): Query<AdminSupportQuery>,
) -> laravel::Result<Json<Paginator<crate::modules::support::models::SupportTicket>>> {
    user.authorize(AdminPolicy::manage_support, ()).await?;

    let page = crate::modules::support::actions::list_admin_tickets(filter.status, filter.priority).await?;
    Ok(Json(page))
}

pub async fn show_support_ticket(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_support, ()).await?;

    let detail = crate::modules::support::actions::show_admin_ticket(id).await?;
    Ok(Json(json!({ "ticket": detail })))
}

pub async fn reply_support_ticket(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<AdminSupportReplyInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    user.authorize(AdminPolicy::manage_support, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let (ticket, message) = crate::modules::support::actions::reply_admin_ticket(
        &user,
        id,
        form.body,
        form.is_internal_note.unwrap_or(false),
        form.attachment,
        ctx,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "ticket": ticket,
            "message": message,
        })),
    ))
}

pub async fn update_support_ticket(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<AdminUpdateTicketInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(AdminPolicy::manage_support, ()).await?;
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let ticket = crate::modules::support::actions::update_admin_ticket(
        &user,
        id,
        form.status,
        form.priority,
        form.assigned_to_user_id,
        ctx,
    )
    .await?;

    Ok(Json(json!({ "ticket": ticket })))
}

pub async fn download_support_attachment(
    Authenticated(user): Authenticated<User>,
    Params(message_id): Params<i64>,
) -> laravel::Result<laravel::storage::FileResponse> {
    user.authorize(AdminPolicy::manage_support, ()).await?;

    let msg = crate::modules::support::models::SupportTicketMessage::find_or_fail(message_id).await?;
    let (Some(disk), Some(path)) = (msg.attachment_disk, msg.attachment_path) else {
        return Err(laravel::abort(404));
    };

    laravel::storage::disk(&disk)?.download(&path)
}
