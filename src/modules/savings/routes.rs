use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::modules::identity::guard::ApiTokens;
use crate::modules::identity::middleware::{ensure_active_user, ensure_not_frozen, ensure_verified_email};
use crate::modules::savings::handlers;

pub fn api(route: &mut Router) {
    route
        .prefix("/savings")
        .middleware((
            Authenticate::via::<ApiTokens>(),
            ensure_active_user,
            ensure_verified_email,
        ))
        .group(|route| {
            route.get("/plans", handlers::list_plans);
            route.get("/accounts", handlers::list_accounts);
            route.get("/accounts/{id}", handlers::show_account);
            route.get("/accounts/{id}/payouts", handlers::list_account_payouts);

            route.middleware(ensure_not_frozen).group(|route| {
                route.post("/accounts", handlers::open_account);
                route.post("/accounts/{id}/fund", handlers::fund_account);
                route.post("/accounts/{id}/withdraw", handlers::withdraw_account);
                route.post("/accounts/{id}/close", handlers::close_account);
            });
        });
}
