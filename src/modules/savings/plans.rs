use laravel::db::{self, values};
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::json;

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::ledger::fx;
use crate::modules::savings::interest;
use crate::modules::savings::models::{PayoutFrequency, SavingsPlan, SavingsPlanCurrencyMinimum};
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

#[derive(Clone, Debug, Serialize)]
pub struct PlanView {
    pub plan: SavingsPlan,
    pub currency: String,
    pub effective_min_balance_minor: i64,
    pub currency_minimums: Vec<SavingsPlanCurrencyMinimum>,
}

#[derive(Clone, Debug, Default)]
pub struct UpdatePlanPatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub annual_interest_rate_bps: Option<i32>,
    pub admin_share_bps: Option<i32>,
    pub min_balance_usd_minor: Option<i64>,
    pub is_active: Option<bool>,
}

pub async fn list_active_plans_for_currency(currency: &str) -> laravel::Result<Vec<PlanView>> {
    let cur = fx::get_active_currency(currency).await?.code;
    let plans = SavingsPlan::query()
        .filter(SavingsPlan::is_active.eq(true))
        .order_by(SavingsPlan::id)
        .get()
        .await?;

    let minimums = SavingsPlanCurrencyMinimum::query().get().await?;
    let mut views = Vec::with_capacity(plans.len());

    for plan in plans {
        let plan_mins: Vec<_> = minimums
            .iter()
            .filter(|m| m.savings_plan_id == plan.id)
            .cloned()
            .collect();
        let effective_min = interest::resolve_min_balance_minor(&plan, &cur).await?;
        views.push(PlanView {
            plan,
            currency: cur.clone(),
            effective_min_balance_minor: effective_min,
            currency_minimums: plan_mins,
        });
    }

    Ok(views)
}

pub async fn list_all_plans() -> laravel::Result<Vec<PlanView>> {
    let base = fx::base_currency().await?.code;
    let plans = SavingsPlan::query().order_by(SavingsPlan::id).get().await?;
    let minimums = SavingsPlanCurrencyMinimum::query().get().await?;

    let mut views = Vec::with_capacity(plans.len());
    for plan in plans {
        let plan_mins: Vec<_> = minimums
            .iter()
            .filter(|m| m.savings_plan_id == plan.id)
            .cloned()
            .collect();
        let effective_min = interest::resolve_min_balance_minor(&plan, &base).await?;
        views.push(PlanView {
            plan,
            currency: base.clone(),
            effective_min_balance_minor: effective_min,
            currency_minimums: plan_mins,
        });
    }

    Ok(views)
}

#[allow(clippy::too_many_arguments)]
pub async fn create_plan(
    actor: &User,
    slug: String,
    name: String,
    description: Option<String>,
    payout_frequency: PayoutFrequency,
    annual_interest_rate_bps: i32,
    admin_share_bps: i32,
    min_balance_usd_minor: i64,
    is_active: bool,
    ctx: RequestContext,
) -> laravel::Result<SavingsPlan> {
    if !(0..=10_000).contains(&annual_interest_rate_bps) || !(0..=10_000).contains(&admin_share_bps) {
        return Err(DomainError::InvalidStateTransition {
            message: "Interest rate and admin share must be between 0 and 10000 bps.".to_owned(),
        }
        .into());
    }
    if min_balance_usd_minor < 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "min_balance_usd_minor must be non-negative.".to_owned(),
        }
        .into());
    }

    let clean_slug = slug.trim().to_lowercase();
    let clean_name = name.trim().to_owned();
    let clean_desc = description.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());

    let plan = create!(SavingsPlan {
        slug: &clean_slug,
        name: &clean_name,
        description: clean_desc,
        payout_frequency: payout_frequency,
        annual_interest_rate_bps: annual_interest_rate_bps,
        admin_share_bps: admin_share_bps,
        min_balance_usd_minor: min_balance_usd_minor,
        is_active: is_active,
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.savings_plan.created".to_owned(),
        target_type: Some("savings_plan".to_owned()),
        target_id: Some(plan.id.to_string()),
        before_json: None,
        after_json: Some(serde_json::to_value(&plan)?),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(plan)
}

pub async fn update_plan(
    actor: &User,
    plan_id: i64,
    patch: UpdatePlanPatch,
    ctx: RequestContext,
) -> laravel::Result<SavingsPlan> {
    let mut plan = SavingsPlan::find_or_fail(plan_id).await?;
    let before_json = serde_json::to_value(&plan)?;

    let next_name = patch
        .name
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| plan.name.clone());
    let next_desc = patch.description.or_else(|| plan.description.clone());
    let next_apy = patch.annual_interest_rate_bps.unwrap_or(plan.annual_interest_rate_bps);
    let next_share = patch.admin_share_bps.unwrap_or(plan.admin_share_bps);
    let next_min = patch.min_balance_usd_minor.unwrap_or(plan.min_balance_usd_minor);
    let next_active = patch.is_active.unwrap_or(plan.is_active);

    if !(0..=10_000).contains(&next_apy) || !(0..=10_000).contains(&next_share) || next_min < 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Invalid interest rate, share, or minimum balance bounds.".to_owned(),
        }
        .into());
    }

    update!(plan {
        name: &next_name,
        description: next_desc,
        annual_interest_rate_bps: next_apy,
        admin_share_bps: next_share,
        min_balance_usd_minor: next_min,
        is_active: next_active,
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.savings_plan.updated".to_owned(),
        target_type: Some("savings_plan".to_owned()),
        target_id: Some(plan.id.to_string()),
        before_json: Some(before_json),
        after_json: Some(serde_json::to_value(&plan)?),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(plan)
}

pub async fn upsert_plan_currency_minimum(
    actor: &User,
    plan_id: i64,
    currency: String,
    min_balance_minor: i64,
    ctx: RequestContext,
) -> laravel::Result<SavingsPlanCurrencyMinimum> {
    if min_balance_minor < 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "min_balance_minor must be non-negative.".to_owned(),
        }
        .into());
    }

    let plan = SavingsPlan::find_or_fail(plan_id).await?;
    let code = fx::get_active_currency(&currency).await?.code;
    let now = laravel::now().timestamp();

    db::table("savings_plan_currency_minimums")
        .upsert(
            values! {
                savings_plan_id: plan.id,
                currency: &code,
                min_balance_minor: min_balance_minor,
                created_at: now,
                updated_at: now,
            },
            ["savings_plan_id", "currency"],
            ["min_balance_minor", "updated_at"],
        )
        .await?;

    let row = SavingsPlanCurrencyMinimum::query()
        .filter(
            SavingsPlanCurrencyMinimum::savings_plan_id.eq(plan.id) & SavingsPlanCurrencyMinimum::currency.eq(&code),
        )
        .first()
        .await?
        .ok_or_else(|| DomainError::InvalidStateTransition {
            message: "Failed to persist currency minimum.".to_owned(),
        })?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.savings_plan.minimum_upserted".to_owned(),
        target_type: Some("savings_plan_currency_minimum".to_owned()),
        target_id: Some(row.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "savings_plan_id": plan.id,
            "currency": code,
            "min_balance_minor": min_balance_minor,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(row)
}
