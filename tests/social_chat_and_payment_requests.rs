use app::models::User;
use app::modules::admin::permissions::seed_permissions_and_default_roles;
use app::modules::admin::wallet_ops;
use app::modules::identity::actions::RequestContext;
use app::modules::ledger::engine::{
    self, PostTransactionRequest, PostingLeg, ensure_user_main_wallet, get_system_account, get_user_main_wallet,
};
use app::modules::ledger::models::{AccountType, EntryDirection, LedgerTransactionKind};
use app::modules::ledger::reconciliation;
use app::modules::notifications::events::UserNotificationCreated;
use app::modules::social::events::ChatMessageBroadcast;
use laravel::broadcast;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn seed_balance(user: &User, amount_minor: i64, key: &str) -> laravel::Result<()> {
    let wallet = ensure_user_main_wallet(user.id, &user.default_currency).await?;
    let clearing = get_system_account(AccountType::SystemDepositClearing, &user.default_currency).await?;
    engine::post_transaction(PostTransactionRequest {
        idempotency_key: key.to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: None,
        reference_id: None,
        description: Some("Social test deposit".to_owned()),
        metadata_json: None,
        created_by_user_id: Some(user.id),
        legs: vec![
            PostingLeg {
                account_id: clearing.id,
                direction: EntryDirection::Debit,
                amount_minor,
                currency: user.default_currency.clone(),
            },
            PostingLeg {
                account_id: wallet.id,
                direction: EntryDirection::Credit,
                amount_minor,
                currency: user.default_currency.clone(),
            },
        ],
    })
    .await?;
    Ok(())
}

async fn login_and_set_pin(app: &Application, user: &User, pin: &str) -> String {
    let login = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": user.email, "password": "Password123!" }))
        .await;
    let token = login.json()["token"].as_str().unwrap().to_owned();
    app.put("/api/v1/me/pin")
        .token(&token)
        .json(json!({
            "current_password": "Password123!",
            "pin": pin,
        }))
        .await
        .assert_ok();
    token
}

