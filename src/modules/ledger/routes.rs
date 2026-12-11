use laravel::prelude::*;

use crate::modules::ledger::handlers;

pub fn api(route: &mut Router) {
    route.get("/currencies", handlers::list_currencies);
    route.get("/fx/quote", handlers::quote);
}
