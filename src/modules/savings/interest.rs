use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp};
use serde::Serialize;
use serde_json::json;

use crate::modules::identity::models::User;
use crate::modules::ledger::engine::{self, PostTransactionRequest, PostingLeg};
use crate::modules::ledger::fx;
use crate::modules::ledger::models::{AccountType, EntryDirection, LedgerAccount, LedgerTransactionKind};
use crate::modules::savings::models::{
    InterestPayoutStatus, PayoutFrequency, SavingsAccount, SavingsAccountStatus, SavingsInterestPayout, SavingsPlan,
    SavingsPlanCurrencyMinimum,
};
use crate::shared::{DomainError, Money};

const MAX_CATCH_UP_PERIODS: usize = 31;

#[derive(Clone, Debug, Default, Serialize)]
pub struct AccrualRunSummary {
    pub vaults_checked: usize,
    pub payouts_paid: usize,
    pub payouts_skipped: usize,
    pub total_user_net_minor: i64,
    pub total_admin_share_minor: i64,
}

impl AccrualRunSummary {
    fn merge(&mut self, other: Self) {
        self.vaults_checked += other.vaults_checked;
        self.payouts_paid += other.payouts_paid;
        self.payouts_skipped += other.payouts_skipped;
        self.total_user_net_minor += other.total_user_net_minor;
        self.total_admin_share_minor += other.total_admin_share_minor;
    }
}

pub fn calculate_period_gross_minor(
    principal_minor: i64,
    annual_rate_bps: i32,
    frequency: PayoutFrequency,
) -> Result<i64, DomainError> {
    if principal_minor < 0 || !(0..=10_000).contains(&annual_rate_bps) {
        return Err(DomainError::ArithmeticOverflow);
    }
    if principal_minor == 0 || annual_rate_bps == 0 {
        return Ok(0);
    }

    let principal = i128::from(principal_minor);
    let apy = i128::from(annual_rate_bps);

    let gross = match frequency {
        PayoutFrequency::Daily => (principal * apy) / (10_000_i128 * 365_i128),
        PayoutFrequency::Weekly => (principal * apy * 7_i128) / (10_000_i128 * 365_i128),
        PayoutFrequency::Monthly => (principal * apy) / (10_000_i128 * 12_i128),
    };

    i64::try_from(gross).map_err(|_| DomainError::ArithmeticOverflow)
}

/// Returns `(gross, user_net, admin_share)` where `user_net + admin_share == gross`.
pub fn calculate_payout_split(
    principal_minor: i64,
    annual_rate_bps: i32,
    admin_share_bps: i32,
    frequency: PayoutFrequency,
) -> Result<(i64, i64, i64), DomainError> {
    let gross = calculate_period_gross_minor(principal_minor, annual_rate_bps, frequency)?;
    if gross == 0 {
        return Ok((0, 0, 0));
    }

    let (admin_share, user_net) = Money::from_minor(gross).split_bps(admin_share_bps)?;
    Ok((gross, user_net.minor(), admin_share.minor()))
}

pub fn next_payout_timestamp(from: Timestamp, frequency: PayoutFrequency) -> laravel::Result<Timestamp> {
    let utc = from.in_tz("UTC")?;
    let next = match frequency {
        PayoutFrequency::Daily => utc.plus(1.day()),
        PayoutFrequency::Weekly => utc.plus(7.days()),
        PayoutFrequency::Monthly => utc.plus(1.month()),
    };
    Ok(next.timestamp())
}

pub fn period_key_for(due_at: Timestamp, frequency: PayoutFrequency) -> String {
    let prefix = match frequency {
        PayoutFrequency::Daily => "D",
        PayoutFrequency::Weekly => "W",
        PayoutFrequency::Monthly => "M",
    };
    format!("{prefix}:{}", due_at.format("%Y-%m-%d"))
}

