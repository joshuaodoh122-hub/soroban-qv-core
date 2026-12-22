//! # soroban-qv-interface
//!
//! Shared types and cross-contract client interface for `soroban-qv-core`.
//!
//! ## Purpose
//!
//! This crate is intentionally **`rlib` only** — it has no `#[contract]` or
//! `#[contractimpl]`, and therefore emits no `#[no_mangle]` entry-point
//! symbols.  Any `cdylib` crate (such as `grant-vote-example`) that depends on
//! this crate can call the QV core contract via the generated [`QVCoreClient`]
//! without inheriting the core's seven entry points in its own WASM export
//! section.
//!
//! ## Contents
//!
//! - [`QVError`] — all error codes the QV core contract can return.
//! - [`RoundState`] — open / closed lifecycle states.
//! - [`RoundInfo`] — round metadata returned by `get_round_info`.
//! - [`VoteRecord`] — per-(voter, option) vote count record.
//! - [`QVCoreInterface`] — `#[contractclient]` trait mirroring the 7 public
//!   methods of `soroban-qv-core`.  The macro generates [`QVCoreClient`], a
//!   typed cross-contract client, with no contract entry points attached.

#![no_std]

use soroban_sdk::{contractclient, contracterror, contracttype, Address, Env, Vec};

// ─── Error types ──────────────────────────────────────────────────────────────

/// All errors that the QV core contract can return.
///
/// Using `contracterror` makes these values stable across contract versions
/// and readable in SDK tooling / explorers.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum QVError {
    // ── Round creation errors ─────────────────────────────────────────────
    /// `option_ids` was empty — a round must have at least one option.
    NoOptions = 1,
    /// `option_ids` contained duplicate values.
    DuplicateOption = 2,
    /// `credits_per_voter` was zero.
    ZeroCredits = 3,
    /// `option_ids` exceeded `MAX_OPTIONS` (50).
    ///
    /// This cap protects the O(n²) duplicate check in `create_round` from
    /// consuming excessive CPU instructions within Soroban's per-transaction
    /// budget.
    TooManyOptions = 13,

    // ── Round lookup / state errors ───────────────────────────────────────
    /// No round exists with the given `round_id`.
    RoundNotFound = 4,
    /// The round is not in the `Open` state (e.g. already closed).
    RoundNotOpen = 5,

    // ── Authorisation errors ──────────────────────────────────────────────
    /// The caller is not the admin of this round.
    Unauthorized = 6,

    // ── Vote validation errors ────────────────────────────────────────────
    /// `num_votes` was zero.
    ZeroVotes = 7,
    /// `option_id` is not registered for this round.
    InvalidOption = 8,
    /// Accumulated vote count would overflow `u32`.
    VoteCountOverflow = 9,
    /// Quadratic cost computation overflowed `u64`.
    ///
    /// **Unreachable in practice:** `new_total` is a `u32`, so
    /// `new_total² ≤ u32::MAX² = 18_446_744_065_119_617_025 < u64::MAX`.
    /// `VoteCountOverflow` fires before this can occur.  Kept as a safety
    /// net in case the vote-count type is ever widened.
    CostOverflow = 10,
    /// Voter does not have enough voice credits to cover the quadratic cost.
    InsufficientCredits = 11,
    /// The accumulated total vote count for a single option overflowed `u32`.
    ///
    /// This can only occur if votes from many different voters on the same
    /// option collectively exceed `u32::MAX` (~4.29 billion).
    OptionTotalOverflow = 12,
}

// ─── Shared data types ────────────────────────────────────────────────────────

/// The lifecycle state of a voting round.
#[derive(Clone, Debug, PartialEq, Eq)]
#[contracttype]
pub enum RoundState {
    /// Votes may be cast.
    Open,
    /// The round has been closed by its admin; no further votes are accepted.
    Closed,
}

/// Metadata stored for each round.
#[derive(Clone, Debug)]
#[contracttype]
pub struct RoundInfo {
    /// Address authorised to close this round.
    pub admin: Address,
    /// The set of valid option IDs for this round.
    pub option_ids: Vec<u32>,
    /// Voice credits allocated to each voter upon their first vote in this round.
    pub credits_per_voter: u64,
    /// Current lifecycle state.
    pub state: RoundState,
}

/// Per-(voter, option) vote record stored in contract state.
///
/// Only the cumulative vote count is stored; credits remaining is stored
/// separately per voter so the contract never needs to recompute history.
#[derive(Clone, Debug)]
#[contracttype]
pub struct VoteRecord {
    /// Total votes this voter has cast on this option (cumulative across calls).
    pub total_votes: u32,
}

// ─── Cross-contract client interface ─────────────────────────────────────────

/// The public interface of the `soroban-qv-core` contract.
///
/// `#[contractclient(name = "QVCoreClient")]` generates a typed client struct
/// [`QVCoreClient`] from this trait.  The trait itself carries **no**
/// `#[contract]` or `#[contractimpl]` annotation, so this crate emits no
/// `#[no_mangle]` entry-point symbols and cannot pollute the WASM export
/// section of any `cdylib` that depends on it.
///
/// Method signatures must exactly match those in `soroban-qv-core`'s
/// `#[contractimpl]` block.  Any drift will produce a client that calls the
/// wrong XDR-encoded function names and silently fails on-chain.
#[contractclient(name = "QVCoreClient")]
pub trait QVCoreInterface {
    /// Create a new voting round. Returns the `round_id`.
    fn create_round(
        env: Env,
        admin: Address,
        option_ids: Vec<u32>,
        credits_per_voter: u64,
    ) -> Result<u64, QVError>;

    /// Cast votes on an option within a round.
    fn cast_vote(
        env: Env,
        voter: Address,
        round_id: u64,
        option_id: u32,
        num_votes: u32,
    ) -> Result<(), QVError>;

    /// Close a round, preventing any further votes.
    fn close_round(env: Env, admin: Address, round_id: u64) -> Result<(), QVError>;

    /// Return the vote tally for every option in a round.
    fn get_results(env: Env, round_id: u64) -> Result<Vec<(u32, u32)>, QVError>;

    /// Return metadata about a round.
    fn get_round_info(env: Env, round_id: u64) -> Result<RoundInfo, QVError>;

    /// Return the remaining voice credits for a voter in a round.
    fn get_voter_credits(env: Env, round_id: u64, voter: Address) -> Result<u64, QVError>;

    /// Return the number of votes a voter has cast on a specific option.
    fn get_voter_option_votes(
        env: Env,
        round_id: u64,
        voter: Address,
        option_id: u32,
    ) -> Result<u32, QVError>;
}
