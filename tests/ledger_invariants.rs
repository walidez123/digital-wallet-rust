use app::models::User;
use app::modules::ledger::engine::{
    self, PostTransactionRequest, PostingLeg, get_system_account, get_user_main_wallet, provision_user_core_accounts,
};
use app::modules::ledger::fx;
use app::modules::ledger::models::{
    AccountType, EntryDirection, LedgerAccount, LedgerEntry, LedgerTransaction, LedgerTransactionKind,
};
use app::modules::ledger::reconciliation;
use app::shared::DomainError;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn balanced_deposit_and_transfer_reconcile_cleanly(_app: Application) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let bob = User::factory().create().await?;

    let (alice_wallet, _) = provision_user_core_accounts(alice.id, "USD").await?;
    let (bob_wallet, _) = provision_user_core_accounts(bob.id, "USD").await?;
    let deposit_clearing = get_system_account(AccountType::SystemDepositClearing, "USD").await?;
    let fee_revenue = get_system_account(AccountType::SystemFeeRevenue, "USD").await?;

    engine::post_transaction(PostTransactionRequest {
        idempotency_key: "dep-alice-1000".to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: Some("deposit".to_owned()),
        reference_id: Some(1),
        description: Some("Initial deposit".to_owned()),
        metadata_json: None,
        created_by_user_id: Some(alice.id),
        legs: vec![
            PostingLeg {
                account_id: deposit_clearing.id,
                direction: EntryDirection::Debit,
                amount_minor: 10_000,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: alice_wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 10_000,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;

    engine::post_transaction(PostTransactionRequest {
        idempotency_key: "p2p-alice-bob-2500".to_owned(),
        kind: LedgerTransactionKind::P2pTransfer,
        reference_type: Some("transfer".to_owned()),
        reference_id: Some(1),
        description: Some("Transfer to Bob".to_owned()),
        metadata_json: None,
        created_by_user_id: Some(alice.id),
        legs: vec![
            PostingLeg {
                account_id: alice_wallet.id,
                direction: EntryDirection::Debit,
                amount_minor: 2_550,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: bob_wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 2_500,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: fee_revenue.id,
                direction: EntryDirection::Credit,
                amount_minor: 50,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;

    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 7_450);
    assert_eq!(get_user_main_wallet(bob.id, "USD").await?.balance_minor, 2_500);
    assert_eq!(
        get_system_account(AccountType::SystemFeeRevenue, "USD")
            .await?
            .balance_minor,
        50
    );

    let report = reconciliation::reconcile_all().await?;
    assert!(report.is_healthy);
    assert!(report.unbalanced_transactions.is_empty());
    assert!(report.account_mismatches.is_empty());
    assert!(report.currency_imbalances.is_empty());

    Ok(())
}

#[laravel::test]
async fn database_trigger_rejects_unbalanced_ledger_entries_at_commit(_app: Application) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let (alice_wallet, _) = provision_user_core_accounts(alice.id, "USD").await?;
    let deposit_clearing = get_system_account(AccountType::SystemDepositClearing, "USD").await?;

    let tx_res = db::transaction(async |_| {
        let tx_row = create!(LedgerTransaction {
            idempotency_key: "raw-unbalanced-1",
            kind: LedgerTransactionKind::Deposit,
            reference_type: None,
            reference_id: None,
            description: None,
            metadata_json: None,
            created_by_user_id: None,
        })
        .await?;

        create!(LedgerEntry {
            ledger_transaction_id: tx_row.id,
            ledger_account_id: deposit_clearing.id,
            direction: EntryDirection::Debit,
            amount_minor: 1_000,
            currency: "USD",
            balance_after_minor: 1_000,
        })
        .await?;

        create!(LedgerEntry {
            ledger_transaction_id: tx_row.id,
            ledger_account_id: alice_wallet.id,
            direction: EntryDirection::Credit,
            amount_minor: 900,
            currency: "USD",
            balance_after_minor: 900,
        })
        .await?;

        // Force deferred constraint triggers immediately inside the test savepoint.
        db::query!("SET CONSTRAINTS trg_ledger_tx_balanced IMMEDIATE")
            .statement()
            .await?;

        Ok(())
    })
    .await;

    assert!(
        tx_res.is_err(),
        "PostgreSQL deferred trigger must reject unbalanced entries at commit"
    );

    Ok(())
}

#[laravel::test]
async fn negative_user_balance_is_rejected_by_engine_and_db_check(_app: Application) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let bob = User::factory().create().await?;
    let (alice_wallet, _) = provision_user_core_accounts(alice.id, "USD").await?;
    let (bob_wallet, _) = provision_user_core_accounts(bob.id, "USD").await?;

    let err = engine::post_transaction(PostTransactionRequest {
        idempotency_key: "overdraw-attempt".to_owned(),
        kind: LedgerTransactionKind::P2pTransfer,
        reference_type: None,
        reference_id: None,
        description: None,
        metadata_json: None,
        created_by_user_id: Some(alice.id),
        legs: vec![
            PostingLeg {
                account_id: alice_wallet.id,
                direction: EntryDirection::Debit,
                amount_minor: 500,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: bob_wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 500,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await
    .expect_err("overdraw should fail");

    assert!(matches!(
        err.downcast_ref::<DomainError>(),
        Some(DomainError::InsufficientFunds)
    ));

    let wallet_id = alice_wallet.id;
    let check_res = db::query!("UPDATE ledger_accounts SET balance_minor = -1 WHERE id = {wallet_id}")
        .statement()
        .await;
    assert!(
        check_res.is_err(),
        "Database CHECK constraint must prevent negative user wallet balance"
    );

    Ok(())
}

#[laravel::test]
async fn ledger_transactions_and_entries_are_immutable(_app: Application) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let (alice_wallet, _) = provision_user_core_accounts(alice.id, "USD").await?;
    let deposit_clearing = get_system_account(AccountType::SystemDepositClearing, "USD").await?;

    let tx_row = engine::post_transaction(PostTransactionRequest {
        idempotency_key: "immutable-check-1".to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: None,
        reference_id: None,
        description: Some("Original".to_owned()),
        metadata_json: None,
        created_by_user_id: Some(alice.id),
        legs: vec![
            PostingLeg {
                account_id: deposit_clearing.id,
                direction: EntryDirection::Debit,
                amount_minor: 2_000,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: alice_wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 2_000,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;

    let tx_id = tx_row.id;

    assert!(
        db::query!("UPDATE ledger_transactions SET description = 'Tampered' WHERE id = {tx_id}")
            .statement()
            .await
            .is_err()
    );
    assert!(
        db::query!("DELETE FROM ledger_transactions WHERE id = {tx_id}")
            .statement()
            .await
            .is_err()
    );
    assert!(
        db::query!("UPDATE ledger_entries SET amount_minor = 1 WHERE ledger_transaction_id = {tx_id}")
            .statement()
            .await
            .is_err()
    );
    assert!(
        db::query!("DELETE FROM ledger_entries WHERE ledger_transaction_id = {tx_id}")
            .statement()
            .await
            .is_err()
    );

    Ok(())
}

#[laravel::test]
async fn idempotency_key_deduplicates_matching_and_rejects_mismatched_ops(_app: Application) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let (alice_wallet, _) = provision_user_core_accounts(alice.id, "USD").await?;
    let deposit_clearing = get_system_account(AccountType::SystemDepositClearing, "USD").await?;

    let req = PostTransactionRequest {
        idempotency_key: "idem-dep-42".to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: Some("bank_deposit".to_owned()),
        reference_id: Some(42),
        description: None,
        metadata_json: None,
        created_by_user_id: Some(alice.id),
        legs: vec![
            PostingLeg {
                account_id: deposit_clearing.id,
                direction: EntryDirection::Debit,
                amount_minor: 5_000,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: alice_wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 5_000,
                currency: "USD".to_owned(),
            },
        ],
    };

    let first = engine::post_transaction(req.clone()).await?;
    let second = engine::post_transaction(req).await?;
    assert_eq!(first.id, second.id);
    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 5_000);

    let conflict_err = engine::post_transaction(PostTransactionRequest {
        idempotency_key: "idem-dep-42".to_owned(),
        kind: LedgerTransactionKind::P2pTransfer,
        reference_type: Some("transfer".to_owned()),
        reference_id: Some(99),
        description: None,
        metadata_json: None,
        created_by_user_id: Some(alice.id),
        legs: vec![
            PostingLeg {
                account_id: deposit_clearing.id,
                direction: EntryDirection::Debit,
                amount_minor: 1_000,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: alice_wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 1_000,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await
    .expect_err("reusing idempotency key for different operation must fail");

    assert!(matches!(
        conflict_err.downcast_ref::<DomainError>(),
        Some(DomainError::DuplicateRequest)
    ));

    Ok(())
}

#[laravel::test]
async fn cross_currency_six_leg_posting_balances_per_currency(_app: Application) -> laravel::Result<()> {
    let sender = User::factory().create().await?;
    let recipient = User::factory().create().await?;

    let (sender_usd, _) = provision_user_core_accounts(sender.id, "USD").await?;
    let (recipient_egp, _) = provision_user_core_accounts(recipient.id, "EGP").await?;

    let deposit_usd = get_system_account(AccountType::SystemDepositClearing, "USD").await?;
    let fee_usd = get_system_account(AccountType::SystemFeeRevenue, "USD").await?;
    let fx_clear_usd = get_system_account(AccountType::SystemFxClearing, "USD").await?;
    let fx_clear_egp = get_system_account(AccountType::SystemFxClearing, "EGP").await?;
    let fx_spread_egp = get_system_account(AccountType::SystemFxSpread, "EGP").await?;

    // Fund sender with $50.00 USD
    engine::post_transaction(PostTransactionRequest {
        idempotency_key: "fx-seed-usd".to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: None,
        reference_id: None,
        description: None,
        metadata_json: None,
        created_by_user_id: Some(sender.id),
        legs: vec![
            PostingLeg {
                account_id: deposit_usd.id,
                direction: EntryDirection::Debit,
                amount_minor: 5_000,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: sender_usd.id,
                direction: EntryDirection::Credit,
                amount_minor: 5_000,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;

    let quote = fx::quote_conversion("USD", "EGP", 1_000).await?;
    let p2p_fee_usd = 5; // 50 bps of 1000 minor = 5 cents

    engine::post_transaction(PostTransactionRequest {
        idempotency_key: "fx-p2p-1".to_owned(),
        kind: LedgerTransactionKind::P2pCrossCurrencyTransfer,
        reference_type: Some("p2p".to_owned()),
        reference_id: Some(1),
        description: Some("Cross-currency USD->EGP transfer".to_owned()),
        metadata_json: None,
        created_by_user_id: Some(sender.id),
        legs: vec![
            PostingLeg {
                account_id: sender_usd.id,
                direction: EntryDirection::Debit,
                amount_minor: quote.from_amount_minor + p2p_fee_usd,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: fee_usd.id,
                direction: EntryDirection::Credit,
                amount_minor: p2p_fee_usd,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: fx_clear_usd.id,
                direction: EntryDirection::Credit,
                amount_minor: quote.from_amount_minor,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: fx_clear_egp.id,
                direction: EntryDirection::Debit,
                amount_minor: quote.gross_converted_minor,
                currency: "EGP".to_owned(),
            },
            PostingLeg {
                account_id: recipient_egp.id,
                direction: EntryDirection::Credit,
                amount_minor: quote.to_amount_minor,
                currency: "EGP".to_owned(),
            },
            PostingLeg {
                account_id: fx_spread_egp.id,
                direction: EntryDirection::Credit,
                amount_minor: quote.spread_minor,
                currency: "EGP".to_owned(),
            },
        ],
    })
    .await?;

    assert_eq!(
        get_user_main_wallet(recipient.id, "EGP").await?.balance_minor,
        quote.to_amount_minor
    );
    assert_eq!(
        get_system_account(AccountType::SystemFxSpread, "EGP")
            .await?
            .balance_minor,
        quote.spread_minor
    );

    let report = reconciliation::reconcile_all().await?;
    assert!(report.is_healthy);

    Ok(())
}

#[laravel::test]
async fn concurrent_bidirectional_transfers_never_deadlock_or_corrupt_balances(
    _app: Application,
) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let bob = User::factory().create().await?;

    let (alice_wallet, _) = provision_user_core_accounts(alice.id, "USD").await?;
    let (bob_wallet, _) = provision_user_core_accounts(bob.id, "USD").await?;
    let deposit_clearing = get_system_account(AccountType::SystemDepositClearing, "USD").await?;

    engine::post_transaction(PostTransactionRequest {
        idempotency_key: "stress-seed-alice".to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: None,
        reference_id: None,
        description: None,
        metadata_json: None,
        created_by_user_id: Some(alice.id),
        legs: vec![
            PostingLeg {
                account_id: deposit_clearing.id,
                direction: EntryDirection::Debit,
                amount_minor: 50_000,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: alice_wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 50_000,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;

    engine::post_transaction(PostTransactionRequest {
        idempotency_key: "stress-seed-bob".to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: None,
        reference_id: None,
        description: None,
        metadata_json: None,
        created_by_user_id: Some(bob.id),
        legs: vec![
            PostingLeg {
                account_id: deposit_clearing.id,
                direction: EntryDirection::Debit,
                amount_minor: 50_000,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: bob_wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 50_000,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;

    let mut handles = Vec::with_capacity(10);
    for i in 0..10 {
        let (from_id, to_id) = if i % 2 == 0 {
            (alice_wallet.id, bob_wallet.id)
        } else {
            (bob_wallet.id, alice_wallet.id)
        };
        let key = format!("stress-tx-{i}");
        handles.push(laravel::task::spawn(async move {
            engine::post_transaction(PostTransactionRequest {
                idempotency_key: key,
                kind: LedgerTransactionKind::P2pTransfer,
                reference_type: None,
                reference_id: None,
                description: None,
                metadata_json: None,
                created_by_user_id: None,
                legs: vec![
                    PostingLeg {
                        account_id: from_id,
                        direction: EntryDirection::Debit,
                        amount_minor: 500,
                        currency: "USD".to_owned(),
                    },
                    PostingLeg {
                        account_id: to_id,
                        direction: EntryDirection::Credit,
                        amount_minor: 500,
                        currency: "USD".to_owned(),
                    },
                ],
            })
            .await
        }));
    }

    for handle in handles {
        handle.await.expect("task should not panic")?;
    }

    let a_bal = LedgerAccount::find_or_fail(alice_wallet.id).await?.balance_minor;
    let b_bal = LedgerAccount::find_or_fail(bob_wallet.id).await?.balance_minor;
    assert_eq!(a_bal, 50_000);
    assert_eq!(b_bal, 50_000);

    let report = reconciliation::reconcile_all().await?;
    assert!(report.is_healthy);

    Ok(())
}

#[laravel::test]
async fn account_deactivation_is_blocked_while_user_has_positive_balance(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "Password123!" }).await?;
    let (wallet, _) = provision_user_core_accounts(user.id, "USD").await?;
    let deposit_clearing = get_system_account(AccountType::SystemDepositClearing, "USD").await?;

    let login = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": user.email, "password": "Password123!" }))
        .await;
    let token = login.json()["token"].as_str().unwrap().to_owned();

    engine::post_transaction(PostTransactionRequest {
        idempotency_key: "deact-seed-1".to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: None,
        reference_id: None,
        description: None,
        metadata_json: None,
        created_by_user_id: Some(user.id),
        legs: vec![
            PostingLeg {
                account_id: deposit_clearing.id,
                direction: EntryDirection::Debit,
                amount_minor: 1_500,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: wallet.id,
                direction: EntryDirection::Credit,
                amount_minor: 1_500,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;

    app.post("/api/v1/me/deactivate")
        .token(&token)
        .json(json!({ "password": "Password123!" }))
        .await
        .assert_status(422)
        .assert_json_path("error", "deactivation_blocked");

    // Return balance to zero via admin clearing reversal test leg
    engine::post_transaction(PostTransactionRequest {
        idempotency_key: "deact-zero-1".to_owned(),
        kind: LedgerTransactionKind::AdminAdjustment,
        reference_type: None,
        reference_id: None,
        description: None,
        metadata_json: None,
        created_by_user_id: Some(user.id),
        legs: vec![
            PostingLeg {
                account_id: wallet.id,
                direction: EntryDirection::Debit,
                amount_minor: 1_500,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: deposit_clearing.id,
                direction: EntryDirection::Credit,
                amount_minor: 1_500,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;

    app.post("/api/v1/me/deactivate")
        .token(&token)
        .json(json!({ "password": "Password123!" }))
        .await
        .assert_ok();

    Ok(())
}
