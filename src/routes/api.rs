use laravel::prelude::*;
use serde_json::json;

use crate::modules;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.prefix("/v1").group(|route| {
        modules::identity::routes::api(route);
        modules::ledger::routes::api(route);
        modules::wallet::routes::api(route);
        modules::savings::routes::api(route);
        modules::social::routes::api(route);
        modules::notifications::routes::api(route);
        modules::support::routes::api(route);
        modules::admin::routes::api(route);
    });
}
