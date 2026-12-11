use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::modules::identity::guard::ApiTokens;
use crate::modules::identity::middleware::{ensure_active_user, ensure_not_frozen, ensure_verified_email};
use crate::modules::wallet::handlers;

pub fn api(route: &mut Router) {
    route
        .prefix("/wallet")
        .middleware((
            Authenticate::via::<ApiTokens>(),
            ensure_active_user,
            ensure_verified_email,
        ))
        .group(|route| {
            route.get("/summary", handlers::summary);
            route.get("/deposit-instructions", handlers::deposit_instructions);
            route.get("/transactions", handlers::list_transactions);
            route.get("/transactions/{id}/receipt", handlers::transaction_receipt);
            route.get("/statements/csv", handlers::download_csv_statement);

            route.get("/bank-accounts", handlers::list_bank_accounts);
            route.get("/deposits", handlers::list_deposits);
            route.get("/deposits/{id}", handlers::show_deposit);
            route.get("/deposits/{id}/receipt", handlers::download_deposit_receipt);

            route.get("/transfers", handlers::list_transfers);
            route.post("/transfers/quote", handlers::quote_transfer);

            route.get("/withdrawals", handlers::list_withdrawals);
            route.get("/withdrawals/{id}", handlers::show_withdrawal);

            route.middleware(ensure_not_frozen).group(|route| {
                route.post("/bank-accounts", handlers::store_bank_account);
                route.delete("/bank-accounts/{id}", handlers::destroy_bank_account);

                route.post("/deposits", handlers::store_deposit);
                route.post("/transfers", handlers::store_transfer);

                route.post("/withdrawals", handlers::store_withdrawal);
                route.post("/withdrawals/{id}/cancel", handlers::cancel_withdrawal);
            });
        });
}
