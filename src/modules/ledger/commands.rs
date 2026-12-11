use laravel::console::{Console, command};

use crate::modules::ledger::{engine, models::Currency, reconciliation};

/// Verify full double-entry ledger balance and per-account integrity across all currencies.
#[command("ledger:reconcile")]
pub async fn ledger_reconcile(console: &mut Console) -> laravel::Result<()> {
    let report = reconciliation::reconcile_all().await?;

    if report.is_healthy {
        console.success(format!(
            "Ledger reconciliation healthy ({} account(s) verified).",
            report.accounts_checked
        ));
        Ok(())
    } else {
        console.error(format!(
            "Ledger reconciliation FAILED: unbalanced_tx={}, mismatches={}, currency_imbalances={}",
            report.unbalanced_transactions.len(),
            report.account_mismatches.len(),
            report.currency_imbalances.len()
        ));
        Err(crate::shared::DomainError::UnbalancedLedger.into())
    }
}

/// Ensure system ledger accounts exist for all active currencies.
#[command("ledger:seed-defaults")]
pub async fn ledger_seed_defaults(console: &mut Console) -> laravel::Result<()> {
    let currencies = Currency::query().filter(Currency::is_active.eq(true)).get().await?;
    for cur in &currencies {
        engine::ensure_system_accounts(&cur.code).await?;
    }

    console.success(format!(
        "Seeded system ledger accounts for {} active currency(ies).",
        currencies.len()
    ));
    Ok(())
}
