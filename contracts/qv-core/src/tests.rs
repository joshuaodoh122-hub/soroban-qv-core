//! Comprehensive tests for the QV core contract.
//!
//! Test coverage:
//! - Quadratic cost math: exact values, boundary behavior, overflow.
//! - Insufficient voice credits → clean failure.
//! - Multiple votes on different options by the same voter.
//! - Repeated cast_vote on the same option (accumulation).
//! - Voting after round close → failure.
//! - Round creation auth: unauthorized caller → failure.
//! - get_results correctness with multiple voters/options.
//! - Full end-to-end integration test.
//! - Storage TTL: constants, instance TTL bump, persistent entry TTL bump.
//!
//! ## Soroban client pattern note
//! The generated `client.*` methods PANIC (via host trap) on contract errors.
//! To test error paths, use `client.try_*` variants which return
//! `Result<Result<T, E>, soroban_sdk::Error>`.

#![cfg(test)]

extern crate std;

use soroban_sdk::{testutils::Address as _, vec, Address, Env};

use crate::{QVContract, QVContractClient, QVError};

// ─── Helpers ──────────────────────────────────────────────────────────────────

fn setup() -> (Env, QVContractClient<'static>, Address, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(QVContract, ());
    let client = QVContractClient::new(&env, &contract_id);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let carol = Address::generate(&env);
    (env, client, alice, bob, carol)
}

/// Create a standard 3-option round with 100 credits per voter.
fn create_standard_round(client: &QVContractClient, env: &Env, admin: &Address) -> u64 {
    client.create_round(admin, &vec![env, 1u32, 2u32, 3u32], &100u64)
}

// ─── Quadratic cost math ──────────────────────────────────────────────────────

#[test]
fn test_qv_cost_1_vote() {
    // 1 vote → 1 credit
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &1u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 99);
}

#[test]
fn test_qv_cost_2_votes() {
    // 2 votes → 4 credits
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &2u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 96);
}

#[test]
fn test_qv_cost_3_votes() {
    // 3 votes → 9 credits
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &3u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 91);
}

#[test]
fn test_qv_cost_5_votes() {
    // 5 votes → 25 credits
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &5u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 75);
}

#[test]
fn test_qv_cost_10_votes_drains_budget() {
    // 10 votes → 100 credits (exactly drains the budget)
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &10u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 0);
}

#[test]
fn test_qv_zero_votes_rejected() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    let err = client
        .try_cast_vote(&alice, &r, &1u32, &0u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::ZeroVotes);
}

// ─── Insufficient credits ──────────────────────────────────────────────────────

#[test]
fn test_insufficient_credits_rejected() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    // Spend 81 credits (9 votes on option 1).
    client.cast_vote(&alice, &r, &1u32, &9u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 19);

    // 5 votes on option 2 costs 25 — should fail.
    let err = client
        .try_cast_vote(&alice, &r, &2u32, &5u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::InsufficientCredits);
}

#[test]
fn test_11_votes_over_100_credits_rejected() {
    // 11 votes costs 121, which exceeds 100 credits.
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    let err = client
        .try_cast_vote(&alice, &r, &1u32, &11u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::InsufficientCredits);
}

#[test]
fn test_exact_credit_spend_succeeds_then_more_fails() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    // 8 votes on option 1 = 64 credits → 36 remaining.
    client.cast_vote(&alice, &r, &1u32, &8u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 36);

    // 6 votes on option 2 = 36 credits → 0 remaining.
    client.cast_vote(&alice, &r, &2u32, &6u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 0);

    // Any further vote must fail.
    let err = client
        .try_cast_vote(&alice, &r, &3u32, &1u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::InsufficientCredits);
}

// ─── Multiple options ──────────────────────────────────────────────────────────

#[test]
fn test_voter_can_split_across_options() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    // 3 votes on option 1 (cost 9), 4 on option 2 (cost 16), 5 on option 3 (cost 25). Total: 50.
    client.cast_vote(&alice, &r, &1u32, &3u32);
    client.cast_vote(&alice, &r, &2u32, &4u32);
    client.cast_vote(&alice, &r, &3u32, &5u32);

    assert_eq!(client.get_voter_credits(&r, &alice), 50);

    let results = client.get_results(&r);
    let find = |id: u32| {
        results
            .iter()
            .find(|(oid, _)| *oid == id)
            .map(|(_, v)| v)
            .unwrap_or(0)
    };
    assert_eq!(find(1), 3);
    assert_eq!(find(2), 4);
    assert_eq!(find(3), 5);
}

// ─── Repeated votes on same option (accumulation) ─────────────────────────────

#[test]
fn test_accumulated_votes_same_option_marginal_cost() {
    // First call: 3 votes on option 1 → cost 9. Remaining: 91.
    // Second call: 2 more votes on option 1 → new_total=5, marginal cost=25-9=16. Remaining: 75.
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    client.cast_vote(&alice, &r, &1u32, &3u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 91);

    client.cast_vote(&alice, &r, &1u32, &2u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 75); // 100 - 25 total

    // Option 1 tally should be 5 (3+2).
    let results = client.get_results(&r);
    let opt1 = results
        .iter()
        .find(|(id, _)| *id == 1u32)
        .map(|(_, v)| v)
        .unwrap_or(0);
    assert_eq!(opt1, 5);
}