pub async fn resolve_min_balance_minor(plan: &SavingsPlan, currency: &str) -> laravel::Result<i64> {
    let code = fx::get_active_currency(currency).await?.code;

    if let Some(override_row) = SavingsPlanCurrencyMinimum::query()
        .filter(
            SavingsPlanCurrencyMinimum::savings_plan_id.eq(plan.id) & SavingsPlanCurrencyMinimum::currency.eq(&code),
        )
        .first()
        .await?
    {
        return Ok(override_row.min_balance_minor);
    }

    if plan.min_balance_usd_minor == 0 {
        return Ok(0);
    }

    let base = fx::base_currency().await?;
    if code == base.code {
        return Ok(plan.min_balance_usd_minor);
    }

    let cur = fx::get_active_currency(&code).await?;
    let (rate, _) = fx::resolve_rate(&base.code, &cur.code).await?;
    Ok(fx::convert_minor_exact(
        plan.min_balance_usd_minor,
        &rate,
        base.minor_unit_digits,
        cur.minor_unit_digits,
    )?)
}

enum PeriodOutcome {
    NotDueOrClosed,
    Processed {
        paid: bool,
        user_net_minor: i64,
        admin_share_minor: i64,
    },
}

pub async fn accrue_account_if_due(account_id: i64) -> laravel::Result<AccrualRunSummary> {
    let initial = SavingsAccount::find_or_fail(account_id).await?;
    if initial.status != SavingsAccountStatus::Active {
        return Ok(AccrualRunSummary::default());
    }

    let interest_pool = engine::get_system_account(AccountType::SystemInterestPool, &initial.currency).await?;
    let interest_revenue = engine::get_system_account(AccountType::SystemInterestRevenue, &initial.currency).await?;
    let interest_pool_id = interest_pool.id;
    let interest_revenue_id = interest_revenue.id;

    let mut summary = AccrualRunSummary {
        vaults_checked: 1,
        ..Default::default()
    };

    for _ in 0..MAX_CATCH_UP_PERIODS {
        let now = laravel::now().timestamp();

        let outcome = db::transaction_with_attempts(3, async move |_| {
            let mut account = db::query!("SELECT * FROM savings_accounts WHERE id = {account_id} FOR UPDATE")
                .select_as::<SavingsAccount>()
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| DomainError::InvalidStateTransition {
                    message: "Savings account not found.".to_owned(),
                })?;

            if account.status != SavingsAccountStatus::Active || account.next_payout_at > now {
                return Ok(PeriodOutcome::NotDueOrClosed);
            }

            let plan = SavingsPlan::find_or_fail(account.savings_plan_id).await?;
            let owner = User::find_or_fail(account.user_id).await?;
            let ledger_id = account.ledger_account_id;

            let ledger_acct = db::query!("SELECT * FROM ledger_accounts WHERE id = {ledger_id} FOR UPDATE")
                .select_as::<LedgerAccount>()
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| DomainError::InvalidStateTransition {
                    message: "Savings ledger account missing.".to_owned(),
                })?;

            let due_at = account.next_payout_at;
            let period_key = period_key_for(due_at, plan.payout_frequency);
            let next_due = next_payout_timestamp(due_at, plan.payout_frequency)?;

            // Guard against duplicate payouts for the same period key.
            if SavingsInterestPayout::query()
                .filter(
                    SavingsInterestPayout::savings_account_id.eq(account.id)
                        & SavingsInterestPayout::period_key.eq(&period_key),
                )
                .exists()
                .await?
            {
                update!(account {
                    next_payout_at: next_due,
                })
                .await?;
                return Ok(PeriodOutcome::NotDueOrClosed);
            }

            if !owner.is_active() {
                create!(SavingsInterestPayout {
                    savings_account_id: account.id,
                    period_key: &period_key,
                    principal_minor: ledger_acct.balance_minor,
                    annual_rate_bps: plan.annual_interest_rate_bps,
                    admin_share_bps: plan.admin_share_bps,
                    gross_interest_minor: 0,
                    user_net_minor: 0,
                    admin_share_minor: 0,
                    currency: &account.currency,
                    status: InterestPayoutStatus::SkippedAccountFrozen,
                    ledger_transaction_id: None::<i64>,
                })
                .await?;

                update!(account {
                    next_payout_at: next_due,
                })
                .await?;

                return Ok(PeriodOutcome::Processed {
                    paid: false,
                    user_net_minor: 0,
                    admin_share_minor: 0,
                });
            }

            let min_balance_minor = resolve_min_balance_minor(&plan, &account.currency).await?;
            if ledger_acct.balance_minor < min_balance_minor {
                create!(SavingsInterestPayout {
                    savings_account_id: account.id,
                    period_key: &period_key,
                    principal_minor: ledger_acct.balance_minor,
                    annual_rate_bps: plan.annual_interest_rate_bps,
                    admin_share_bps: plan.admin_share_bps,
                    gross_interest_minor: 0,
                    user_net_minor: 0,
                    admin_share_minor: 0,
                    currency: &account.currency,
                    status: InterestPayoutStatus::SkippedBelowMin,
                    ledger_transaction_id: None::<i64>,
                })
                .await?;

                update!(account {
                    next_payout_at: next_due,
                })
                .await?;

                return Ok(PeriodOutcome::Processed {
                    paid: false,
                    user_net_minor: 0,
                    admin_share_minor: 0,
                });
            }

            let (gross, user_net, admin_share) = calculate_payout_split(
                ledger_acct.balance_minor,
                plan.annual_interest_rate_bps,
                plan.admin_share_bps,
                plan.payout_frequency,
            )?;

            if gross <= 0 {
                create!(SavingsInterestPayout {
                    savings_account_id: account.id,
                    period_key: &period_key,
                    principal_minor: ledger_acct.balance_minor,
                    annual_rate_bps: plan.annual_interest_rate_bps,
                    admin_share_bps: plan.admin_share_bps,
                    gross_interest_minor: 0,
                    user_net_minor: 0,
                    admin_share_minor: 0,
                    currency: &account.currency,
                    status: InterestPayoutStatus::SkippedZeroYield,
                    ledger_transaction_id: None::<i64>,
                })
                .await?;

                update!(account {
                    next_payout_at: next_due,
                })
                .await?;

                return Ok(PeriodOutcome::Processed {
                    paid: false,
                    user_net_minor: 0,
                    admin_share_minor: 0,
                });
            }

            let mut legs = vec![PostingLeg {
                account_id: interest_pool_id,
                direction: EntryDirection::Debit,
                amount_minor: gross,
                currency: account.currency.clone(),
            }];
            if user_net > 0 {
                legs.push(PostingLeg {
                    account_id: ledger_acct.id,
                    direction: EntryDirection::Credit,
                    amount_minor: user_net,
                    currency: account.currency.clone(),
                });
            }
            if admin_share > 0 {
                legs.push(PostingLeg {
                    account_id: interest_revenue_id,
                    direction: EntryDirection::Credit,
                    amount_minor: admin_share,
                    currency: account.currency.clone(),
                });
            }

            let post_req = PostTransactionRequest {
                idempotency_key: format!("savings:{}:interest:{}", account.id, period_key),
                kind: LedgerTransactionKind::SavingsInterest,
                reference_type: Some("savings_account".to_owned()),
                reference_id: Some(account.id),
                description: Some(format!("Savings interest payout ({} - {})", account.name, period_key)),
                metadata_json: Some(json!({
                    "savings_account_id": account.id,
                    "period_key": period_key,
                    "principal_minor": ledger_acct.balance_minor,
                    "gross_interest_minor": gross,
                    "user_net_minor": user_net,
                    "admin_share_minor": admin_share,
                })),
                created_by_user_id: None,
                legs,
            };

            let ledger_tx = engine::post_transaction_in_tx(&post_req).await?;

            create!(SavingsInterestPayout {
                savings_account_id: account.id,
                period_key: &period_key,
                principal_minor: ledger_acct.balance_minor,
                annual_rate_bps: plan.annual_interest_rate_bps,
                admin_share_bps: plan.admin_share_bps,
                gross_interest_minor: gross,
                user_net_minor: user_net,
                admin_share_minor: admin_share,
                currency: &account.currency,
                status: InterestPayoutStatus::Paid,
                ledger_transaction_id: Some(ledger_tx.id),
            })
            .await?;

            let new_earned = account
                .total_interest_earned_minor
                .checked_add(user_net)
                .ok_or(DomainError::ArithmeticOverflow)?;
            let new_admin_share = account
                .total_admin_share_minor
                .checked_add(admin_share)
                .ok_or(DomainError::ArithmeticOverflow)?;

            update!(account {
                last_interest_paid_at: Some(now),
                next_payout_at: next_due,
                total_interest_earned_minor: new_earned,
                total_admin_share_minor: new_admin_share,
            })
            .await?;

            Ok(PeriodOutcome::Processed {
                paid: true,
                user_net_minor: user_net,
                admin_share_minor: admin_share,
            })
        })
        .await?;

        match outcome {
            PeriodOutcome::NotDueOrClosed => break,
            PeriodOutcome::Processed {
                paid,
                user_net_minor,
                admin_share_minor,
            } => {
                if paid {
                    summary.payouts_paid += 1;
                    summary.total_user_net_minor += user_net_minor;
                    summary.total_admin_share_minor += admin_share_minor;

                    crate::modules::notifications::service::notify_best_effort(
                        crate::modules::notifications::service::NotifyPayload {
                            user_id: initial.user_id,
                            kind: "savings_interest_paid",
                            title: "Savings Interest Paid".to_owned(),
                            body: format!(
                                "Your savings vault '{}' earned {} {} in interest.",
                                initial.name, user_net_minor, initial.currency
                            ),
                            data: Some(json!({
                                "savings_account_id": initial.id,
                                "user_net_minor": user_net_minor,
                                "currency": initial.currency,
                            })),
                            send_email: false,
                        },
                    )
                    .await;
                } else {
                    summary.payouts_skipped += 1;
                }
            }
        }
    }

    Ok(summary)
}

