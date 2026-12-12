use laravel::prelude::*;

use crate::http::handlers::pages;

pub fn routes(route: &mut Router) {
    route.get("/", pages::dashboard);
    route.get("/login", pages::login);
    route.get("/register", pages::register);
    route.get("/verify", pages::verify);
    route.get("/reset-password", pages::reset_password);
    route.get("/savings", pages::savings);
    route.get("/social", pages::social);
    route.get("/support", pages::support);
    route.get("/notifications", pages::notifications);
    route.get("/profile", pages::profile);
    route.get("/admin", pages::admin);

    route.fallback(async || laravel::abort(404));
}
