use laravel::queue::{Queueable, job};
use tracing::{error, info};

use crate::modules::ledger::reconciliation;
use crate::shared::DomainError;

#[derive(Queueable)]
pub struct RunDailyReconciliation;

#[job]
impl RunDailyReconciliation {
    pub async fn handle(self) -> laravel::Result<()> {
        let report = reconciliation::reconcile_all().await?;

        if report.is_healthy {
            info!(
                accounts_checked = report.accounts_checked,
                "Daily ledger reconciliation passed with zero discrepancies"
            );
            Ok(())
        } else {
            error!(
                unbalanced = report.unbalanced_transactions.len(),
                mismatches = report.account_mismatches.len(),
                imbalances = report.currency_imbalances.len(),
                "CRITICAL: Daily ledger reconciliation detected integrity discrepancies"
            );
            Err(DomainError::UnbalancedLedger.into())
        }
    }
}
