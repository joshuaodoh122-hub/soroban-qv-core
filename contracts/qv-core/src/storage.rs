//! Soroban storage helpers for the QV core contract.
//!
//! All storage keys are defined here to keep the contract logic free of raw
//! key construction. Every key is an enum variant to guarantee uniqueness and
//! make future migrations explicit.
//!
//! ## TTL policy
//!
//! Soroban persistent and instance storage entries have a TTL (time-to-live),
//! measured in ledgers. When a persistent or instance entry's TTL reaches zero
//! the entry is **archived** — it is removed from the live ledger state but
//! retained off-chain and can be restored by a subsequent `InvokeHostFunction`
//! operation (automatic, via simulation) or a manual `RestoreFootprintOp`.
//! Restored entries are accessible again immediately but start at the minimum
//! TTL, so the contract would need to extend them again. The contract extends
//! TTLs aggressively to avoid any round's data needing restoration during the
//! useful life of a governance round.
//!
//! ### Constants (see [`TTL_THRESHOLD`] and [`TTL_EXTEND_TO`])
//!
//! | Constant              | Ledgers   | Approximate wall time (5 s/ledger) |
//! |-----------------------|-----------|-------------------------------------|
//! | [`TTL_THRESHOLD`]     | 120 960   | 7 days                              |
//! | [`TTL_EXTEND_TO`]     | 2 073 600 | 120 days                            |
//!
//! **Threshold**: if the remaining TTL of an entry drops below this value, the
//! extension is applied. This prevents a network-fee spike from re-extending
//! every entry on every call.
//!
//! **Extend-to**: the target TTL after extension. 120 days is long enough that
//! any realistic governance round (which typically runs days to weeks) will
//! finish well before data needs to be restored.
//!
//! ### Consistency guarantee
//!
//! All six key families that belong to a round are always extended together via
//! [`bump_round_entries`]. This prevents a situation where, for example, a
//! voter's credit record is archived while the round metadata stays live (which
//! would cause `cast_vote` to see `is_voter_initialised → true` then
//! `get_voter_credits_remaining → 0` from the missing key's default — the voter
//! would have zero credits but no error, a critical correctness bug).
//!
//! Instance storage (the contract's own metadata) is extended on every public
//! entry point call, also using [`TTL_THRESHOLD`] / [`TTL_EXTEND_TO`].

use soroban_sdk::{contracttype, Address, Env, Vec};

use soroban_qv_interface::QVError;
use soroban_qv_interface::RoundInfo;

// ─── TTL constants ─────────────────────────────────────────────────────────────

/// If a persistent entry's remaining TTL is below this many ledgers, extend it.
///
/// At ~5 seconds per ledger, 120 960 ledgers ≈ 7 days.  Using a threshold
/// (rather than always extending) avoids paying extension fees on every call
/// once the TTL is already long.
pub const TTL_THRESHOLD: u32 = 120_960;

/// Target TTL (in ledgers) to set when extending a persistent entry or instance
/// storage.
///
/// At ~5 seconds per ledger, 2 073 600 ledgers ≈ 120 days.  Any realistic
/// governance round (typically measured in days or weeks) will complete well
/// before data needs to be restored at this TTL.
pub const TTL_EXTEND_TO: u32 = 2_073_600;

// ─── Storage keys ─────────────────────────────────────────────────────────────

/// Top-level storage keys.
///
/// `pub(crate)` so that tests can read TTL values directly via
/// `env.storage().persistent().get_ttl(&DataKey::Round(id))`.
#[contracttype]
#[derive(Clone)]
pub(crate) enum DataKey {
    /// Monotonic counter for round IDs.
    NextRoundId,
    /// Metadata for a specific round.
    Round(u64),
    /// Whether a voter has initialised their credit ledger for a round.
    /// Stored as a bool sentinel to distinguish "never voted" from "voted,
    /// has zero remaining credits".
    VoterInitialised(u64, Address),
    /// Remaining voice credits for a voter in a round.
    VoterCredits(u64, Address),
    /// Accumulated votes by a voter on a specific option in a round.
    VoterOptionVotes(u64, Address, u32),
    /// Accumulated total votes on an option across all voters (for fast tallying).
    OptionTotalVotes(u64, u32),
}

