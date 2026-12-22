# Claims Audit

This document maps every verifiable claim in `README.md`, `SECURITY.md`, and
the other files under `docs/` to the code, test, or testnet record that proves
it. Claims without evidence are either reworded to match what is true or removed.

`scripts/check_claims.sh` reads the **Referenced file / test** column and fails
if any listed file does not exist or any listed test name is not found in the
test source.

---

## README.md

### Cost table (N votes costs N² credits)

| Claim | Evidence |
|-------|----------|
| 1 vote = 1 credit | `test_qv_cost_1_vote` in `contracts/qv-core/src/tests.rs` |
| 2 votes = 4 credits | `test_qv_cost_2_votes` in `contracts/qv-core/src/tests.rs` |
| 3 votes = 9 credits | `test_qv_cost_3_votes` in `contracts/qv-core/src/tests.rs` |
| 5 votes = 25 credits | `test_qv_cost_5_votes` in `contracts/qv-core/src/tests.rs` |
| 10 votes = 100 credits | `test_qv_cost_10_votes_drains_budget` in `contracts/qv-core/src/tests.rs` |

### Concrete example (Alice/Bob/Carol, final tally A=1, B=12, C=12)

| Claim | Evidence |
|-------|----------|
| Alice: 7 votes on B costs 49, 1 vote on A costs 1, spent 50 | `test_e2e_grant_proposal_round` in `contracts/qv-core/src/tests.rs`; `docs/testnet-run.md` |
| Bob: 5 votes on B + 5 votes on C costs 50 total | `test_e2e_grant_proposal_round` in `contracts/qv-core/src/tests.rs`; `docs/testnet-run.md` |
| Carol: first 3 votes on C cost 9, next 4 cost 40 (7²−3²=40) | `test_e2e_grant_proposal_round` in `contracts/qv-core/src/tests.rs`; `docs/testnet-run.md` |
| Final tally A=1, B=12, C=12 | `test_e2e_grant_proposal_round` in `contracts/qv-core/src/tests.rs`; `docs/testnet-run.md` |

### Accumulation: no discount by splitting calls

| Claim | Evidence |
|-------|----------|
| Splitting calls gives no discount | `test_accumulated_votes_no_discount_possible` in `contracts/qv-core/src/tests.rs` |

### Contract interface claims

| Claim | Evidence |
|-------|----------|
| `create_round` returns a monotonically increasing `round_id` | `test_round_ids_are_monotonically_increasing` in `contracts/qv-core/src/tests.rs` |
| `cast_vote` accumulates; cost is `new_total²−old_total²` | `test_accumulated_votes_same_option_marginal_cost` in `contracts/qv-core/src/tests.rs` |
| `get_results` returns vote count (not credits), available open or closed | `test_e2e_grant_proposal_round` in `contracts/qv-core/src/tests.rs`; `test_get_results_after_close_is_stable` in `contracts/qv-core/src/tests.rs` |
| Only the round's creator can call `close_round` | `test_non_admin_cannot_close_round` in `contracts/qv-core/src/tests.rs` |
| `get_voter_credits` returns full allocation for first-time voters | `test_get_voter_credits_before_any_vote` in `contracts/qv-core/src/tests.rs` |
| `get_voter_option_votes` returns 0 before any votes | `test_get_voter_option_votes_before_any_vote` in `contracts/qv-core/src/tests.rs` |
| MAX_OPTIONS = 50 | `test_create_round_at_max_options_succeeds` in `contracts/qv-core/src/tests.rs` |

### Error paths

| Claim | Evidence |
|-------|----------|
| `cast_vote` fails with `RoundNotOpen` after close | `test_vote_after_close_rejected` in `contracts/qv-core/src/tests.rs`; `docs/testnet-run.md` |
| `cast_vote` fails with `InsufficientCredits` when over budget | `test_insufficient_credits_rejected` in `contracts/qv-core/src/tests.rs` |
| `cast_vote` fails with `InvalidOption` for unknown option | `test_vote_invalid_option_rejected` in `contracts/qv-core/src/tests.rs` |
| `cast_vote` fails with `ZeroVotes` for num_votes=0 | `test_qv_zero_votes_rejected` in `contracts/qv-core/src/tests.rs` |
| `create_round` fails with `NoOptions` for empty list | `test_create_round_empty_options_rejected` in `contracts/qv-core/src/tests.rs` |
| `create_round` fails with `ZeroCredits` | `test_create_round_zero_credits_rejected` in `contracts/qv-core/src/tests.rs` |
| `create_round` fails with `DuplicateOption` | `test_create_round_duplicate_options_rejected` in `contracts/qv-core/src/tests.rs` |
| `create_round` fails with `TooManyOptions` for >50 options | `test_create_round_over_max_options_rejected` in `contracts/qv-core/src/tests.rs` |

