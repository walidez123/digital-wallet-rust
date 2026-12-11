use laravel::queue::{Queueable, job};
use tracing::info;

use crate::modules::savings::interest;

#[derive(Queueable)]
pub struct RunSavingsInterestAccrual;

#[job]
impl RunSavingsInterestAccrual {
    pub async fn handle(self) -> laravel::Result<()> {
        let summary = interest::process_due_accruals().await?;
        info!(
            vaults_checked = summary.vaults_checked,
            payouts_paid = summary.payouts_paid,
            payouts_skipped = summary.payouts_skipped,
            total_user_net_minor = summary.total_user_net_minor,
            total_admin_share_minor = summary.total_admin_share_minor,
            "Completed scheduled savings interest accrual"
        );
        Ok(())
    }
}
