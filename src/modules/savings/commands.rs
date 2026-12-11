use laravel::console::{Console, command};

use crate::modules::savings::interest;

/// Process all due daily, weekly, and monthly savings interest payouts.
#[command("savings:accrue-interest")]
pub async fn accrue_interest(console: &mut Console) -> laravel::Result<()> {
    let summary = interest::process_due_accruals().await?;

    console.success(format!(
        "Savings accrual complete: checked={}, paid={}, skipped={}, user_net_minor={}, admin_share_minor={}",
        summary.vaults_checked,
        summary.payouts_paid,
        summary.payouts_skipped,
        summary.total_user_net_minor,
        summary.total_admin_share_minor
    ));

    Ok(())
}