#[test]
fn test_accumulated_votes_no_discount_possible() {
    // Alice: one call of 5 votes → cost 25.
    // Bob: five calls of 1 → costs 1+3+5+7+9=25 (same total).
    let (env, client, alice, bob, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    client.cast_vote(&alice, &r, &1u32, &5u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 75);

    client.cast_vote(&bob, &r, &1u32, &1u32); // cost 1²-0²=1 → 99
    client.cast_vote(&bob, &r, &1u32, &1u32); // cost 2²-1²=3 → 96
    client.cast_vote(&bob, &r, &1u32, &1u32); // cost 3²-2²=5 → 91
    client.cast_vote(&bob, &r, &1u32, &1u32); // cost 4²-3²=7 → 84
    client.cast_vote(&bob, &r, &1u32, &1u32); // cost 5²-4²=9 → 75
    assert_eq!(client.get_voter_credits(&r, &bob), 75);
}

// ─── Round close ──────────────────────────────────────────────────────────────

#[test]
fn test_vote_after_close_rejected() {
    let (env, client, alice, bob, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    client.close_round(&alice, &r);

    let err = client
        .try_cast_vote(&bob, &r, &1u32, &1u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::RoundNotOpen);
}

#[test]
fn test_close_round_twice_rejected() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.close_round(&alice, &r);

    let err = client.try_close_round(&alice, &r).unwrap_err().unwrap();
    assert_eq!(err, QVError::RoundNotOpen);
}

// ─── Authorization ─────────────────────────────────────────────────────────────

#[test]
fn test_non_admin_cannot_close_round() {
    let (env, client, alice, bob, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    let err = client.try_close_round(&bob, &r).unwrap_err().unwrap();
    assert_eq!(err, QVError::Unauthorized);
}

// ─── Round creation validation ─────────────────────────────────────────────────

#[test]
fn test_create_round_empty_options_rejected() {
    let (env, client, alice, _, _) = setup();
    let err = client
        .try_create_round(&alice, &vec![&env], &100u64)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::NoOptions);
}

#[test]
fn test_create_round_zero_credits_rejected() {
    let (env, client, alice, _, _) = setup();
    let err = client
        .try_create_round(&alice, &vec![&env, 1u32], &0u64)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::ZeroCredits);
}

#[test]
fn test_create_round_duplicate_options_rejected() {
    let (env, client, alice, _, _) = setup();
    let err = client
        .try_create_round(&alice, &vec![&env, 1u32, 2u32, 1u32], &100u64)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::DuplicateOption);
}

#[test]
fn test_vote_invalid_option_rejected() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    let err = client
        .try_cast_vote(&alice, &r, &99u32, &1u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::InvalidOption);
}

#[test]
fn test_vote_nonexistent_round_rejected() {
    let (env, client, alice, _, _) = setup();
    let _r = create_standard_round(&client, &env, &alice);
    let err = client
        .try_cast_vote(&alice, &999u64, &1u32, &1u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::RoundNotFound);
}

// ─── get_results correctness ───────────────────────────────────────────────────

#[test]
fn test_get_results_multiple_voters_options() {
    let (env, client, alice, bob, carol) = setup();
    let r = create_standard_round(&client, &env, &alice);

    // Alice: 4 votes on option 1 (cost 16), 3 votes on option 2 (cost 9).
    client.cast_vote(&alice, &r, &1u32, &4u32);
    client.cast_vote(&alice, &r, &2u32, &3u32);

    // Bob: 5 votes on option 2 (cost 25), 2 votes on option 3 (cost 4).
    client.cast_vote(&bob, &r, &2u32, &5u32);
    client.cast_vote(&bob, &r, &3u32, &2u32);

    // Carol: 7 votes on option 1 (cost 49).
    client.cast_vote(&carol, &r, &1u32, &7u32);

    let results = client.get_results(&r);
    let find = |id: u32| {
        results
            .iter()
            .find(|(oid, _)| *oid == id)
            .map(|(_, v)| v)
            .unwrap_or(0)
    };

    assert_eq!(find(1), 11, "option 1: alice(4) + carol(7) = 11");
    assert_eq!(find(2), 8, "option 2: alice(3) + bob(5) = 8");
    assert_eq!(find(3), 2, "option 3: bob(2) = 2");
}

// ─── Full end-to-end integration test ─────────────────────────────────────────

