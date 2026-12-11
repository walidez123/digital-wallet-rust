use laravel::db;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::modules::admin::settings::WalletSettingsSnapshot;
use crate::modules::identity::models::User;
use crate::modules::wallet::models::{BankDeposit, DepositStatus, WithdrawalRequest, WithdrawalStatus};
use crate::shared::DomainError;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitSnapshot {
    pub daily_limit_usd_minor: i64,
    pub monthly_limit_usd_minor: i64,
    pub daily_used_usd_minor: i64,
    pub monthly_used_usd_minor: i64,
    pub daily_remaining_usd_minor: i64,
    pub monthly_remaining_usd_minor: i64,
}

pub fn effective_limits_usd(user: &User, settings: &WalletSettingsSnapshot) -> (i64, i64) {
    let daily = user
        .custom_daily_limit_minor
        .unwrap_or(settings.daily_limit_usd_minor)
        .max(0);
    let monthly = user
        .custom_monthly_limit_minor
        .unwrap_or(settings.monthly_limit_usd_minor)
        .max(daily);

    (daily, monthly)
}

async fn sum_outgoing_since(user_id: i64, since: Timestamp) -> laravel::Result<i64> {
    let transfers_sum: i64 = db::query!(
        "SELECT COALESCE(SUM(base_amount_usd_minor), 0)::BIGINT
         FROM transfers
         WHERE sender_user_id = {user_id}
           AND status = 'completed'
           AND created_at >= {since}"
    )
    .select_as::<i64>()
    .await?
    .into_iter()
    .next()
    .unwrap_or(0);

    let withdrawals_sum: i64 = db::query!(
        "SELECT COALESCE(SUM(base_amount_usd_minor), 0)::BIGINT
         FROM withdrawal_requests
         WHERE user_id = {user_id}
           AND status IN ('pending', 'completed')
           AND created_at >= {since}"
    )
    .select_as::<i64>()
    .await?
    .into_iter()
    .next()
    .unwrap_or(0);

    transfers_sum
        .checked_add(withdrawals_sum)
        .ok_or_else(|| DomainError::ArithmeticOverflow.into())
}

pub async fn outgoing_usage_usd(user_id: i64) -> laravel::Result<(i64, i64)> {
    let now = laravel::now();
    let day_start = now.start_of_day()?.timestamp();
    let month_start = now.first_of_month()?.start_of_day()?.timestamp();

    let daily_used = sum_outgoing_since(user_id, day_start).await?;
    let monthly_used = sum_outgoing_since(user_id, month_start).await?;

    Ok((daily_used, monthly_used))
}

pub async fn snapshot_for_user(user: &User, settings: &WalletSettingsSnapshot) -> laravel::Result<LimitSnapshot> {
    let (daily_limit, monthly_limit) = effective_limits_usd(user, settings);
    let (daily_used, monthly_used) = outgoing_usage_usd(user.id).await?;

    Ok(LimitSnapshot {
        daily_limit_usd_minor: daily_limit,
        monthly_limit_usd_minor: monthly_limit,
        daily_used_usd_minor: daily_used,
        monthly_used_usd_minor: monthly_used,
        daily_remaining_usd_minor: (daily_limit - daily_used).max(0),
        monthly_remaining_usd_minor: (monthly_limit - monthly_used).max(0),
    })
}

pub async fn check_outgoing_limit(
    user: &User,
    additional_usd_minor: i64,
    settings: &WalletSettingsSnapshot,
) -> laravel::Result<LimitSnapshot> {
    if additional_usd_minor < 0 {
        return Err(DomainError::ArithmeticOverflow.into());
    }

    let snapshot = snapshot_for_user(user, settings).await?;

    let projected_daily = snapshot
        .daily_used_usd_minor
        .checked_add(additional_usd_minor)
        .ok_or(DomainError::ArithmeticOverflow)?;
    if projected_daily > snapshot.daily_limit_usd_minor {
        return Err(DomainError::LimitExceeded {
            scope: "daily".to_owned(),
        }
        .into());
    }

    let projected_monthly = snapshot
        .monthly_used_usd_minor
        .checked_add(additional_usd_minor)
        .ok_or(DomainError::ArithmeticOverflow)?;
    if projected_monthly > snapshot.monthly_limit_usd_minor {
        return Err(DomainError::LimitExceeded {
            scope: "monthly".to_owned(),
        }
        .into());
    }

    Ok(snapshot)
}

pub async fn has_pending_obligations(user_id: i64) -> laravel::Result<Option<String>> {
    let pending_deposit = BankDeposit::query()
        .filter(BankDeposit::user_id.eq(user_id) & BankDeposit::status.eq(DepositStatus::Pending))
        .exists()
        .await?;

    if pending_deposit {
        return Ok(Some(
            "Resolve or await review of your pending bank deposit requests before deactivating.".to_owned(),
        ));
    }

    let pending_withdrawal = WithdrawalRequest::query()
        .filter(WithdrawalRequest::user_id.eq(user_id) & WithdrawalRequest::status.eq(WithdrawalStatus::Pending))
        .exists()
        .await?;

    if pending_withdrawal {
        return Ok(Some(
            "Cancel or await completion of your pending withdrawal requests before deactivating.".to_owned(),
        ));
    }

    Ok(None)
}
