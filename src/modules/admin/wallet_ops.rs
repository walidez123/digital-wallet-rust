use std::collections::BTreeMap;

use laravel::db::{self, FromRow};
use laravel::model::update;
use serde::Serialize;
use serde_json::json;

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::{User, UserStatus};
use crate::modules::ledger::models::AccountType;
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

#[derive(Clone, Debug, Default, Serialize)]
pub struct CurrencyTreasurySummary {
    pub currency: String,
    pub fee_revenue_minor: i64,
    pub interest_revenue_minor: i64,
    pub fx_spread_minor: i64,
    pub fx_clearing_minor: i64,
    pub deposit_clearing_minor: i64,
    pub withdrawal_clearing_minor: i64,
    pub interest_pool_minor: i64,
    pub user_main_liabilities_minor: i64,
    pub user_savings_liabilities_minor: i64,
    pub user_withdrawal_hold_liabilities_minor: i64,
}

#[derive(Debug, FromRow)]
struct AccountTypeSumRow {
    currency: String,
    account_type: AccountType,
    total_minor: i64,
}

pub async fn freeze_user(actor: &User, mut target: User, reason: String, ctx: RequestContext) -> laravel::Result<User> {
    if actor.id == target.id {
        return Err(DomainError::SelfActionForbidden.into());
    }
    if target.is_super_admin {
        return Err(DomainError::InvalidStateTransition {
            message: "Super Admin accounts cannot be frozen.".to_owned(),
        }
        .into());
    }
    if target.is_deactivated() {
        return Err(DomainError::AccountDeactivated.into());
    }

    let clean_reason = reason.trim().to_owned();
    if clean_reason.is_empty() {
        return Err(DomainError::InvalidStateTransition {
            message: "A freeze reason is required.".to_owned(),
        }
        .into());
    }

    let before_json = json!({
        "status": target.status,
        "frozen_reason": target.frozen_reason,
    });

    let now = laravel::now().timestamp();
    update!(target {
        status: UserStatus::Frozen,
        frozen_at: Some(now),
        frozen_reason: Some(clean_reason.clone()),
        frozen_by_user_id: Some(actor.id),
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.user.frozen".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(target.id.to_string()),
        before_json: Some(before_json),
        after_json: Some(json!({
            "status": "frozen",
            "frozen_reason": clean_reason,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    crate::modules::notifications::service::notify_best_effort(crate::modules::notifications::service::NotifyPayload {
        user_id: target.id,
        kind: "account_frozen",
        title: "Account Frozen".to_owned(),
        body: format!("Your wallet account has been frozen: {clean_reason}"),
        data: Some(json!({ "reason": clean_reason })),
        send_email: true,
    })
    .await;

    Ok(target)
}

pub async fn unfreeze_user(actor: &User, mut target: User, ctx: RequestContext) -> laravel::Result<User> {
    if target.status != UserStatus::Frozen {
        return Err(DomainError::InvalidStateTransition {
            message: "Only frozen accounts can be unfrozen.".to_owned(),
        }
        .into());
    }

    let before_json = json!({
        "status": "frozen",
        "frozen_reason": target.frozen_reason,
    });

    update!(target {
        status: UserStatus::Active,
        frozen_at: None::<laravel::time::Timestamp>,
        frozen_reason: None::<String>,
        frozen_by_user_id: None::<i64>,
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.user.unfrozen".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(target.id.to_string()),
        before_json: Some(before_json),
        after_json: Some(json!({ "status": "active" })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    crate::modules::notifications::service::notify_best_effort(crate::modules::notifications::service::NotifyPayload {
        user_id: target.id,
        kind: "account_unfrozen",
        title: "Account Unfrozen".to_owned(),
        body: "Your wallet account has been unfrozen and restored to active status.".to_owned(),
        data: None,
        send_email: true,
    })
    .await;

    Ok(target)
}

pub async fn update_user_limits(
    actor: &User,
    mut target: User,
    custom_daily_limit_minor: Option<i64>,
    custom_monthly_limit_minor: Option<i64>,
    ctx: RequestContext,
) -> laravel::Result<User> {
    if custom_daily_limit_minor.is_some_and(|v| v < 0) || custom_monthly_limit_minor.is_some_and(|v| v < 0) {
        return Err(DomainError::InvalidStateTransition {
            message: "Custom limits cannot be negative.".to_owned(),
        }
        .into());
    }

    if let (Some(daily), Some(monthly)) = (custom_daily_limit_minor, custom_monthly_limit_minor)
        && monthly < daily
    {
        return Err(DomainError::InvalidStateTransition {
            message: "custom_monthly_limit_minor must be >= custom_daily_limit_minor.".to_owned(),
        }
        .into());
    }

    let before_json = json!({
        "custom_daily_limit_minor": target.custom_daily_limit_minor,
        "custom_monthly_limit_minor": target.custom_monthly_limit_minor,
    });

    update!(target {
        custom_daily_limit_minor: custom_daily_limit_minor,
        custom_monthly_limit_minor: custom_monthly_limit_minor,
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.user.limits_updated".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(target.id.to_string()),
        before_json: Some(before_json),
        after_json: Some(json!({
            "custom_daily_limit_minor": target.custom_daily_limit_minor,
            "custom_monthly_limit_minor": target.custom_monthly_limit_minor,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(target)
}

pub async fn treasury_summary() -> laravel::Result<Vec<CurrencyTreasurySummary>> {
    let rows = db::query!(
        "SELECT
            currency,
            account_type,
            COALESCE(SUM(balance_minor), 0)::BIGINT AS total_minor
         FROM ledger_accounts
         GROUP BY currency, account_type
         ORDER BY currency ASC"
    )
    .select_as::<AccountTypeSumRow>()
    .await?;

    let mut grouped: BTreeMap<String, CurrencyTreasurySummary> = BTreeMap::new();

    for row in rows {
        let entry = grouped
            .entry(row.currency.clone())
            .or_insert_with(|| CurrencyTreasurySummary {
                currency: row.currency.clone(),
                ..Default::default()
            });

        match row.account_type {
            AccountType::SystemFeeRevenue => entry.fee_revenue_minor = row.total_minor,
            AccountType::SystemInterestRevenue => entry.interest_revenue_minor = row.total_minor,
            AccountType::SystemFxSpread => entry.fx_spread_minor = row.total_minor,
            AccountType::SystemFxClearing => entry.fx_clearing_minor = row.total_minor,
            AccountType::SystemDepositClearing => entry.deposit_clearing_minor = row.total_minor,
            AccountType::SystemWithdrawalClearing => entry.withdrawal_clearing_minor = row.total_minor,
            AccountType::SystemInterestPool => entry.interest_pool_minor = row.total_minor,
            AccountType::UserMain => entry.user_main_liabilities_minor = row.total_minor,
            AccountType::UserSavings => entry.user_savings_liabilities_minor = row.total_minor,
            AccountType::UserWithdrawalHold => entry.user_withdrawal_hold_liabilities_minor = row.total_minor,
        }
    }

    Ok(grouped.into_values().collect())
}