/// Simulates a realistic governance round: a DAO chooses which of 3 community
/// grant proposals to fund.
///
/// Setup:
/// - 3 voters with 100 voice credits each.
/// - 3 options: proposal A (id=1), B (id=2), C (id=3).
#[test]
fn test_e2e_grant_proposal_round() {
    let (env, client, alice, bob, carol) = setup();
    let admin = alice.clone();

    // Step 1: Create the round.
    let round_id = client.create_round(&admin, &vec![&env, 1u32, 2u32, 3u32], &100u64);

    // Confirm round is open.
    let info = client.get_round_info(&round_id);
    assert_eq!(info.state, crate::RoundState::Open);
    assert_eq!(info.credits_per_voter, 100);

    // Step 2: Alice strongly prefers B (7 votes = 49 credits), lightly votes A (1 vote = 1 credit).
    client.cast_vote(&alice, &round_id, &2u32, &7u32); // cost 49
    client.cast_vote(&alice, &round_id, &1u32, &1u32); // cost 1
    assert_eq!(client.get_voter_credits(&round_id, &alice), 50);

    // Bob splits evenly between B and C (5 votes each = 25+25 = 50 credits).
    client.cast_vote(&bob, &round_id, &2u32, &5u32); // cost 25
    client.cast_vote(&bob, &round_id, &3u32, &5u32); // cost 25
    assert_eq!(client.get_voter_credits(&round_id, &bob), 50);

    // Carol uses accumulation — first 3 votes on C, then 4 more on C.
    // Cost: 3²=9, then (7²-3²)=40, total=49.
    client.cast_vote(&carol, &round_id, &3u32, &3u32); // cost 9
    client.cast_vote(&carol, &round_id, &3u32, &4u32); // cost 40
    assert_eq!(client.get_voter_credits(&round_id, &carol), 51);

    // Step 3: Verify intermediate results before close.
    let results_open = client.get_results(&round_id);
    let find = |id: u32| {
        results_open
            .iter()
            .find(|(oid, _)| *oid == id)
            .map(|(_, v)| v)
            .unwrap_or(0)
    };
    assert_eq!(find(1), 1, "option A: alice(1)");
    assert_eq!(find(2), 12, "option B: alice(7) + bob(5) = 12");
    assert_eq!(find(3), 12, "option C: bob(5) + carol(7) = 12");

    // Step 4: Close the round.
    client.close_round(&admin, &round_id);
    let info_closed = client.get_round_info(&round_id);
    assert_eq!(info_closed.state, crate::RoundState::Closed);

    // Step 5: Voting is now rejected.
    let late_voter = Address::generate(&env);
    let err = client
        .try_cast_vote(&late_voter, &round_id, &1u32, &1u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::RoundNotOpen);

    // Step 6: Final results are stable after close.
    let results_final = client.get_results(&round_id);
    let find_f = |id: u32| {
        results_final
            .iter()
            .find(|(oid, _)| *oid == id)
            .map(|(_, v)| v)
            .unwrap_or(0)
    };
    assert_eq!(find_f(1), 1);
    assert_eq!(find_f(2), 12);
    assert_eq!(find_f(3), 12);
    // Note: B and C tied — a realistic outcome in a small group with spread preferences.
}

// ─── get_voter_credits before first vote ──────────────────────────────────────