pub async fn process_due_accruals() -> laravel::Result<AccrualRunSummary> {
    let now = laravel::now().timestamp();
    let active_status = SavingsAccountStatus::Active;

    let due_ids: Vec<i64> = db::query!(
        "SELECT id
         FROM savings_accounts
         WHERE status = {active_status} AND next_payout_at <= {now}
         ORDER BY id ASC"
    )
    .select_as()
    .await?;

    let mut total = AccrualRunSummary::default();
    for id in due_ids {
        let one = accrue_account_if_due(id).await?;
        total.merge(one);
    }

    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::{calculate_payout_split, calculate_period_gross_minor};
    use crate::modules::savings::models::PayoutFrequency;

    #[test]
    fn calculates_daily_weekly_monthly_gross_interest_with_integer_math() {
        // $1,000.00 (100_000 minor) at 7.30% APY (730 bps)
        // Daily = floor(100_000 * 730 / 3_650_000) = 20 minor ($0.20/day)
        let daily = calculate_period_gross_minor(100_000, 730, PayoutFrequency::Daily).unwrap();
        assert_eq!(daily, 20);

        // Weekly = floor(100_000 * 730 * 7 / 3_650_000) = 140 minor ($1.40/week)
        let weekly = calculate_period_gross_minor(100_000, 730, PayoutFrequency::Weekly).unwrap();
        assert_eq!(weekly, 140);

        // Monthly = floor(100_000 * 600 / 120_000) = 500 minor ($5.00/mo at 6% APY)
        let monthly = calculate_period_gross_minor(100_000, 600, PayoutFrequency::Monthly).unwrap();
        assert_eq!(monthly, 500);
    }

    #[test]
    fn split_conserves_gross_interest_across_admin_share_bounds() {
        for share_bps in [0, 2000, 3333, 10000] {
            let (gross, user_net, admin_share) =
                calculate_payout_split(100_000, 750, share_bps, PayoutFrequency::Monthly).unwrap();
            assert_eq!(gross, 625);
            assert_eq!(user_net + admin_share, gross);
        }
    }

    #[test]
    fn compounding_over_multiple_daily_periods_uses_updated_principal() {
        // Balance where daily yield raises the integer daily payout on subsequent periods
        let mut principal: i64 = 100_000_000;
        let mut payouts = Vec::new();
        for _ in 0..3 {
            let (gross, user_net, admin) =
                calculate_payout_split(principal, 730, 2000, PayoutFrequency::Daily).unwrap();
            assert_eq!(user_net + admin, gross);
            principal += user_net;
            payouts.push(user_net);
        }
        assert!(payouts[1] > payouts[0]);
        assert!(payouts.iter().sum::<i64>() > 48_000);
    }
}
