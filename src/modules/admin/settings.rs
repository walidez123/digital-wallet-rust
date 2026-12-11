use laravel::cache;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::ledger::fx;
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

const SETTINGS_CACHE_KEY: &str = "wallet:settings:default";

#[laravel::input]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DepositBankAccount {
    #[validate(required, max_length(120))]
    pub bank_name: String,
    #[validate(required, max_length(120))]
    pub account_name: String,
    #[validate(required, max_length(64))]
    pub account_number: String,
    #[validate(required, max_length(64))]
    pub iban: String,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub currency: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WalletSettingsSnapshot {
    pub id: i64,
    pub slug: String,
    pub p2p_fee_bps: i32,
    pub withdrawal_fee_bps: i32,
    pub withdrawal_fixed_fee_minor: i64,
    pub daily_limit_usd_minor: i64,
    pub monthly_limit_usd_minor: i64,
    pub savings_default_apy_bps: i32,
    pub admin_interest_share_bps: i32,
    pub savings_min_balance_usd_minor: i64,
    pub deposit_bank_accounts_json: Value,
    pub updated_by_user_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl From<WalletSetting> for WalletSettingsSnapshot {
    fn from(s: WalletSetting) -> Self {
        Self {
            id: s.id,
            slug: s.slug,
            p2p_fee_bps: s.p2p_fee_bps,
            withdrawal_fee_bps: s.withdrawal_fee_bps,
            withdrawal_fixed_fee_minor: s.withdrawal_fixed_fee_minor,
            daily_limit_usd_minor: s.daily_limit_usd_minor,
            monthly_limit_usd_minor: s.monthly_limit_usd_minor,
            savings_default_apy_bps: s.savings_default_apy_bps,
            admin_interest_share_bps: s.admin_interest_share_bps,
            savings_min_balance_usd_minor: s.savings_min_balance_usd_minor,
            deposit_bank_accounts_json: s.deposit_bank_accounts_json,
            updated_by_user_id: s.updated_by_user_id,
            created_at: s.created_at,
            updated_at: s.updated_at,
        }
    }
}

#[model]
pub struct WalletSetting {
    pub id: i64,
    pub slug: String,
    pub p2p_fee_bps: i32,
    pub withdrawal_fee_bps: i32,
    pub withdrawal_fixed_fee_minor: i64,
    pub daily_limit_usd_minor: i64,
    pub monthly_limit_usd_minor: i64,
    pub savings_default_apy_bps: i32,
    pub admin_interest_share_bps: i32,
    pub savings_min_balance_usd_minor: i64,
    pub deposit_bank_accounts_json: Value,
    pub updated_by_user_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct WalletSettingRevision {
    pub id: i64,
    pub wallet_setting_id: i64,
    pub snapshot_json: Value,
    pub changed_by_user_id: Option<i64>,
    pub reason: Option<String>,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, Default)]
pub struct UpdateSettingsPatch {
    pub p2p_fee_bps: Option<i32>,
    pub withdrawal_fee_bps: Option<i32>,
    pub withdrawal_fixed_fee_minor: Option<i64>,
    pub daily_limit_usd_minor: Option<i64>,
    pub monthly_limit_usd_minor: Option<i64>,
    pub savings_default_apy_bps: Option<i32>,
    pub admin_interest_share_bps: Option<i32>,
    pub savings_min_balance_usd_minor: Option<i64>,
    pub deposit_bank_accounts: Option<Vec<DepositBankAccount>>,
    pub reason: Option<String>,
}

pub async fn get_settings() -> laravel::Result<WalletSettingsSnapshot> {
    cache::remember(SETTINGS_CACHE_KEY, 60.seconds(), async move || {
        let row = WalletSetting::query()
            .filter(WalletSetting::slug.eq("default"))
            .first()
            .await?
            .ok_or_else(|| DomainError::InvalidStateTransition {
                message: "Default wallet settings row is missing.".to_owned(),
            })?;

        Ok(WalletSettingsSnapshot::from(row))
    })
    .await
}

pub async fn update_settings(
    actor: &User,
    patch: UpdateSettingsPatch,
    ctx: RequestContext,
) -> laravel::Result<WalletSetting> {
    let mut current = WalletSetting::query()
        .filter(WalletSetting::slug.eq("default"))
        .first()
        .await?
        .ok_or_else(|| DomainError::InvalidStateTransition {
            message: "Default wallet settings row is missing.".to_owned(),
        })?;

    let before_json = serde_json::to_value(&current)?;

    let next_p2p_fee = patch.p2p_fee_bps.unwrap_or(current.p2p_fee_bps);
    let next_withdrawal_fee = patch.withdrawal_fee_bps.unwrap_or(current.withdrawal_fee_bps);
    let next_withdrawal_fixed = patch
        .withdrawal_fixed_fee_minor
        .unwrap_or(current.withdrawal_fixed_fee_minor);
    let next_daily_limit = patch.daily_limit_usd_minor.unwrap_or(current.daily_limit_usd_minor);
    let next_monthly_limit = patch.monthly_limit_usd_minor.unwrap_or(current.monthly_limit_usd_minor);
    let next_apy = patch.savings_default_apy_bps.unwrap_or(current.savings_default_apy_bps);
    let next_admin_share = patch
        .admin_interest_share_bps
        .unwrap_or(current.admin_interest_share_bps);
    let next_savings_min = patch
        .savings_min_balance_usd_minor
        .unwrap_or(current.savings_min_balance_usd_minor);

    if !(0..=5000).contains(&next_p2p_fee) || !(0..=5000).contains(&next_withdrawal_fee) {
        return Err(DomainError::InvalidStateTransition {
            message: "Fee basis points must be between 0 and 5000.".to_owned(),
        }
        .into());
    }
    if next_withdrawal_fixed < 0
        || next_daily_limit < 0
        || next_monthly_limit < next_daily_limit
        || next_savings_min < 0
    {
        return Err(DomainError::InvalidStateTransition {
            message: "Limits and minimums must be non-negative with monthly >= daily.".to_owned(),
        }
        .into());
    }
    if !(0..=10000).contains(&next_apy) || !(0..=10000).contains(&next_admin_share) {
        return Err(DomainError::InvalidStateTransition {
            message: "Interest rates and shares must be between 0 and 10000 bps.".to_owned(),
        }
        .into());
    }

    let next_banks_json = if let Some(mut banks) = patch.deposit_bank_accounts {
        for bank in &mut banks {
            bank.bank_name = bank.bank_name.trim().to_owned();
            bank.account_name = bank.account_name.trim().to_owned();
            bank.account_number = bank.account_number.trim().to_owned();
            bank.iban = bank.iban.trim().to_uppercase();
            bank.currency = fx::get_active_currency(&bank.currency).await?.code;
            if bank.bank_name.is_empty() || bank.account_name.is_empty() || bank.account_number.is_empty() {
                return Err(DomainError::InvalidStateTransition {
                    message: "Deposit bank account fields cannot be empty.".to_owned(),
                }
                .into());
            }
        }
        serde_json::to_value(banks)?
    } else {
        current.deposit_bank_accounts_json.clone()
    };

    let reason = patch.reason.map(|r| r.trim().to_owned()).filter(|r| !r.is_empty());
    let actor_id = actor.id;

    let updated = db::transaction(async |_| {
        update!(current {
            p2p_fee_bps: next_p2p_fee,
            withdrawal_fee_bps: next_withdrawal_fee,
            withdrawal_fixed_fee_minor: next_withdrawal_fixed,
            daily_limit_usd_minor: next_daily_limit,
            monthly_limit_usd_minor: next_monthly_limit,
            savings_default_apy_bps: next_apy,
            admin_interest_share_bps: next_admin_share,
            savings_min_balance_usd_minor: next_savings_min,
            deposit_bank_accounts_json: next_banks_json,
            updated_by_user_id: Some(actor_id),
        })
        .await?;

        let snapshot = serde_json::to_value(&current)?;
        create!(WalletSettingRevision {
            wallet_setting_id: current.id,
            snapshot_json: snapshot,
            changed_by_user_id: Some(actor_id),
            reason: reason.clone(),
        })
        .await?;

        Ok(current)
    })
    .await?;

    cache::forget(SETTINGS_CACHE_KEY).await?;

    let after_json = serde_json::to_value(&updated)?;
    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.settings.updated".to_owned(),
        target_type: Some("wallet_setting".to_owned()),
        target_id: Some(updated.id.to_string()),
        before_json: Some(before_json),
        after_json: Some(json!({ "settings": after_json, "reason": reason })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(updated)
}