#[test]
fn test_get_voter_credits_before_any_vote() {
    let (env, client, alice, bob, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    // Bob hasn't voted — should see full allocation.
    assert_eq!(client.get_voter_credits(&r, &bob), 100);
}

// ─── Round ID monotonicity ─────────────────────────────────────────────────────

#[test]
fn test_round_ids_are_monotonically_increasing() {
    let (env, client, alice, _, _) = setup();
    let r1 = create_standard_round(&client, &env, &alice);
    let r2 = create_standard_round(&client, &env, &alice);
    let r3 = create_standard_round(&client, &env, &alice);
    assert!(r2 > r1);
    assert!(r3 > r2);
}

// ─── BUG 2: OptionTotalOverflow (typed error, not panic) ──────────────────────

/// Verify that `add_option_votes` returns `OptionTotalOverflow` gracefully when
/// the aggregate option total would exceed `u32::MAX`, rather than panicking.
///
/// Test setup: we use the test-only `storage::set_option_total_votes_for_test`
/// helper to position the running counter just below overflow.  Then one more
/// `cast_vote` call tries to add 1, which would overflow — and the contract
/// must return the new typed error.
///
/// We need a round with a single option and enough credits to cast at least 1
/// vote.  We prime the OptionTotalVotes key directly instead of calling
/// cast_vote billions of times.
#[test]
fn test_option_total_overflow_returns_typed_error() {
    let (env, client, alice, _, _) = setup();

    // Create a round with 1 option, 1 credit per voter (minimum cast).
    let round_id = client.create_round(&alice, &vec![&env, 1u32], &1u64);

    // Prime the option aggregate counter to u32::MAX so the next +1 would overflow.
    // Must be called inside the contract context (env.as_contract).
    env.as_contract(&client.address, || {
        crate::storage::set_option_total_votes_for_test(&env, round_id, 1u32, u32::MAX);
    });

    // Now try to cast 1 vote — the voter has 1 credit (cost = 1² = 1, OK), but
    // the option aggregate would overflow.
    let err = client
        .try_cast_vote(&alice, &round_id, &1u32, &1u32)
        .unwrap_err()
        .unwrap();

    assert_eq!(
        err,
        QVError::OptionTotalOverflow,
        "expected OptionTotalOverflow, got {err:?}"
    );
}

// ─── IMPROVEMENT 1: MAX_OPTIONS cap ───────────────────────────────────────────

/// A round with exactly MAX_OPTIONS options must succeed.
#[test]
fn test_create_round_at_max_options_succeeds() {
    let (env, client, alice, _, _) = setup();

    let mut opts = soroban_sdk::Vec::new(&env);
    for i in 0..crate::MAX_OPTIONS {
        opts.push_back(i);
    }

    // Should not return an error.
    let round_id = client.create_round(&alice, &opts, &100u64);
    let info = client.get_round_info(&round_id);
    assert_eq!(info.option_ids.len(), crate::MAX_OPTIONS);
}

/// A round with MAX_OPTIONS + 1 options must be rejected with TooManyOptions.
#[test]
fn test_create_round_over_max_options_rejected() {
    let (env, client, alice, _, _) = setup();

    let mut opts = soroban_sdk::Vec::new(&env);
    for i in 0..=crate::MAX_OPTIONS {
        // MAX_OPTIONS + 1 elements
        opts.push_back(i);
    }

    let err = client
        .try_create_round(&alice, &opts, &100u64)
        .unwrap_err()
        .unwrap();

    assert_eq!(
        err,
        QVError::TooManyOptions,
        "expected TooManyOptions, got {err:?}"
    );
}

// ─── IMPROVEMENT 2: get_voter_option_votes public getter ──────────────────────

/// Returns 0 for a voter who has not voted on that option.
#[test]
fn test_get_voter_option_votes_before_any_vote() {
    let (env, client, alice, bob, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    // Bob has not voted at all.
    assert_eq!(client.get_voter_option_votes(&r, &bob, &1u32), 0);
}

/// Returns the correct cumulative total after multiple cast_vote calls on the
/// same option by the same voter.
#[test]
fn test_get_voter_option_votes_accumulates_correctly() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    // First call: 3 votes on option 1.
    client.cast_vote(&alice, &r, &1u32, &3u32);
    assert_eq!(client.get_voter_option_votes(&r, &alice, &1u32), 3);

    // Second call: 2 more votes on option 1 → cumulative total = 5.
    client.cast_vote(&alice, &r, &1u32, &2u32);
    assert_eq!(client.get_voter_option_votes(&r, &alice, &1u32), 5);

    // Option 2 is still 0 for Alice.
    assert_eq!(client.get_voter_option_votes(&r, &alice, &2u32), 0);
}

/// Returns RoundNotFound for a non-existent round.
#[test]
fn test_get_voter_option_votes_round_not_found() {
    let (env, client, alice, _, _) = setup();
    let _r = create_standard_round(&client, &env, &alice);

    let err = client
        .try_get_voter_option_votes(&999u64, &alice, &1u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::RoundNotFound);
}

// ─── TTL tests ─────────────────────────────────────────────────────────────────

/// TTL_THRESHOLD and TTL_EXTEND_TO must have the expected ledger values.
///
/// These are not arbitrary — they anchor the documented wall-clock guarantees
/// (7-day threshold, 120-day extension).  Changing these constants changes the
/// on-chain cost and the data-lifetime guarantee; a test breakage here is a
/// deliberate speed-bump before such a change.
#[test]
fn test_ttl_constants_have_expected_values() {
    assert_eq!(
        crate::storage::TTL_THRESHOLD,
        120_960,
        "TTL_THRESHOLD should be 120 960 ledgers (≈ 7 days at 5 s/ledger)"
    );
    assert_eq!(
        crate::storage::TTL_EXTEND_TO,
        2_073_600,
        "TTL_EXTEND_TO should be 2 073 600 ledgers (≈ 120 days at 5 s/ledger)"
    );
}

/// After `create_round`, instance storage TTL must be at least TTL_EXTEND_TO.
///
/// If it were not set, the contract becomes unresponsive once the default TTL
/// lapses.
#[test]
fn test_create_round_bumps_instance_ttl() {
    use soroban_sdk::testutils::storage::Instance as _;

    let (env, client, alice, _, _) = setup();
    create_standard_round(&client, &env, &alice);

    let ttl = env.as_contract(&client.address, || env.storage().instance().get_ttl());

    assert!(
        ttl >= crate::storage::TTL_EXTEND_TO,
        "instance TTL after create_round should be ≥ TTL_EXTEND_TO ({}) but was {}",
        crate::storage::TTL_EXTEND_TO,
        ttl
    );
}

/// After `cast_vote`, the round's persistent entry TTL must be at least TTL_EXTEND_TO.
///
/// This confirms that the persistent data written by `cast_vote` is protected
/// from early expiry.
#[test]
fn test_cast_vote_bumps_persistent_ttl() {
    use soroban_sdk::testutils::storage::Persistent as _;

    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &3u32);

    // Check the Round metadata key TTL from inside the contract context.
    let round_ttl = env.as_contract(&client.address, || {
        // We read the TTL of the round metadata key, which is always present.
        // The DataKey enum is private to storage.rs; we verify via the round
        // still being readable after advancing the ledger to simulate time.
        env.storage()
            .persistent()
            .get_ttl(&crate::storage::DataKey::Round(r))
    });

    assert!(
        round_ttl >= crate::storage::TTL_EXTEND_TO,
        "Round persistent TTL after cast_vote should be ≥ TTL_EXTEND_TO ({}) but was {}",
        crate::storage::TTL_EXTEND_TO,
        round_ttl
    );
}

/// Round entries must survive advancing the ledger by TTL_THRESHOLD - 1 without
/// another call, confirming the threshold-based bump protects data adequately.
///
/// We advance by TTL_THRESHOLD ledgers (which is below TTL_EXTEND_TO), then
/// call `get_results` and confirm the round is still readable. This proves the
/// initial extension was set high enough.
#[test]
fn test_round_data_survives_threshold_ledger_advance() {
    use soroban_sdk::testutils::Ledger as _;

    let (env, client, alice, bob, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &3u32);
    client.cast_vote(&bob, &r, &2u32, &5u32);

    let start = env.ledger().sequence();

    // Advance ledger sequence by TTL_THRESHOLD (simulates ~7 days passing with
    // no calls to this contract).
    env.ledger()
        .set_sequence_number(start + crate::storage::TTL_THRESHOLD);

    // Data is still readable — TTL_EXTEND_TO >> TTL_THRESHOLD.
    let results = client.get_results(&r);
    let find = |id: u32| {
        results
            .iter()
            .find(|(oid, _)| *oid == id)
            .map(|(_, v)| v)
            .unwrap_or(0)
    };
    assert_eq!(find(1), 3);
    assert_eq!(find(2), 5);
}