### Known limitations

| Claim | Evidence |
|-------|----------|
| No sybil resistance — any address can vote | Absence of allow-list in `contracts/qv-core/src/lib.rs`; documented design decision |
| Fixed credit allocation | `contracts/qv-core/src/credit_source.rs` (stub only) |
| No vote delegation | Absence of delegation logic in `contracts/qv-core/src/lib.rs` |
| No time-based round expiry | Absence of ledger-sequence checks in `contracts/qv-core/src/lib.rs` |
| Option IDs are caller-supplied u32s | `contracts/qv-interface/src/lib.rs` (`RoundInfo` type) |

### Overflow safety

| Claim | Evidence |
|-------|----------|
| All arithmetic uses checked operations | `contracts/qv-core/src/lib.rs` (`checked_add`, `checked_mul` on all arithmetic paths) |
| `VoteCountOverflow` on per-voter counter overflow | `test_vote_count_overflow_returns_typed_error` in `contracts/qv-core/src/tests.rs` |
| `OptionTotalOverflow` on aggregate counter overflow | `test_option_total_overflow_returns_typed_error` in `contracts/qv-core/src/tests.rs` |
| `overflow-checks = true` in release profile | `Cargo.toml` (`[profile.release]`) |

---

## SECURITY.md

| Claim | Evidence |
|-------|----------|
| Voter cannot spend more than allocation | `test_insufficient_credits_rejected`, `test_exact_credit_spend_succeeds_then_more_fails` in `contracts/qv-core/src/tests.rs` |
| QV cost cannot be gamed by splitting calls | `test_accumulated_votes_no_discount_possible` in `contracts/qv-core/src/tests.rs` |
| Only round admin can close | `test_non_admin_cannot_close_round`, `test_close_round_requires_admin_auth` in `contracts/qv-core/src/tests.rs` |
| All arithmetic uses checked operations | `contracts/qv-core/src/lib.rs` |
| Auth via Soroban's native framework | `test_create_round_requires_admin_auth`, `test_cast_vote_requires_voter_auth`, `test_close_round_requires_admin_auth` in `contracts/qv-core/src/tests.rs` |
| Contract has not been audited | Stated plainly in `SECURITY.md` and `README.md` |

---

## docs/testnet-run.md

| Claim | Evidence |
|-------|----------|
| All results and tx hashes are real | Each transaction hash links to stellar.expert in `docs/testnet-run.md`; anyone can verify by visiting those links |
| Script exit status 0, 6 assertions passed | `scripts/demo.sh` run record; `docs/testnet-run.md` |

---

## docs/ARCHITECTURE.md

| Claim | Evidence |
|-------|----------|
| cost(N votes) = N² | `test_qv_cost_1_vote` through `test_qv_cost_10_votes_drains_budget` |
| `checked_mul` prevents overflow | `contracts/qv-core/src/lib.rs` |
| u32::MAX² fits in u64 | Arithmetic in `docs/ARCHITECTURE.md`; `contracts/qv-core/src/lib.rs` comment |
| MAX_OPTIONS=50 bounds duplicate-check loop | `test_create_round_at_max_options_succeeds`, `test_create_round_over_max_options_rejected` |
| TTL_THRESHOLD = 120 960 ledgers (7 days at 5 s/ledger) | `test_ttl_constants_have_expected_values` in `contracts/qv-core/src/tests.rs` |
| TTL_EXTEND_TO = 2 073 600 ledgers (120 days) | `test_ttl_constants_have_expected_values` in `contracts/qv-core/src/tests.rs` |
| `bump_round_entries` extends the five per-vote keys | `test_round_entries_have_consistent_ttl` in `contracts/qv-core/src/tests.rs` |
| Data survives TTL_THRESHOLD ledger advance | `test_round_data_survives_threshold_ledger_advance` in `contracts/qv-core/src/tests.rs` |