// ─── Instance TTL helper ───────────────────────────────────────────────────────

/// Extend instance storage TTL if it has fallen below [`TTL_THRESHOLD`].
///
/// Call this at the start of every public entry point.  Instance storage holds
/// the `NextRoundId` counter; if it expires the contract becomes unresponsive.
pub fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

// ─── Round-entry TTL helper ────────────────────────────────────────────────────

/// Extend the TTL of every persistent key associated with `round_id` for voter
/// `voter`.  Call this after any read or write that touches round entries so
/// that all six key families stay in lockstep.
///
/// Keys extended:
/// - `Round(round_id)` — round metadata (always present once created)
/// - `VoterInitialised(round_id, voter)` — present once voter has voted
/// - `VoterCredits(round_id, voter)` — present once voter has voted
/// - `VoterOptionVotes(round_id, voter, option_id)` — one per voted option
/// - `OptionTotalVotes(round_id, option_id)` — present once any vote cast
///
/// Keys that do not yet exist are skipped (extending a missing key would panic).
///
/// The `option_ids` slice is the round's full option list; we extend the
/// aggregate tally for every option so that `get_results` remains readable.
pub fn bump_round_entries(env: &Env, round_id: u64, voter: &Address, option_ids: &Vec<u32>) {
    let storage = env.storage().persistent();

    // Round metadata (always present once created).
    storage.extend_ttl(&DataKey::Round(round_id), TTL_THRESHOLD, TTL_EXTEND_TO);

    // Voter-level keys — only extend if the entry already exists.
    let init_key = DataKey::VoterInitialised(round_id, voter.clone());
    if storage.has(&init_key) {
        storage.extend_ttl(&init_key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
    let credits_key = DataKey::VoterCredits(round_id, voter.clone());
    if storage.has(&credits_key) {
        storage.extend_ttl(&credits_key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }

    // Per-option keys — only extend if votes have been cast.
    for option_id in option_ids.iter() {
        let voter_opt_key = DataKey::VoterOptionVotes(round_id, voter.clone(), option_id);
        if storage.has(&voter_opt_key) {
            storage.extend_ttl(&voter_opt_key, TTL_THRESHOLD, TTL_EXTEND_TO);
        }
        let total_key = DataKey::OptionTotalVotes(round_id, option_id);
        if storage.has(&total_key) {
            storage.extend_ttl(&total_key, TTL_THRESHOLD, TTL_EXTEND_TO);
        }
    }
}

/// Extend just the round metadata and all option-total keys.
///
/// Used by read-only entry points (`get_results`, `get_round_info`) that do not
/// have a specific voter in context.  Keeps the round readable without iterating
/// over unknown voter addresses.
///
/// Only extends keys that exist (option totals may not yet exist for a brand-new
/// round with no votes).
pub fn bump_round_metadata(env: &Env, round_id: u64, option_ids: &Vec<u32>) {
    let storage = env.storage().persistent();

    // Round metadata always exists once created.
    storage.extend_ttl(&DataKey::Round(round_id), TTL_THRESHOLD, TTL_EXTEND_TO);

    // Option totals only exist after at least one vote has been cast.
    for option_id in option_ids.iter() {
        let key = DataKey::OptionTotalVotes(round_id, option_id);
        if storage.has(&key) {
            storage.extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
        }
    }
}

/// Extend the round metadata key and voter-specific keys.
///
/// Used by voter-specific read-only entry points (`get_voter_credits`,
/// `get_voter_option_votes`) that do not iterate over all options.
pub fn bump_voter_entries(env: &Env, round_id: u64, voter: &Address) {
    let storage = env.storage().persistent();

    // Round metadata always exists.
    storage.extend_ttl(&DataKey::Round(round_id), TTL_THRESHOLD, TTL_EXTEND_TO);

    // Voter keys only exist after first vote.
    let init_key = DataKey::VoterInitialised(round_id, voter.clone());
    if storage.has(&init_key) {
        storage.extend_ttl(&init_key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
    let credits_key = DataKey::VoterCredits(round_id, voter.clone());
    if storage.has(&credits_key) {
        storage.extend_ttl(&credits_key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
}

// ─── Round counter ─────────────────────────────────────────────────────────────

/// Read the next available round ID and atomically increment the counter.
pub fn next_round_id(env: &Env) -> u64 {
    let key = DataKey::NextRoundId;
    let current: u64 = env.storage().instance().get(&key).unwrap_or(0u64);
    let next = current
        .checked_add(1)
        .expect("round ID counter overflow — impossibly many rounds");
    env.storage().instance().set(&key, &next);
    // We use `current` as the ID so the first round is 0.
    current
}

// ─── Round metadata ────────────────────────────────────────────────────────────

pub fn save_round(env: &Env, round_id: u64, round: &RoundInfo) {
    env.storage()
        .persistent()
        .set(&DataKey::Round(round_id), round);
    env.storage()
        .persistent()
        .extend_ttl(&DataKey::Round(round_id), TTL_THRESHOLD, TTL_EXTEND_TO);
}

pub fn get_round(env: &Env, round_id: u64) -> Option<RoundInfo> {
    let result = env.storage().persistent().get(&DataKey::Round(round_id));
    if result.is_some() {
        env.storage().persistent().extend_ttl(
            &DataKey::Round(round_id),
            TTL_THRESHOLD,
            TTL_EXTEND_TO,
        );
    }
    result
}

// ─── Voter credit ledger ────────────────────────────────────────────────────────

/// Returns `true` if the voter has been initialised for this round (i.e. has
/// cast at least one vote in it).
///
/// Used to distinguish "voter has never voted → return full allocation" from
/// "voter has voted and may have zero credits left → return the stored value".
/// The sentinel key `VoterInitialised` is written on first `set_voter_credits_remaining`
/// call, regardless of how many credits are left.
pub fn is_voter_initialised(env: &Env, round_id: u64, voter: &Address) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::VoterInitialised(round_id, voter.clone()))
}

pub fn get_voter_credits_remaining(env: &Env, round_id: u64, voter: &Address) -> u64 {
    env.storage()
        .persistent()
        .get(&DataKey::VoterCredits(round_id, voter.clone()))
        .unwrap_or(0u64)
}

pub fn set_voter_credits_remaining(env: &Env, round_id: u64, voter: &Address, credits: u64) {
    // Mark voter as initialised on first write.
    let init_key = DataKey::VoterInitialised(round_id, voter.clone());
    if !env.storage().persistent().has(&init_key) {
        env.storage().persistent().set(&init_key, &true);
        env.storage()
            .persistent()
            .extend_ttl(&init_key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
    let credits_key = DataKey::VoterCredits(round_id, voter.clone());
    env.storage().persistent().set(&credits_key, &credits);
    env.storage()
        .persistent()
        .extend_ttl(&credits_key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

// ─── Per-(voter, option) vote counts ───────────────────────────────────────────

pub fn get_voter_option_votes(env: &Env, round_id: u64, voter: &Address, option_id: u32) -> u32 {
    env.storage()
        .persistent()
        .get(&DataKey::VoterOptionVotes(
            round_id,
            voter.clone(),
            option_id,
        ))
        .unwrap_or(0u32)
}

/// Persist the cumulative vote count for a (voter, option) pair.
///
/// This function stores only the per-voter record.  The option-level aggregate
/// is maintained separately by `add_option_votes`, which must be called in the
/// same transaction (as `cast_vote` does) to keep the two counters consistent:
///
/// - `VoterOptionVotes(round, voter, option)` — how many votes *this voter*
///   has cast on *this option* (cumulative, used for marginal QV cost computation).
/// - `OptionTotalVotes(round, option)` — running sum across *all voters* on
///   *this option* (used by `get_results` / `tally_votes` for O(options) tallying).
///
/// Always call `add_option_votes` with the delta (not the new cumulative total)
/// immediately after this call.
pub fn set_voter_option_votes(
    env: &Env,
    round_id: u64,
    voter: &Address,
    option_id: u32,
    votes: u32,
) {
    let key = DataKey::VoterOptionVotes(round_id, voter.clone(), option_id);
    env.storage().persistent().set(&key, &votes);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

// ─── Vote tallying ──────────────────────────────────────────────────────────────

/// Tally votes across all voters for each option.
///
/// # Implementation note
/// We iterate the option list and scan for all voter-option keys.  Because
/// Soroban does not support range/prefix scans on storage, we store a running
/// option total that is updated on each `cast_vote`.  See `OptionTotalVotes`.
pub fn tally_votes(env: &Env, round_id: u64, option_ids: &Vec<u32>) -> Vec<(u32, u32)> {
    let mut results = Vec::new(env);
    for option_id in option_ids.iter() {
        let total: u32 = env
            .storage()
            .persistent()
            .get(&DataKey::OptionTotalVotes(round_id, option_id))
            .unwrap_or(0u32);
        results.push_back((option_id, total));
    }
    results
}

/// Increment the running per-option vote total by `delta`.
///
/// Called by `cast_vote` after updating the per-voter record, passing the
/// number of new votes being added in this call (not the cumulative total).
///
/// # Errors
/// Returns [`QVError::OptionTotalOverflow`] if adding `delta` would overflow
/// `u32`.  In practice this requires over 4 billion aggregate votes on a single
/// option, which is economically implausible given quadratic costs — but the
/// contract returns a typed error rather than panicking.
pub fn add_option_votes(
    env: &Env,
    round_id: u64,
    option_id: u32,
    delta: u32,
) -> Result<(), QVError> {
    let key = DataKey::OptionTotalVotes(round_id, option_id);
    let current: u32 = env.storage().persistent().get(&key).unwrap_or(0u32);
    let new_total = current
        .checked_add(delta)
        .ok_or(QVError::OptionTotalOverflow)?;
    env.storage().persistent().set(&key, &new_total);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    Ok(())
}

// ─── Test-only helpers ──────────────────────────────────────────────────────────

/// Directly write the option total vote counter.
///
/// **For test setup only** — allows tests to position the counter near
/// `u32::MAX` without running an impractically large number of `cast_vote`
/// calls.  Not compiled into production WASM.
#[cfg(test)]
pub fn set_option_total_votes_for_test(env: &Env, round_id: u64, option_id: u32, total: u32) {
    env.storage()
        .persistent()
        .set(&DataKey::OptionTotalVotes(round_id, option_id), &total);
}

/// Directly write a voter's accumulated vote count on a specific option.
///
/// **For test setup only** — allows tests to position the per-voter counter
/// near `u32::MAX` to trigger `VoteCountOverflow` without casting billions of
/// votes.  Not compiled into production WASM.
#[cfg(test)]
pub fn set_voter_option_votes_for_test(
    env: &Env,
    round_id: u64,
    voter: &Address,
    option_id: u32,
    votes: u32,
) {
    env.storage().persistent().set(
        &DataKey::VoterOptionVotes(round_id, voter.clone(), option_id),
        &votes,
    );
}

/// Mark a voter as initialised and set their remaining credits.
///
/// **For test setup only** — allows tests to prime voter state without casting
/// real votes, e.g., to test overflow paths.  Not compiled into production WASM.
#[cfg(test)]
pub fn init_voter_for_test(env: &Env, round_id: u64, voter: &Address, credits: u64) {
    env.storage()
        .persistent()
        .set(&DataKey::VoterInitialised(round_id, voter.clone()), &true);
    env.storage()
        .persistent()
        .set(&DataKey::VoterCredits(round_id, voter.clone()), &credits);
}