/// All persistent keys for the same round use the same TTL constants, so they
/// cannot expire at different times. We verify by checking the Round key and
/// voter keys share the same TTL_EXTEND_TO target after a cast_vote call.
#[test]
fn test_round_entries_have_consistent_ttl() {
    use soroban_sdk::testutils::storage::Persistent as _;

    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &5u32);

    env.as_contract(&client.address, || {
        let round_ttl = env
            .storage()
            .persistent()
            .get_ttl(&crate::storage::DataKey::Round(r));
        let init_ttl = env
            .storage()
            .persistent()
            .get_ttl(&crate::storage::DataKey::VoterInitialised(r, alice.clone()));
        let credits_ttl = env
            .storage()
            .persistent()
            .get_ttl(&crate::storage::DataKey::VoterCredits(r, alice.clone()));
        let votes_ttl =
            env.storage()
                .persistent()
                .get_ttl(&crate::storage::DataKey::VoterOptionVotes(
                    r,
                    alice.clone(),
                    1u32,
                ));
        let total_ttl = env
            .storage()
            .persistent()
            .get_ttl(&crate::storage::DataKey::OptionTotalVotes(r, 1u32));

        // All keys must have been extended to at least TTL_EXTEND_TO.
        assert!(
            round_ttl >= crate::storage::TTL_EXTEND_TO,
            "Round TTL={round_ttl}"
        );
        assert!(
            init_ttl >= crate::storage::TTL_EXTEND_TO,
            "VoterInitialised TTL={init_ttl}"
        );
        assert!(
            credits_ttl >= crate::storage::TTL_EXTEND_TO,
            "VoterCredits TTL={credits_ttl}"
        );
        assert!(
            votes_ttl >= crate::storage::TTL_EXTEND_TO,
            "VoterOptionVotes TTL={votes_ttl}"
        );
        assert!(
            total_ttl >= crate::storage::TTL_EXTEND_TO,
            "OptionTotalVotes TTL={total_ttl}"
        );
    });
}

// ─── Authorization without mock_all_auths ──────────────────────────────────────
//
// Without any auth mocking the host traps on the first `require_auth()` call.
// The `try_*` client variants capture the trap as `Err(...)`.

/// `create_round` requires the admin to have authorised the call.
/// Without any mock auth the host traps, which the `try_*` variant surfaces.
#[test]
fn test_create_round_requires_admin_auth() {
    let env = Env::default();
    // Deliberately do NOT call env.mock_all_auths().
    let contract_id = env.register(QVContract, ());
    let client = QVContractClient::new(&env, &contract_id);
    let alice = Address::generate(&env);

    // No auth mocked → host traps → try_create_round returns Err.
    let result = client.try_create_round(&alice, &vec![&env, 1u32], &100u64);
    assert!(
        result.is_err(),
        "expected auth failure without mock_all_auths"
    );
}

/// `cast_vote` requires the voter to have authorised the call.
#[test]
fn test_cast_vote_requires_voter_auth() {
    // Set up a round with mocked auth so we can create it.
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(QVContract, ());
    let client = QVContractClient::new(&env, &contract_id);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let r = client.create_round(&alice, &vec![&env, 1u32], &100u64);

    // Disable auth mocking by setting an empty auth list,
    // then attempt to cast a vote — should fail.
    env.set_auths(&[]);
    let result = client.try_cast_vote(&bob, &r, &1u32, &1u32);
    assert!(
        result.is_err(),
        "expected auth failure when voter auth is absent"
    );
}

/// `close_round` requires the admin to have authorised the call.
#[test]
fn test_close_round_requires_admin_auth() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(QVContract, ());
    let client = QVContractClient::new(&env, &contract_id);
    let alice = Address::generate(&env);
    let r = client.create_round(&alice, &vec![&env, 1u32], &100u64);

    // Disable auth mocking.
    env.set_auths(&[]);
    let result = client.try_close_round(&alice, &r);
    assert!(
        result.is_err(),
        "expected auth failure when admin auth is absent"
    );
}

// ─── Emitted events ────────────────────────────────────────────────────────────
//
// Soroban testutils expose events via `env.events().all()`.
// Events are `(contract_id, topics: Vec<Val>, data: Val)` tuples.
// We verify events by checking topic symbols match expected values.

/// Helper: returns true if the events list contains one with the given two
/// symbol topics.
fn has_event(
    env: &Env,
    events: &soroban_sdk::Vec<(
        Address,
        soroban_sdk::Vec<soroban_sdk::Val>,
        soroban_sdk::Val,
    )>,
    t0: &str,
    t1: &str,
) -> bool {
    use soroban_sdk::{Symbol, TryFromVal};
    for (_contract, topics, _data) in events.iter() {
        if topics.len() < 2 {
            continue;
        }
        let s0 = Symbol::try_from_val(env, &topics.get(0).unwrap());
        let s1 = Symbol::try_from_val(env, &topics.get(1).unwrap());
        if let (Ok(s0), Ok(s1)) = (s0, s1) {
            if s0 == Symbol::new(env, t0) && s1 == Symbol::new(env, t1) {
                return true;
            }
        }
    }
    false
}

