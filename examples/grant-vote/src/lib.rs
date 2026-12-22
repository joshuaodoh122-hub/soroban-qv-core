//! # grant-vote example
//!
//! A thin wrapper around `soroban-qv-core` demonstrating how to build a
//! concrete governance use-case: choosing which of three community grant
//! proposals to fund.
//!
//! ## What this shows
//! - How to call the QV core contract from another Soroban contract.
//! - Named proposal IDs (mapped to human-readable labels off-chain).
//! - A simple "announce winner" helper that reads results from the core contract.
//!
//! ## Option IDs used
//! | option_id | Proposal                |
//! |-----------|-------------------------|
//! | 1         | Community Dev Tools     |
//! | 2         | Public Goods Fund       |
//! | 3         | Education Grant         |

#![no_std]

use soroban_sdk::{contract, contractimpl, vec, Address, Env, Vec};

// Import core types for re-export and internal use.
use soroban_qv_core::QVContractClient;
pub use soroban_qv_core::{QVError, RoundInfo, RoundState};

/// The fixed option IDs used by this example.
pub const PROPOSAL_DEV_TOOLS: u32 = 1;
pub const PROPOSAL_PUBLIC_GOODS: u32 = 2;
pub const PROPOSAL_EDUCATION: u32 = 3;

/// Default voice credits per voter for grant rounds.
pub const GRANT_ROUND_CREDITS: u64 = 100;

#[contract]
pub struct GrantVoteContract;

#[contractimpl]
impl GrantVoteContract {
    /// Initialise a new grant proposal round, returning the `round_id`.
    ///
    /// The `admin` must authorise this call.
    /// Panics (via Soroban error trap) on contract error — see QVError for codes.
    pub fn start_grant_round(env: Env, admin: Address, qv_core: Address) -> u64 {
        admin.require_auth();
        let client = QVContractClient::new(&env, &qv_core);
        let options = vec![
            &env,
            PROPOSAL_DEV_TOOLS,
            PROPOSAL_PUBLIC_GOODS,
            PROPOSAL_EDUCATION,
        ];
        client.create_round(&admin, &options, &GRANT_ROUND_CREDITS)
    }

    /// Cast a vote on a grant proposal. `proposal_id` must be 1, 2, or 3.
    pub fn vote(
        env: Env,
        voter: Address,
        qv_core: Address,
        round_id: u64,
        proposal_id: u32,
        num_votes: u32,
    ) {
        voter.require_auth();
        let client = QVContractClient::new(&env, &qv_core);
        client.cast_vote(&voter, &round_id, &proposal_id, &num_votes);
    }

    /// Close the grant round after voting ends.
    pub fn close_grant_round(env: Env, admin: Address, qv_core: Address, round_id: u64) {
        admin.require_auth();
        let client = QVContractClient::new(&env, &qv_core);
        client.close_round(&admin, &round_id);
    }

