use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::modules::identity::guard::ApiTokens;
use crate::modules::identity::middleware::{ensure_active_user, ensure_not_frozen, ensure_verified_email};
use crate::modules::social::handlers;

pub fn api(route: &mut Router) {
    route
        .middleware((
            Authenticate::via::<ApiTokens>(),
            ensure_active_user,
            ensure_verified_email,
        ))
        .group(|route| {
            route.prefix("/friends").group(|route| {
                route.get("/", handlers::list_friends);
                route.get("/requests", handlers::list_friend_requests);
                route.post("/requests", handlers::send_friend_request);
                route.post("/requests/{id}/accept", handlers::accept_friend_request);
                route.post("/requests/{id}/decline", handlers::decline_friend_request);
                route.delete("/{user_id}", handlers::remove_friend);
                route.post("/{user_id}/block", handlers::block_user);
                route.delete("/{user_id}/block", handlers::unblock_user);
            });

            route.prefix("/conversations").group(|route| {
                route.get("/", handlers::list_conversations);
                route.get("/{id}/messages", handlers::list_messages);
                route.post("/{id}/messages", handlers::send_message);
                route.post("/{id}/read", handlers::mark_conversation_read);
                route.post("/{id}/payment-requests", handlers::create_payment_request);
            });

            route.prefix("/payment-requests").group(|route| {
                route.get("/", handlers::list_payment_requests);
                route.post("/{id}/decline", handlers::decline_payment_request);
                route.post("/{id}/cancel", handlers::cancel_payment_request);

                route.middleware(ensure_not_frozen).group(|route| {
                    route.post("/{id}/pay", handlers::pay_payment_request);
                });
            });
        });
}