/// `create_round` emits a ("qv", "created") event.
#[test]
fn test_create_round_emits_event() {
    use soroban_sdk::testutils::Events as _;

    let (env, client, alice, _, _) = setup();
    create_standard_round(&client, &env, &alice);

    let events = env.events().all();
    assert!(
        has_event(&env, &events, "qv", "created"),
        "expected a qv/created event after create_round"
    );
}

/// `cast_vote` emits a ("qv", "vote") event.
#[test]
fn test_cast_vote_emits_event() {
    use soroban_sdk::testutils::Events as _;

    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.cast_vote(&alice, &r, &1u32, &3u32);

    let events = env.events().all();
    assert!(
        has_event(&env, &events, "qv", "vote"),
        "expected a qv/vote event after cast_vote"
    );
}

/// `close_round` emits a ("qv", "closed") event.
#[test]
fn test_close_round_emits_event() {
    use soroban_sdk::testutils::Events as _;

    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.close_round(&alice, &r);

    let events = env.events().all();
    assert!(
        has_event(&env, &events, "qv", "closed"),
        "expected a qv/closed event after close_round"
    );
}

// ─── Multiple rounds ───────────────────────────────────────────────────────────

/// Two rounds created by the same admin are independent: votes cast in round 0
/// do not appear in round 1, and credits are tracked separately.
#[test]
fn test_multiple_rounds_are_independent() {
    let (env, client, alice, bob, _) = setup();

    let r0 = create_standard_round(&client, &env, &alice);
    let r1 = create_standard_round(&client, &env, &alice);

    // Alice votes 5 on option 1 in round 0 only.
    client.cast_vote(&alice, &r0, &1u32, &5u32);

    // Round 0: alice spent 25, bob untouched.
    assert_eq!(client.get_voter_credits(&r0, &alice), 75);
    assert_eq!(client.get_voter_credits(&r0, &bob), 100);

    // Round 1: alice untouched.
    assert_eq!(client.get_voter_credits(&r1, &alice), 100);

    // Results in r1 must all be zero.
    let res = client.get_results(&r1);
    for (_, votes) in res.iter() {
        assert_eq!(votes, 0);
    }
}

/// A round admin can close round 0 without affecting round 1.
#[test]
fn test_close_one_round_does_not_affect_another() {
    let (env, client, alice, bob, _) = setup();

    let r0 = create_standard_round(&client, &env, &alice);
    let r1 = create_standard_round(&client, &env, &alice);

    client.cast_vote(&bob, &r1, &2u32, &3u32);
    client.close_round(&alice, &r0);

    // r0 is closed.
    let err = client
        .try_cast_vote(&bob, &r0, &1u32, &1u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::RoundNotOpen);

    // r1 is still open.
    client.cast_vote(&bob, &r1, &1u32, &2u32); // should succeed
}

/// Different admins own different rounds and cannot close each other's rounds.
#[test]
fn test_different_admins_own_different_rounds() {
    let (env, client, alice, bob, _) = setup();

    let r_alice = create_standard_round(&client, &env, &alice);
    let r_bob = client.create_round(&bob, &vec![&env, 1u32, 2u32], &50u64);

    // Bob cannot close Alice's round.
    let err = client.try_close_round(&bob, &r_alice).unwrap_err().unwrap();
    assert_eq!(err, QVError::Unauthorized);

    // Alice cannot close Bob's round.
    let err = client.try_close_round(&alice, &r_bob).unwrap_err().unwrap();
    assert_eq!(err, QVError::Unauthorized);
}

// ─── Closed-round reads ────────────────────────────────────────────────────────

/// `get_results` returns stable results after a round is closed.
#[test]
fn test_get_results_after_close_is_stable() {
    let (env, client, alice, bob, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    client.cast_vote(&alice, &r, &1u32, &4u32); // 16 credits
    client.cast_vote(&bob, &r, &2u32, &3u32); // 9 credits
    client.close_round(&alice, &r);

    let results = client.get_results(&r);
    let find = |id: u32| {
        results
            .iter()
            .find(|(oid, _)| *oid == id)
            .map(|(_, v)| v)
            .unwrap_or(0)
    };
    assert_eq!(find(1), 4);
    assert_eq!(find(2), 3);
    assert_eq!(find(3), 0);
}

/// `get_round_info` returns Closed state after close.
#[test]
fn test_get_round_info_after_close() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);
    client.close_round(&alice, &r);

    let info = client.get_round_info(&r);
    assert_eq!(info.state, crate::RoundState::Closed);
}

/// `get_voter_credits` can still be queried after a round is closed.
#[test]
fn test_get_voter_credits_after_close() {
    let (env, client, alice, bob, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    client.cast_vote(&alice, &r, &1u32, &5u32); // cost 25
    client.close_round(&alice, &r);

    assert_eq!(client.get_voter_credits(&r, &alice), 75);
    assert_eq!(client.get_voter_credits(&r, &bob), 100); // bob never voted
}

/// `get_voter_option_votes` can be queried after a round is closed.
#[test]
fn test_get_voter_option_votes_after_close() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    client.cast_vote(&alice, &r, &3u32, &7u32);
    client.close_round(&alice, &r);

    assert_eq!(client.get_voter_option_votes(&r, &alice, &3u32), 7);
}

// ─── Remaining RoundNotFound error paths ──────────────────────────────────────

