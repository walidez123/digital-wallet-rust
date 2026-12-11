use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::modules::admin::handlers;
use crate::modules::identity::guard::ApiTokens;
use crate::modules::identity::middleware::{ensure_active_user, ensure_verified_email};

pub fn api(route: &mut Router) {
    route
        .prefix("/admin")
        .middleware((
            Authenticate::via::<ApiTokens>(),
            ensure_active_user,
            ensure_verified_email,
        ))
        .group(|route| {
            route.get("/permissions", handlers::list_permissions);

            route.get("/roles", handlers::list_roles);
            route.post("/roles", handlers::store_role);
            route.patch("/roles/{role}", handlers::update_role);
            route.delete("/roles/{role}", handlers::destroy_role);

            route.get("/staff", handlers::list_staff);
            route.post("/staff", handlers::store_staff);
            route.put("/staff/{user}/roles", handlers::assign_staff_roles);

            route.get("/audit-logs", handlers::list_audit_logs);

            route.get("/currencies", handlers::list_currencies);
            route.post("/currencies", handlers::store_currency);
            route.patch("/currencies/{code}", handlers::update_currency);

            route.get("/exchange-rates", handlers::list_exchange_rates);
            route.put("/exchange-rates", handlers::upsert_exchange_rate);
            route.get("/exchange-rates/revisions", handlers::list_exchange_rate_revisions);

            route.get("/settings", handlers::show_settings);
            route.patch("/settings", handlers::update_settings);
            route.get("/settings/revisions", handlers::list_setting_revisions);

            route.get("/ledger/reconcile", handlers::reconcile_ledger);
            route.get("/treasury/summary", handlers::treasury_summary);

            route.get("/deposits", handlers::list_deposits);
            route.get("/deposits/{id}/receipt", handlers::download_deposit_receipt);
            route.post("/deposits/{id}/approve", handlers::approve_deposit);
            route.post("/deposits/{id}/reject", handlers::reject_deposit);

            route.get("/withdrawals", handlers::list_withdrawals);
            route.post("/withdrawals/{id}/complete", handlers::complete_withdrawal);
            route.post("/withdrawals/{id}/reject", handlers::reject_withdrawal);

            route.get("/users", handlers::list_users);
            route.post("/users/{user}/freeze", handlers::freeze_user);
            route.post("/users/{user}/unfreeze", handlers::unfreeze_user);
            route.patch("/users/{user}/limits", handlers::update_user_limits);

            route.get("/savings/plans", handlers::list_savings_plans);
            route.post("/savings/plans", handlers::store_savings_plan);
            route.patch("/savings/plans/{id}", handlers::update_savings_plan);
            route.put(
                "/savings/plans/{id}/minimums/{currency}",
                handlers::upsert_savings_minimum,
            );
            route.post("/savings/accrue", handlers::trigger_savings_accrual);

            route.get("/support/tickets", handlers::list_support_tickets);
            route.get("/support/tickets/{id}", handlers::show_support_ticket);
            route.post("/support/tickets/{id}/messages", handlers::reply_support_ticket);
            route.patch("/support/tickets/{id}", handlers::update_support_ticket);
            route.get(
                "/support/attachments/{message_id}",
                handlers::download_support_attachment,
            );
        });
}