    /// Return (winning_proposal_id, vote_count).
    ///
    /// In case of a tie, returns the first tied option (by iteration order).
    /// Callers should inspect the full results for tie-handling logic.
    pub fn winning_proposal(env: Env, qv_core: Address, round_id: u64) -> (u32, u32) {
        let client = QVContractClient::new(&env, &qv_core);
        let results: Vec<(u32, u32)> = client.get_results(&round_id);

        let mut best_id: u32 = 0;
        let mut best_votes: u32 = 0;

        for (option_id, votes) in results.iter() {
            if votes > best_votes {
                best_votes = votes;
                best_id = option_id;
            }
        }

        (best_id, best_votes)
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    extern crate std;

    use soroban_sdk::{testutils::Address as _, Address, Env};

    use super::*;
    use soroban_qv_core::QVContract;

    fn setup() -> (Env, Address, Address, Address, Address, Address) {
        let env = Env::default();
        env.mock_all_auths();

        let core_id = env.register(QVContract, ());
        let grant_id = env.register(GrantVoteContract, ());

        let admin = Address::generate(&env);
        let alice = Address::generate(&env);
        let bob = Address::generate(&env);

        (env, core_id, grant_id, admin, alice, bob)
    }

    #[test]
    fn test_grant_vote_full_cycle() {
        let (env, core_id, grant_id, admin, alice, bob) = setup();
        let grant_client = GrantVoteContractClient::new(&env, &grant_id);

        // Start a grant round.
        let round_id = grant_client.start_grant_round(&admin, &core_id);

        // Alice strongly prefers Public Goods (6 votes = 36 credits).
        grant_client.vote(&alice, &core_id, &round_id, &PROPOSAL_PUBLIC_GOODS, &6u32);

        // Bob prefers Dev Tools (5 votes = 25 credits) and some for Education (3 votes = 9).
        grant_client.vote(&bob, &core_id, &round_id, &PROPOSAL_DEV_TOOLS, &5u32);
        grant_client.vote(&bob, &core_id, &round_id, &PROPOSAL_EDUCATION, &3u32);

        // Close the round.
        grant_client.close_grant_round(&admin, &core_id, &round_id);

        // Check winner: Public Goods (6) vs Dev Tools (5) vs Education (3).
        let (winner_id, winner_votes) = grant_client.winning_proposal(&core_id, &round_id);

        assert_eq!(winner_id, PROPOSAL_PUBLIC_GOODS);
        assert_eq!(winner_votes, 6);
    }

    /// `winning_proposal` returns the proposal with the most votes when there is
    /// a clear winner.
    #[test]
    fn test_winning_proposal_clear_winner() {
        let (env, core_id, grant_id, admin, alice, bob) = setup();
        let grant_client = GrantVoteContractClient::new(&env, &grant_id);
        let round_id = grant_client.start_grant_round(&admin, &core_id);

        // Education gets 7 votes (clear winner), others get 2 and 1.
        grant_client.vote(&alice, &core_id, &round_id, &PROPOSAL_EDUCATION, &7u32); // cost 49
        grant_client.vote(&bob, &core_id, &round_id, &PROPOSAL_DEV_TOOLS, &2u32); // cost 4
        grant_client.vote(&bob, &core_id, &round_id, &PROPOSAL_PUBLIC_GOODS, &1u32); // cost 1

        let (winner_id, winner_votes) = grant_client.winning_proposal(&core_id, &round_id);
        assert_eq!(winner_id, PROPOSAL_EDUCATION);
        assert_eq!(winner_votes, 7);
    }

    /// `winning_proposal` returns (0, 0) when no votes have been cast.
    #[test]
    fn test_winning_proposal_no_votes() {
        let (env, core_id, grant_id, admin, _, _) = setup();
        let grant_client = GrantVoteContractClient::new(&env, &grant_id);
        let round_id = grant_client.start_grant_round(&admin, &core_id);

        let (winner_id, winner_votes) = grant_client.winning_proposal(&core_id, &round_id);
        // No votes cast: all options have 0 votes. The function returns the
        // first option that beats `best_votes = 0` — but none do — so it
        // returns the initial sentinel values (0, 0).
        assert_eq!(winner_id, 0);
        assert_eq!(winner_votes, 0);
    }

    /// `vote` on a closed grant round propagates RoundNotOpen from the core.
    #[test]
    fn test_grant_vote_rejected_after_close() {
        let (env, core_id, grant_id, admin, alice, _) = setup();
        let grant_client = GrantVoteContractClient::new(&env, &grant_id);
        let round_id = grant_client.start_grant_round(&admin, &core_id);

        grant_client.close_grant_round(&admin, &core_id, &round_id);

        // vote() panics on contract error (it uses the non-try client); use
        // try_vote to capture it.
        let result = grant_client.try_vote(&alice, &core_id, &round_id, &PROPOSAL_DEV_TOOLS, &1u32);
        assert!(
            result.is_err(),
            "expected vote to fail on a closed grant round"
        );
    }

    /// Two independent grant rounds do not share vote tallies.
    #[test]
    fn test_two_grant_rounds_are_independent() {
        let (env, core_id, grant_id, admin, alice, bob) = setup();
        let grant_client = GrantVoteContractClient::new(&env, &grant_id);

        let round_a = grant_client.start_grant_round(&admin, &core_id);
        let round_b = grant_client.start_grant_round(&admin, &core_id);

        grant_client.vote(&alice, &core_id, &round_a, &PROPOSAL_PUBLIC_GOODS, &5u32);
        grant_client.vote(&bob, &core_id, &round_b, &PROPOSAL_DEV_TOOLS, &3u32);

        let (winner_a, _) = grant_client.winning_proposal(&core_id, &round_a);
        let (winner_b, _) = grant_client.winning_proposal(&core_id, &round_b);

        assert_eq!(winner_a, PROPOSAL_PUBLIC_GOODS);
        assert_eq!(winner_b, PROPOSAL_DEV_TOOLS);
    }
}
