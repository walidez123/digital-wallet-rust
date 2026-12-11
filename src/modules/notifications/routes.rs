use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::modules::identity::guard::ApiTokens;
use crate::modules::identity::middleware::{ensure_active_user, ensure_verified_email};
use crate::modules::notifications::handlers;

pub fn api(route: &mut Router) {
    route
        .prefix("/notifications")
        .middleware((
            Authenticate::via::<ApiTokens>(),
            ensure_active_user,
            ensure_verified_email,
        ))
        .group(|route| {
            route.get("/", handlers::index);
            route.post("/read-all", handlers::mark_all_read);
            route.post("/{id}/read", handlers::mark_read);
        });
}
