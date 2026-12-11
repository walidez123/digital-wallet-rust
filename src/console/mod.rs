mod inspire;

use laravel::schedule::{self, Schedule};

use crate::modules::ledger::jobs::RunDailyReconciliation;
use crate::modules::savings::jobs::RunSavingsInterestAccrual;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();

    schedule
        .job(RunSavingsInterestAccrual)
        .hourly()
        .without_overlapping()
        .on_one_runner();

    schedule
        .job(RunDailyReconciliation)
        .daily_at("02:00")
        .without_overlapping()
        .on_one_runner();
}
