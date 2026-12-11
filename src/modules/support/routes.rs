use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::modules::identity::guard::ApiTokens;
use crate::modules::identity::middleware::{ensure_active_user, ensure_verified_email};
use crate::modules::support::handlers;

pub fn api(route: &mut Router) {
    // Support remains open even when a wallet is frozen so affected users can contact staff.
    route
        .prefix("/support")
        .middleware((
            Authenticate::via::<ApiTokens>(),
            ensure_active_user,
            ensure_verified_email,
        ))
        .group(|route| {
            route.get("/tickets", handlers::index);
            route.post("/tickets", handlers::store);
            route.get("/tickets/{id}", handlers::show);
            route.post("/tickets/{id}/messages", handlers::reply);
            route.post("/tickets/{id}/close", handlers::close);
            route.get("/attachments/{message_id}", handlers::download_attachment);
        });
}