#[laravel::test]
async fn friends_chat_and_in_chat_payment_requests_work_end_to_end(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();

    let alice = create!(User::factory() {
        username: "alice_soc",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;
    let bob = create!(User::factory() {
        username: "bob_soc",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;
    let charlie = User::factory().create().await?;

    seed_balance(&bob, 50_000, "soc-bob-seed").await?;
    let alice_token = login_and_set_pin(&app, &alice, "1111").await;
    let bob_token = login_and_set_pin(&app, &bob, "2222").await;

    // Self friend request rejected
    app.post("/api/v1/friends/requests")
        .token(&alice_token)
        .json(json!({ "identifier": "@alice_soc" }))
        .await
        .assert_forbidden();

    // Alice sends friend request to Bob
    let req_res = app
        .post("/api/v1/friends/requests")
        .token(&alice_token)
        .json(json!({ "identifier": "@bob_soc" }))
        .await;
    req_res.assert_created();
    let friendship_id = req_res.json()["friendship"]["id"].as_i64().unwrap();

    // Bob accepts -> conversation created + notifications broadcast
    let accept_res = app
        .post(format!("/api/v1/friends/requests/{friendship_id}/accept"))
        .token(&bob_token)
        .await;
    accept_res.assert_ok();
    let conv_id = accept_res.json()["conversation"]["id"].as_i64().unwrap();

    // Non-participant Charlie cannot read or send in conversation
    app.get(format!("/api/v1/conversations/{conv_id}/messages"))
        .acting_as(&charlie)
        .await
        .assert_forbidden();

    // Alice sends chat message -> broadcasts on private-conversation.{conv_id}
    app.post(format!("/api/v1/conversations/{conv_id}/messages"))
        .token(&alice_token)
        .json(json!({ "body": "Hey Bob, can you split dinner?" }))
        .await
        .assert_created();

    broadcasts.assert_broadcasted_where::<ChatMessageBroadcast>(|e| {
        e.channels == [format!("private-conversation.{conv_id}")]
            && e.payload["body"] == "Hey Bob, can you split dinner?"
    });

    // Bob sees 1 unread, marks read
    let convs = app.get("/api/v1/conversations").token(&bob_token).await;
    convs.assert_ok();
    assert_eq!(convs.json()["conversations"][0]["unread_count"], 1);

    app.post(format!("/api/v1/conversations/{conv_id}/read"))
        .token(&bob_token)
        .await
        .assert_no_content();

    // Alice creates in-chat payment request for $20.00 (2000 minor)
    let pr_res = app
        .post(format!("/api/v1/conversations/{conv_id}/payment-requests"))
        .token(&alice_token)
        .json(json!({
            "amount_minor": 2_000,
            "note": "Dinner share"
        }))
        .await;
    pr_res.assert_created();
    let pr_id = pr_res.json()["payment_request"]["id"].as_i64().unwrap();

    // Bob pays with PIN
    let pay_res = app
        .post(format!("/api/v1/payment-requests/{pr_id}/pay"))
        .token(&bob_token)
        .header("idempotency-key", "payreq-1")
        .json(json!({ "pin": "2222" }))
        .await;
    pay_res.assert_ok().assert_json_path("payment_request.status", "paid");

    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 2_000);
    // 2000 + 50 bps fee (10) = 2010 debited from Bob -> 50000 - 2010 = 47990
    assert_eq!(get_user_main_wallet(bob.id, "USD").await?.balance_minor, 47_990);
    assert!(reconciliation::reconcile_all().await?.is_healthy);

    broadcasts.assert_broadcasted::<UserNotificationCreated>();

    // Bob blocks Alice -> chatting fails
    app.post(format!("/api/v1/friends/{}/block", alice.id))
        .token(&bob_token)
        .await
        .assert_ok();

    app.post(format!("/api/v1/conversations/{conv_id}/messages"))
        .token(&alice_token)
        .json(json!({ "body": "Hello?" }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn payment_request_decline_cancel_and_frozen_payer_block_work(app: Application) -> laravel::Result<()> {
    seed_permissions_and_default_roles().await?;

    let super_admin = User::factory().super_admin().create().await?;
    let alice = create!(User::factory() {
        username: "alice_pr2",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;
    let bob = create!(User::factory() {
        username: "bob_pr2",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;

    let req_res = app
        .post("/api/v1/friends/requests")
        .acting_as(&alice)
        .json(json!({ "identifier": "@bob_pr2" }))
        .await;
    req_res.assert_created();
    let f_id = req_res.json()["friendship"]["id"].as_i64().unwrap();

    let acc_res = app
        .post(format!("/api/v1/friends/requests/{f_id}/accept"))
        .acting_as(&bob)
        .await;
    acc_res.assert_ok();
    let conv_id = acc_res.json()["conversation"]["id"].as_i64().unwrap();

    // First request -> Bob declines
    let pr1 = app
        .post(format!("/api/v1/conversations/{conv_id}/payment-requests"))
        .acting_as(&alice)
        .json(json!({ "amount_minor": 1_000 }))
        .await;
    let pr1_id = pr1.json()["payment_request"]["id"].as_i64().unwrap();

    app.post(format!("/api/v1/payment-requests/{pr1_id}/decline"))
        .acting_as(&bob)
        .await
        .assert_ok()
        .assert_json_path("payment_request.status", "declined");

    // Second request -> Alice cancels
    let pr2 = app
        .post(format!("/api/v1/conversations/{conv_id}/payment-requests"))
        .acting_as(&alice)
        .json(json!({ "amount_minor": 1_000 }))
        .await;
    let pr2_id = pr2.json()["payment_request"]["id"].as_i64().unwrap();

    app.post(format!("/api/v1/payment-requests/{pr2_id}/cancel"))
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_json_path("payment_request.status", "cancelled");

    // Third request while Bob is frozen -> 423 account_frozen on pay
    let pr3 = app
        .post(format!("/api/v1/conversations/{conv_id}/payment-requests"))
        .acting_as(&alice)
        .json(json!({ "amount_minor": 1_000 }))
        .await;
    let pr3_id = pr3.json()["payment_request"]["id"].as_i64().unwrap();

    let bob_row = User::find_or_fail(bob.id).await?;
    wallet_ops::freeze_user(
        &super_admin,
        bob_row,
        "Freeze check".to_owned(),
        RequestContext {
            ip_address: None,
            user_agent: None,
        },
    )
    .await?;
    let frozen_bob = User::find_or_fail(bob.id).await?;

    app.post(format!("/api/v1/payment-requests/{pr3_id}/pay"))
        .acting_as(&frozen_bob)
        .header("idempotency-key", "frozen-pay")
        .json(json!({ "pin": "1234" }))
        .await
        .assert_status(423)
        .assert_json_path("error", "account_frozen");

    Ok(())
}
