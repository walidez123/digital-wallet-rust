use app::models::User;
use app::modules::admin::permissions::seed_permissions_and_default_roles;
use app::modules::admin::wallet_ops;
use app::modules::identity::actions::RequestContext;
use app::modules::notifications::events::UserNotificationCreated;
use app::modules::notifications::mail::NotificationAlertMail;
use laravel::broadcast;
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn frozen_user_can_open_support_ticket_with_attachment_and_receive_staff_replies(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("attachments")?;
    let mail = mail::fake();
    let broadcasts = broadcast::fake();
    seed_permissions_and_default_roles().await?;

    let super_admin = User::factory().super_admin().create().await?;
    let alice = create!(User::factory() {
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;
    let bob = User::factory().create().await?;

    // Freeze Alice
    let alice_row = User::find_or_fail(alice.id).await?;
    wallet_ops::freeze_user(
        &super_admin,
        alice_row,
        "Verification required".to_owned(),
        RequestContext {
            ip_address: None,
            user_agent: None,
        },
    )
    .await?;
    let frozen_alice = User::find_or_fail(alice.id).await?;

    // Frozen user can still open a support ticket with a private attachment
    let create_res = app
        .post("/api/v1/support/tickets")
        .acting_as(&frozen_alice)
        .attach("attachment", Attachment::fake_image("id_card.png", 320, 240))
        .form([
            ("subject", "Please review my freeze"),
            ("category", "account"),
            ("priority", "high"),
            ("body", "Uploaded my verification photo."),
        ])
        .await;
    create_res.assert_created();
    let ticket_id = create_res.json()["ticket"]["ticket"]["id"].as_i64().unwrap();
    let msg_id = create_res.json()["ticket"]["messages"][0]["id"].as_i64().unwrap();
    let att_path = create_res.json()["ticket"]["messages"][0]["attachment_path"]
        .as_str()
        .unwrap()
        .to_owned();

    disk.assert_exists(&att_path).await;

    // Owner and support staff can download attachment; Bob gets 403
    app.get(format!("/api/v1/support/attachments/{msg_id}"))
        .acting_as(&frozen_alice)
        .await
        .assert_ok();

    app.get(format!("/api/v1/support/attachments/{msg_id}"))
        .acting_as(&bob)
        .await
        .assert_forbidden();

    app.get(format!("/api/v1/admin/support/attachments/{msg_id}"))
        .acting_as(&super_admin)
        .await
        .assert_ok();

    // Non-admin user cannot access admin support routes
    app.get("/api/v1/admin/support/tickets")
        .acting_as(&bob)
        .await
        .assert_forbidden();

    // Staff adds internal note (hidden from user) and public reply (triggers notification + email + broadcast)
    app.post(format!("/api/v1/admin/support/tickets/{ticket_id}/messages"))
        .acting_as(&super_admin)
        .json(json!({
            "body": "Internal check: document looks authentic.",
            "is_internal_note": true
        }))
        .await
        .assert_created();

    app.post(format!("/api/v1/admin/support/tickets/{ticket_id}/messages"))
        .acting_as(&super_admin)
        .json(json!({
            "body": "We reviewed your account and will unlock it shortly.",
            "is_internal_note": false
        }))
        .await
        .assert_created()
        .assert_json_path("ticket.status", "waiting_on_user");

    // User view filters out internal notes
    let detail = app
        .get(format!("/api/v1/support/tickets/{ticket_id}"))
        .acting_as(&frozen_alice)
        .await;
    detail.assert_ok();
    let msgs = detail.json()["ticket"]["messages"].as_array().unwrap().clone();
    assert_eq!(msgs.len(), 2);
    assert!(msgs.iter().all(|m| m["is_internal_note"] == false));

    // Staff resolves ticket
    app.patch(format!("/api/v1/admin/support/tickets/{ticket_id}"))
        .acting_as(&super_admin)
        .json(json!({ "status": "resolved" }))
        .await
        .assert_ok()
        .assert_json_path("ticket.status", "resolved");

    mail.assert_queued::<NotificationAlertMail>();
    broadcasts.assert_broadcasted_where::<UserNotificationCreated>(|e| {
        e.channels == [format!("private-user.{}", alice.id)] && e.payload["kind"] == "support_ticket_replied"
    });

    // User lists notifications, marks one read, and marks all read
    let notifs = app.get("/api/v1/notifications").acting_as(&frozen_alice).await;
    notifs.assert_ok();
    assert!(notifs.json()["unread_count"].as_i64().unwrap() >= 2);
    let first_notif_id = notifs.json()["notifications"]["data"][0]["id"].as_i64().unwrap();

    app.post(format!("/api/v1/notifications/{first_notif_id}/read"))
        .acting_as(&frozen_alice)
        .await
        .assert_ok();

    app.post("/api/v1/notifications/read-all")
        .acting_as(&frozen_alice)
        .await
        .assert_ok()
        .assert_json_path("unread_count", 0);

    Ok(())
}

#[laravel::test]
async fn deposit_approval_emits_notification_mail_and_reverb_broadcast(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("receipts")?;
    let mail = mail::fake();
    let broadcasts = broadcast::fake();
    seed_permissions_and_default_roles().await?;

    let super_admin = User::factory().super_admin().create().await?;
    let alice = create!(User::factory() { default_currency: "USD" }).await?;

    let dep = app
        .post("/api/v1/wallet/deposits")
        .acting_as(&alice)
        .attach("receipt", Attachment::fake_image("dep.png", 320, 240))
        .form([
            ("amount_minor", "15000"),
            ("sender_bank_name", "Horizon National Bank"),
            ("sender_account_name", "Alice"),
            ("transfer_reference", "NOTIF-DEP-1"),
        ])
        .await;
    dep.assert_created();
    let dep_id = dep.json()["deposit"]["id"].as_i64().unwrap();

    app.post(format!("/api/v1/admin/deposits/{dep_id}/approve"))
        .acting_as(&super_admin)
        .await
        .assert_ok();

    mail.assert_queued::<NotificationAlertMail>();
    broadcasts.assert_broadcasted_where::<UserNotificationCreated>(|e| {
        e.channels == [format!("private-user.{}", alice.id)] && e.payload["kind"] == "deposit_approved"
    });

    app.get("/api/v1/notifications")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_json_path("unread_count", 1);

    Ok(())
}
