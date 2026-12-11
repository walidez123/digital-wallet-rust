use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::modules::identity::guard::ApiTokens;
use crate::modules::identity::handlers;
use crate::modules::identity::middleware::{ensure_active_user, ensure_verified_email};

pub fn api(route: &mut Router) {
    route.prefix("/auth").group(|route| {
        route
            .post("/register", handlers::register)
            .middleware(Throttle::per_minute(10).bucket("api-register"));

        route.post("/login", handlers::login);

        route
            .post("/forgot-password", handlers::forgot_password)
            .middleware(Throttle::per_minute(5).bucket("api-forgot-password"));

        route
            .post("/reset-password", handlers::reset_password)
            .middleware(Throttle::per_minute(5).bucket("api-reset-password"));
    });

    route
        .middleware((Authenticate::via::<ApiTokens>(), ensure_active_user))
        .group(|route| {
            route.post("/auth/logout", handlers::logout);
            route.post("/auth/logout-other-devices", handlers::logout_other_devices);

            route
                .post("/auth/email/resend", handlers::resend_verification)
                .middleware(Throttle::per_minute(6).bucket("api-verification-resend"));

            route
                .post("/auth/email/verify", handlers::verify_email)
                .middleware(Throttle::per_minute(6).bucket("api-verification-verify"));

            route.get("/me", handlers::me);

            route.middleware(ensure_verified_email).group(|route| {
                route.patch("/me", handlers::update_profile);
                route.put("/me/password", handlers::update_password);
                route.put("/me/pin", handlers::set_pin);
                route.post("/me/deactivate", handlers::deactivate);
            });
        });
}