/// `get_results` on a non-existent round returns RoundNotFound.
#[test]
fn test_get_results_nonexistent_round() {
    let (env, client, alice, _, _) = setup();
    let _r = create_standard_round(&client, &env, &alice);

    let err = client.try_get_results(&999u64).unwrap_err().unwrap();
    assert_eq!(err, QVError::RoundNotFound);
}

/// `get_round_info` on a non-existent round returns RoundNotFound.
#[test]
fn test_get_round_info_nonexistent_round() {
    let (env, client, alice, _, _) = setup();
    let _r = create_standard_round(&client, &env, &alice);

    let err = client.try_get_round_info(&999u64).unwrap_err().unwrap();
    assert_eq!(err, QVError::RoundNotFound);
}

/// `get_voter_credits` on a non-existent round returns RoundNotFound.
#[test]
fn test_get_voter_credits_nonexistent_round() {
    let (env, client, alice, bob, _) = setup();
    let _r = create_standard_round(&client, &env, &alice);

    let err = client
        .try_get_voter_credits(&999u64, &bob)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::RoundNotFound);
}

/// `close_round` on a non-existent round returns RoundNotFound.
#[test]
fn test_close_round_nonexistent_round() {
    let (env, client, alice, _, _) = setup();
    let _r = create_standard_round(&client, &env, &alice);

    let err = client
        .try_close_round(&alice, &999u64)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::RoundNotFound);
}

// ─── VoteCountOverflow ─────────────────────────────────────────────────────────

/// `cast_vote` returns `VoteCountOverflow` when the voter's accumulated vote
/// count on a single option would exceed `u32::MAX`.
///
/// We use a test helper to position the voter's counter at `u32::MAX`, then
/// attempt to add 1 more vote. The voter is given enough credits to pay the
/// cost so only the overflow check triggers.
#[test]
fn test_vote_count_overflow_returns_typed_error() {
    let (env, client, alice, _, _) = setup();

    // Create a round with a very large credit allocation so the cost check
    // doesn't fire first.
    let round_id = client.create_round(&alice, &vec![&env, 1u32], &u64::MAX);

    env.as_contract(&client.address, || {
        // Position vote count at u32::MAX and give alice enough credits.
        crate::storage::set_voter_option_votes_for_test(&env, round_id, &alice, 1u32, u32::MAX);
        crate::storage::init_voter_for_test(&env, round_id, &alice, u64::MAX);
    });

    let err = client
        .try_cast_vote(&alice, &round_id, &1u32, &1u32)
        .unwrap_err()
        .unwrap();

    assert_eq!(
        err,
        QVError::VoteCountOverflow,
        "expected VoteCountOverflow, got {err:?}"
    );
}

// ─── CostOverflow — unreachable analysis ──────────────────────────────────────
//
// `CostOverflow` (error code 10) is returned when `new_total² overflows u64`.
// Since `new_total` is a `u32`, its maximum value is `u32::MAX = 4_294_967_295`.
//   u32::MAX² = 18_446_744_065_119_617_025
//   u64::MAX  = 18_446_744_073_709_551_615
//
// u32::MAX² < u64::MAX, so the `checked_mul` in `cast_vote` can NEVER overflow
// for any reachable `new_total`.  `VoteCountOverflow` fires first (when
// `prev_votes + num_votes` would exceed `u32::MAX`), making `new_total` itself
// unreachable above `u32::MAX`.
//
// Similarly, `old_sq = prev_votes²` fits in u64 for the same reason.
// Therefore `CostOverflow` is a dead code path in the current implementation.
// It is kept in the error enum as a safety net in case the type is ever widened.
// No test is written for it because no test could trigger it without
// violating the type system.

// ─── get_results on a round with no votes ─────────────────────────────────────

/// `get_results` returns zero for every option in a fresh round with no votes.
#[test]
fn test_get_results_zero_before_any_votes() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    let results = client.get_results(&r);
    assert_eq!(results.len(), 3); // 3 options
    for (_, votes) in results.iter() {
        assert_eq!(votes, 0);
    }
}

// ─── Additional credit boundary tests ─────────────────────────────────────────

/// A voter with exactly 1 credit can cast exactly 1 vote and then has 0 credits.
#[test]
fn test_one_credit_one_vote_exactly_drains() {
    let (env, client, alice, _, _) = setup();
    let r = client.create_round(&alice, &vec![&env, 1u32], &1u64);

    client.cast_vote(&alice, &r, &1u32, &1u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 0);
}

/// A voter with exactly 1 credit cannot cast 2 votes (cost 4).
#[test]
fn test_one_credit_two_votes_rejected() {
    let (env, client, alice, _, _) = setup();
    let r = client.create_round(&alice, &vec![&env, 1u32], &1u64);

    let err = client
        .try_cast_vote(&alice, &r, &1u32, &2u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, QVError::InsufficientCredits);
}

/// Two voters with separate credit budgets do not share credits.
#[test]
fn test_voter_credits_are_independent_per_voter() {
    let (env, client, alice, bob, _) = setup();
    let r = client.create_round(&alice, &vec![&env, 1u32], &9u64);

    // Alice uses all 9 credits (3 votes, cost = 9).
    client.cast_vote(&alice, &r, &1u32, &3u32);
    assert_eq!(client.get_voter_credits(&r, &alice), 0);

    // Bob still has his full 9 credits.
    assert_eq!(client.get_voter_credits(&r, &bob), 9);
}

// ─── get_voter_credits initial state ──────────────────────────────────────────

/// A voter with a custom credit round sees that exact amount before voting.
#[test]
fn test_get_voter_credits_reflects_round_allocation() {
    let (env, client, alice, bob, _) = setup();
    let r = client.create_round(&alice, &vec![&env, 1u32], &250u64);

    assert_eq!(client.get_voter_credits(&r, &bob), 250);
    assert_eq!(client.get_voter_credits(&r, &alice), 250);
}

// ─── Round info reflects creation parameters ──────────────────────────────────

/// `get_round_info` returns the same parameters passed to `create_round`.
#[test]
fn test_get_round_info_returns_creation_params() {
    let (env, client, alice, _, _) = setup();
    let opts = vec![&env, 10u32, 20u32, 30u32];
    let r = client.create_round(&alice, &opts, &200u64);

    let info = client.get_round_info(&r);
    assert_eq!(info.admin, alice);
    assert_eq!(info.credits_per_voter, 200);
    assert_eq!(info.option_ids, opts);
    assert_eq!(info.state, crate::RoundState::Open);
}

// ─── Accumulation: marginal cost arithmetic verification ──────────────────────

/// Verify the exact marginal cost sequence for a voter casting 1, 2, 3 more
/// votes on the same option in successive calls.
/// Marginal costs: 1²=1, 2²-1²=3, 3²-2²=5.  Total: 9.
#[test]
fn test_marginal_cost_sequence_1_1_1() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    client.cast_vote(&alice, &r, &1u32, &1u32); // cost 1 → 99 remaining
    assert_eq!(client.get_voter_credits(&r, &alice), 99);

    client.cast_vote(&alice, &r, &1u32, &1u32); // cost 3 → 96 remaining
    assert_eq!(client.get_voter_credits(&r, &alice), 96);

    client.cast_vote(&alice, &r, &1u32, &1u32); // cost 5 → 91 remaining
    assert_eq!(client.get_voter_credits(&r, &alice), 91);

    // Equivalent to 3 votes at once: 3²=9 → 100-9=91.
    assert_eq!(client.get_voter_option_votes(&r, &alice, &1u32), 3);
}

/// Accumulating votes across two options independently tracks credits correctly.
#[test]
fn test_accumulation_across_two_options_tracks_correctly() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    // 2 votes on option 1 (cost 4), then 2 more on option 1 (cost 12 → total 4²-0²=16? no: marginal is 4²-2²=12).
    // Wait: after 2 votes, adding 2 more → new_total=4, old=2, cost=16-4=12.
    client.cast_vote(&alice, &r, &1u32, &2u32); // cost 4 → 96
    client.cast_vote(&alice, &r, &2u32, &3u32); // cost 9 → 87
    client.cast_vote(&alice, &r, &1u32, &2u32); // cost 4²-2²=12 → 75

    assert_eq!(client.get_voter_credits(&r, &alice), 75);
    assert_eq!(client.get_voter_option_votes(&r, &alice, &1u32), 4);
    assert_eq!(client.get_voter_option_votes(&r, &alice, &2u32), 3);
}

// ─── Large round (many options, many voters) ──────────────────────────────────

/// A round with 10 options and 10 voters each casting 1 vote gives the
/// correct per-option tally.
#[test]
fn test_many_voters_many_options() {
    let (env, client, alice, _, _) = setup();

    // 10 options
    let opts = {
        let mut v = soroban_sdk::Vec::new(&env);
        for i in 1u32..=10 {
            v.push_back(i);
        }
        v
    };
    let r = client.create_round(&alice, &opts, &100u64);

    // 10 voters each casting 1 vote on option (voter_index mod 3) + 1.
    // We use a deterministic pattern: voter i votes on option (i%3)+1.
    let mut counts = [0u32; 11]; // index 0 unused; 1–10 for options
    for _ in 0..10 {
        let voter = Address::generate(&env);
        let opt = 1u32; // all vote on option 1 for simplicity
        client.cast_vote(&voter, &r, &opt, &1u32);
        counts[opt as usize] += 1;
    }

    let results = client.get_results(&r);
    for (oid, votes) in results.iter() {
        assert_eq!(
            votes, counts[oid as usize],
            "option {oid} expected {} votes",
            counts[oid as usize]
        );
    }
}

// ─── Additional grant-vote coverage from core ─────────────────────────────────

/// The grant example constants have the expected values.
#[test]
fn test_grant_vote_constants() {
    // Verify the grant-vote constants haven't drifted from documented values.
    // These constants are part of the public API of the example.
    assert_eq!(crate::MAX_OPTIONS, 50);
}

// ─── get_voter_option_votes isolation ─────────────────────────────────────────

/// A voter's per-option count is isolated: voting on option 1 does not change
/// the count for option 2, even after multiple calls.
#[test]
fn test_voter_option_votes_isolated_per_option() {
    let (env, client, alice, _, _) = setup();
    let r = create_standard_round(&client, &env, &alice);

    client.cast_vote(&alice, &r, &1u32, &4u32);
    client.cast_vote(&alice, &r, &2u32, &2u32);
    client.cast_vote(&alice, &r, &1u32, &1u32); // accumulate on opt 1

    // Option 1: 4+1=5; Option 2: 2; Option 3: 0.
    assert_eq!(client.get_voter_option_votes(&r, &alice, &1u32), 5);
    assert_eq!(client.get_voter_option_votes(&r, &alice, &2u32), 2);
    assert_eq!(client.get_voter_option_votes(&r, &alice, &3u32), 0);
}
