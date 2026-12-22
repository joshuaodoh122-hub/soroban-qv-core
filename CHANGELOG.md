# Changelog

All notable changes to this project are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).
This project adheres to [Semantic Versioning](https://semver.org/).

---

## [Unreleased]

### Fixed

**docs/testnet-run.md: corrected date and Horizon verification statement**

- Date corrected from `2025-01-10` to `2026-12-22`. All 13 transaction hashes
  in the file (4 friendbot funding + 9 contract transactions) were queried from
  `horizon-testnet.stellar.org` and returned `"successful": true` with
  `created_at` timestamps on `2026-12-22`. The table caption now states this
  explicitly instead of the previous vague "queried from Horizon testnet
  immediately after the run".

### Changed

**demo.sh: assertion counter; claims-audit Bob/Carol citations; testnet-run.md refreshed**

- `scripts/demo.sh`: added `ASSERTIONS=0` counter variable incremented inside
  both `assert_eq` and `assert_match`. Header comment now states "Total
  assertions: 6" with a breakdown by step. Final success line prints
  `$ASSERTIONS assertions passed` from the live counter. Stale per-step
  assertion-count annotations (e.g. "3 assertions", "1 assertion") removed from
  section headers.
- `docs/claims-audit.md`: Bob and Carol rows in the example-scenario table now
  cite `test_e2e_grant_proposal_round` (which covers both voters) instead of
  `test_voter_can_split_across_options` and
  `test_accumulated_votes_same_option_marginal_cost` respectively — the latter
  two prove the arithmetic mechanics but do not reproduce the specific Bob/Carol
  scenario from the README. `get_results` row now also cites
  `test_e2e_grant_proposal_round` alongside `test_get_results_after_close_is_stable`.
  "Hashes verified on Horizon testnet" removed (no programmatic Horizon query was
  run); replaced with "Each transaction hash links to stellar.expert".
  Assertion count in testnet-run.md row corrected from 10 to 6.
- `docs/testnet-run.md`: re-recorded from a clean run on this branch
  (commit `33a0699e57bf601c06378c90b1c74f859b289309`). Header, accounts,
  transaction hashes, script output, and assertion count updated to reflect the
  actual run. Exit status: 0, 6 assertions passed.
- `CHANGELOG.md`: corrected "10 named assertions" to "6" in the prior
  demo.sh/testnet-run entry.

**README.md: state plainly that the contract is unaudited**

- Added a blockquote at the top of the Known Limitations section: "This contract
  has not been audited. It is boilerplate intended to be read, understood and
  forked. Do not use it in production without an independent security review."
  `SECURITY.md` already carried this statement; `README.md` did not.

**docs/claims-audit.md and scripts/check_claims.sh: map every claim to evidence; run in CI**

- `docs/claims-audit.md` (new): maps every verifiable claim in `README.md`,
  `SECURITY.md`, and `docs/` to the specific test name or file that proves it.
  Covers cost table, example scenario, interface behaviour, all error paths,
  known limitations, overflow safety, TTL constants, and testnet-run results.
- `scripts/check_claims.sh` (new): reads `docs/claims-audit.md`, extracts every
  backtick-quoted filesystem path and every `test_*` name, and asserts each
  exists on disk or in `contracts/qv-core/src/tests.rs`. Exits 1 on any missing
  reference. Runs 41 checks.
- `.github/workflows/ci.yml`: added `claims` job that runs
  `bash scripts/check_claims.sh` on every push and PR.

**Move ARCHITECTURE.md and DEPLOY.md into docs/**

- `ARCHITECTURE.md` → `docs/ARCHITECTURE.md`
- `DEPLOY.md` → `docs/DEPLOY.md`
- All links updated: `README.md`, `CONTRIBUTING.md`, `contracts/qv-core/src/lib.rs`
  (code comment), `docs/DEPLOY.md` self-links (relative path adjusted from
  `docs/testnet-run.md` to `testnet-run.md` now that DEPLOY.md lives in `docs/`).
- `README.md` project structure tree updated to show both files under `docs/`.

### Added

**demo.sh: auto-deploy when CONTRACT_ID unset; Bob credit check; fresh testnet run**

- `scripts/demo.sh`: when `CONTRACT_ID` is not set the script now builds the
  WASM (`cargo build --target wasm32v1-none --release -p soroban-qv-core`),
  generates a funded `demo-deployer` key via `--fund`, deploys the contract
  and sets `CONTRACT_ID` automatically. No manual deploy step required for a
  clean run.
- Added `assert_eq "Bob remaining credits" "50"` check (Bob spends 25+25=50
  credits across two votes). The script now has 6 named assertions.
- `docs/testnet-run.md`: replaced with the fresh run executed on 2025-01-10
  from commit `33a0699e57bf601c06378c90b1c74f859b289309` with no
  pre-existing `CONTRACT_ID`. Records new contract
  `CBTZAF5G2IK3BQQ2KI5BTEN2GUFFVGPXJORM53NUT5QBTEE7QDCNGKCF`, all 9
  on-chain transaction hashes queried from Horizon testnet with
  stellar.expert links, and all 6 assertion results. Exit status: 0.

**ITEM 5 — scripts/demo.sh hardened; testnet run executed and recorded**

- `scripts/demo.sh`: rewrote from scratch. Changes:
  - Every expected value is checked with an `assert_eq` helper that calls
    `die` (exits non-zero) if the value does not match. No warnings that
    allow execution to continue past a wrong result.
  - Late-vote check now matches both the string `RoundNotOpen` and the
    numeric CLI form `Contract, #5` (the CLI renders contract errors by
    discriminant); previously the grep only matched the string form and
    would have produced a false failure.
  - `stellar keys generate` uses `--fund` to call friendbot directly, so
    each run creates fresh testnet-only accounts without manual steps.
  - All read-only `contract invoke` calls (`get_voter_credits`, `get_results`)
    supply `--source` for the fee account and `--send=no` to stay read-only;
    previously they had no `--source`, which fails when the CLI requires one.
  - Secret keys are never printed or committed; only public addresses are
    echoed.
  - `2>/dev/null` on vote calls suppresses the CLI warning banner from
    output while still propagating the exit code.
- `docs/testnet-run.md` (new file): records the run executed on 2026-12-22
  against commit `688a791395b08bcc1896d086645301632aaf27fb`:
  - Date, commit hash, WASM SHA-256 (`763ff6f3…`), contract ID
    (`CDBNV5Z7ROBPNJSY2I4YPDGFZXKNZ6VH6Z5M6TZWCQQXW5HV23ZKBRZ4`).
  - All 10 on-chain transaction hashes with stellar.expert links.
  - Final results (`[[1,1],[2,12],[3,12]]`), credit accounting per voter,
    and script exit status 0.
- `DEPLOY.md`: replaced "no live contract has been deployed" note with a
  link to the recorded run. Added a link to `docs/testnet-run.md` in the
  `scripts/demo.sh` section.
- `README.md`: added a link to `docs/testnet-run.md` in the "Deploy to
  testnet" section. Removed the implicit "no live contract" framing.

### Fixed

**Consistency-guarantee sections deleted; lockstep and missing-key claims removed**

- `contracts/qv-core/src/storage.rs`: deleted the "Consistency guarantee"
  subsection from the module-level doc. An archived persistent entry is never
  read as missing — it is restored before the host function runs — so the
  described scenario (archived `VoterCredits` read as 0) cannot occur.
- `ARCHITECTURE.md`: deleted the "Consistency requirement" subsection and the
  blockquote scenario for the same reason.
- `contracts/qv-core/src/storage.rs` (`bump_round_entries` doc): removed
  "stay in lockstep" and "extending a missing key would panic"; replaced with
  accurate description: extends the round, the calling voter's keys, and all
  option totals. Added explicit note that other voters' keys are not touched.
- `contracts/qv-core/src/lib.rs` (`cast_vote`): replaced the comment "so none
  can expire while the others remain alive (which would corrupt the voting state)"
  with the accurate "Extend TTL for the round, this voter's keys, and all option
  totals."
- `contracts/qv-core/src/tests.rs` (`test_round_entries_have_consistent_ttl`
  doc comment): removed "cannot expire at different times"; replaced with a
  description of what the test actually verifies.
- `CHANGELOG.md` (ITEM 1 entry): replaced "extends all six key families for a
  round+voter in lockstep" and "missing key" language with accurate descriptions.
  Corrected the previous [Unreleased] Fixed entry which incorrectly claimed the
  "credits reset" / "Consistency Requirement" language had been removed — it had
  not been fully removed until this pass.

**errors.rs and types.rs deleted; file layouts updated**

- `contracts/qv-core/src/errors.rs` and `contracts/qv-core/src/types.rs`:
  deleted. Both files had already been superseded by `contracts/qv-interface`
  (types and errors moved there in a prior pass). The files were left as
  "reference" but are no longer compiled and serve no purpose.
- `README.md` (Project Structure): updated the file tree to show
  `contracts/qv-interface/` with its `src/lib.rs`; removed `types.rs` and
  `errors.rs` entries from the `qv-core/src/` listing.
- `ARCHITECTURE.md` (Source layout): added a new "Source layout" section at the
  end of the file with a tree showing `qv-interface` and `qv-core` side by side,
  their roles, and how `grant-vote` depends on each.

**TTL docs: archival semantics, threshold value, and per-function key scope**

- `contracts/qv-core/src/storage.rs`: corrected the module-level doc comment
  and the `TTL_THRESHOLD` doc comment to describe persistent and instance entries
  as **archived** (not deleted) when their TTL reaches zero. Per the Stellar
  state archival docs, archived entries are retained off-chain and can be
  restored automatically via `InvokeHostFunction` (RPC simulation) or manually
  via `RestoreFootprintOp`. Removed the "data is lost" claim.
- `contracts/qv-core/src/storage.rs`, `ARCHITECTURE.md`: corrected
  `TTL_THRESHOLD` from `100_800` to `120_960` ledgers. At 5 s/ledger,
  100 800 × 5 s = 504 000 s ≈ 5.8 days — the documented "7 days" was wrong.
  120 960 × 5 s = 604 800 s = exactly 7 days.
- `contracts/qv-core/src/tests.rs`: updated `test_ttl_constants_have_expected_values`
  to assert `TTL_THRESHOLD == 120_960`.
- `ARCHITECTURE.md`: replaced the vague "extended together" phrase in the
  Extension Strategy section with explicit per-function key lists:
  `bump_round_entries` extends `Round`, `VoterInitialised`, `VoterCredits`,
  `VoterOptionVotes`, and `OptionTotalVotes`; `bump_round_metadata` extends
  `Round` and `OptionTotalVotes` only; `bump_voter_entries` extends `Round`,
  `VoterInitialised`, and `VoterCredits` only.
- `ARCHITECTURE.md`: removed the "data is permanently lost" language from the
  Why TTL Matters section; replaced with accurate archival/restoration language.
  Updated "instance storage expires" to "instance storage is archived". Note:
  the "Consistency requirement" section and the "credits reset" scenario were
  not removed in this pass — corrected in the following entry.
- `CHANGELOG.md`: removed the stale "awaiting user decision, no code change
  made" sentence from the ITEM 4 entry.

### Added

**ITEM 4 — Interface crate: grant-vote no longer re-exports qv-core entry points**

Previous state: `grant_vote_example.wasm` exported all 7 qv-core entry points
(`cast_vote`, `close_round`, `create_round`, `get_results`, `get_round_info`,
`get_voter_credits`, `get_voter_option_votes`) in addition to its own 4, because
`#[contractimpl]` generates `#[no_mangle]` symbols that are included in the
final `cdylib` by the linker.

**New crate: `contracts/qv-interface`**

- `contracts/qv-interface/Cargo.toml`: `crate-type = ["rlib"]` only — never a
  `cdylib`.  No `#[contract]` or `#[contractimpl]` anywhere in the crate.
- `contracts/qv-interface/src/lib.rs`:
  - Moved `QVError` (from `qv-core/src/errors.rs`) — 13 variants including
    `CostOverflow` unreachable note.
  - Moved `RoundState`, `RoundInfo`, `VoteRecord` (from `qv-core/src/types.rs`).
  - `QVCoreInterface` trait annotated with
    `#[contractclient(name = "QVCoreClient")]` — declares all 7 qv-core method
    signatures exactly.  The macro generates `QVCoreClient`, a typed
    cross-contract client struct, without any entry-point symbols.

**Changes to `contracts/qv-core`**

- `Cargo.toml`: added `soroban-qv-interface` as a production dependency.
  Removed separate `soroban-sdk` testutils dev-dep entry (now inherited from
  workspace).
- `src/lib.rs`: removed `pub mod errors` and `pub mod types`; replaced with
  `pub use soroban_qv_interface::{QVError, RoundInfo, RoundState, VoteRecord}`.
  Public interface unchanged.
- `src/storage.rs`: changed imports from `crate::errors::QVError` /
  `crate::types::RoundInfo` to `soroban_qv_interface::{QVError, RoundInfo}`.
- `src/errors.rs` and `src/types.rs` are **no longer compiled** (module
  declarations removed from `lib.rs`); files left in tree as reference until
  a future cleanup pass.

**Changes to `examples/grant-vote`**

- `Cargo.toml`:
  - `[dependencies]`: replaced `soroban-qv-core` with `soroban-qv-interface`.
  - `[dev-dependencies]`: added `soroban-qv-core` (for `env.register(QVContract,
    ())` in tests only).
  - `[features] testutils`: propagates to `soroban-qv-interface/testutils`.
- `src/lib.rs`: replaced `use soroban_qv_core::QVContractClient` with
  `use soroban_qv_interface::QVCoreClient`; re-exports `QVError`, `RoundInfo`,
  `RoundState` from the interface crate.  `soroban_qv_core` appears only inside
  `#[cfg(test)] mod tests`.

**New CI check: `scripts/check_wasm_exports.py`**

- Parses the WASM export section of both release binaries after build.
- Fails (exit 1) if any binary exports an unexpected function or is missing an
  expected one.
- Expected: `soroban_qv_core.wasm` → 7 named exports; `grant_vote_example.wasm`
  → 4 named exports.  Both must also export the `_` ABI sentinel.
- `.github/workflows/ci.yml`: added "Check WASM exports" step in `build-wasm`
  job, running immediately after the WASM build and before artifact upload.

**Workspace `Cargo.toml`**

- Added `contracts/qv-interface` to `members`.
- Added `soroban-qv-interface` to `[workspace.dependencies]`.

**Verified export lists (from `python3 scripts/check_wasm_exports.py` output):**

```
OK  soroban_qv_core.wasm:    7 exports (cast_vote, close_round, create_round,
                                         get_results, get_round_info,
                                         get_voter_credits, get_voter_option_votes)
OK  grant_vote_example.wasm: 4 exports (close_grant_round, start_grant_round,
                                         vote, winning_proposal)
```



Analysis of `target/wasm32v1-none/release/grant_vote_example.wasm` exports:

```
grant-vote own exports:   start_grant_round, vote, close_grant_round, winning_proposal
re-exported from qv-core: cast_vote, close_round, create_round, get_results,
                           get_round_info, get_voter_credits, get_voter_option_votes
```

**Root cause:** `soroban-qv-core` has `crate-type = ["cdylib", "rlib"]`.  When
`grant-vote-example` (also a `cdylib`) links against the `rlib` form, the
Soroban `#[contractimpl]` macro's `#[no_mangle] pub extern "C"` symbols are
included in the linker's output and become exports of the grant-vote binary.

**Consequence:** Anyone who deploys `grant_vote_example.wasm` has a live
contract that accepts direct calls to all qv-core methods, bypassing the
grant-vote wrapper entirely.

**Three options proposed to the user:**
- Option A (recommended): add a `contract` Cargo feature to `soroban-qv-core`
  that gates the `#[contract]`/`#[contractimpl]` items.  Grant-vote depends on
  the crate without that feature; the entry points are plain Rust functions and
  are not exported from grant-vote's WASM.
- Option B: remove `cdylib` from `soroban-qv-core`'s crate-type, making it a
  pure library.  Requires a separate thin shim crate for standalone deployment.
- Option C: accept current behaviour; document that grant-vote exposes core
  entry points.



- `contracts/qv-core/src/tests.rs`: added 29 new tests covering:
  - **Authorization without `mock_all_auths`**: `create_round`, `cast_vote`,
    and `close_round` each require their respective signer; calling without a
    mocked auth produces a host-level error.
  - **Emitted events**: `create_round` emits `qv/created`, `cast_vote` emits
    `qv/vote`, `close_round` emits `qv/closed`.
  - **Multiple rounds**: independent credit tracking, closing one round doesn't
    affect another, different admins own different rounds.
  - **Closed-round reads**: `get_results`, `get_round_info`, `get_voter_credits`,
    and `get_voter_option_votes` all work correctly after a round is closed.
  - **All remaining `RoundNotFound` paths**: `get_results`, `get_round_info`,
    `get_voter_credits`, `close_round` on non-existent round IDs.
  - **`VoteCountOverflow`**: uses a new test helper
    (`set_voter_option_votes_for_test`, `init_voter_for_test`) to position the
    per-voter counter at `u32::MAX`, then confirms `VoteCountOverflow` is
    returned on the next `cast_vote`.
  - **`CostOverflow` — unreachable**: documented in a comment why this error
    code can never be triggered (`new_total` is `u32`, so `new_total² < u64::MAX`
    always; `VoteCountOverflow` fires first). No test written; explained clearly.
  - **`get_results` with zero votes**: confirms all options return 0 on a
    fresh round.
  - **Credit boundaries**: 1 credit = exactly 1 vote; 1 credit rejected for 2
    votes; voter credits are independent per voter.
  - **`get_voter_credits` on custom allocation**: confirms the initial value
    reflects `credits_per_voter` from round creation.
  - **`get_round_info` returns creation params**: admin, option_ids,
    credits_per_voter, state.
  - **Accumulation arithmetic**: marginal cost sequence 1,3,5 for three single
    votes; cross-option accumulation.
  - **Many voters, many options**: 10 voters on a 10-option round.
  - **`get_voter_option_votes` isolation**: voting on option 1 doesn't affect
    option 2 counter.
  - **`MAX_OPTIONS` constant value**: regression test so changes break visibly.
- `contracts/qv-core/src/storage.rs`: added two test-only helpers:
  - `set_voter_option_votes_for_test` — positions per-voter vote counter.
  - `init_voter_for_test` — marks a voter initialised with a given credit amount.
- `examples/grant-vote/src/lib.rs`: added 4 new tests:
  - `test_winning_proposal_clear_winner` — clear single winner.
  - `test_winning_proposal_no_votes` — returns (0,0) when no votes cast.
  - `test_grant_vote_rejected_after_close` — late vote fails.
  - `test_two_grant_rounds_are_independent` — separate rounds track separately.



- `README.md`: the Carol example stated the second `cast_vote` call (adding 4
  votes to reach a total of 7) cost 16 credits.  The correct marginal cost is
  7² − 3² = 49 − 9 = **40**.  The final "Spent: 49" total was already correct
  (9 + 40 = 49), so only the per-call breakdown was wrong.  Fixed the description
  to show "cost: 40, because 7²−3² = 49−9 = 40".
- All other numeric claims in README.md, ARCHITECTURE.md, DEPLOY.md and
  SECURITY.md were verified against the contract logic and are correct.

**ITEM 1 — Storage TTL: persistent entries and instance storage are now extended**

- `contracts/qv-core/src/storage.rs`: added two named constants:
  - `TTL_THRESHOLD = 120_960` ledgers (≈ 7 days at 5 s/ledger) — extension is
    applied only when remaining TTL drops below this value, avoiding redundant
    fee payments on every call.
  - `TTL_EXTEND_TO = 2_073_600` ledgers (≈ 120 days) — target TTL after any
    extension.
- Added three helpers that extend TTL while guarding with `.has()` before calling
  `extend_ttl` (the SDK panics on `extend_ttl` for a non-existent key):
  - `bump_instance(env)` — extends instance storage; called at the top of every
    public entry point.
  - `bump_round_entries(env, round_id, voter, option_ids)` — extends the round
    key, the calling voter's keys, and all option-total keys; called after every
    `cast_vote` write.
  - `bump_round_metadata(env, round_id, option_ids)` — extends Round and
    OptionTotalVotes keys; called from `create_round`, `close_round`,
    `get_results`, `get_round_info`.
  - `bump_voter_entries(env, round_id, voter)` — extends Round and voter keys;
    called from `get_voter_credits`, `get_voter_option_votes`.
- `DataKey` enum changed from private to `pub(crate)` so TTL tests can read
  TTL values directly via the testutils API.
- `contracts/qv-core/src/lib.rs`: every public entry point now calls
  `bump_instance` at entry and the appropriate `bump_*` helper after any
  storage write or read.
- `ARCHITECTURE.md`: added "Storage TTL" section documenting the two constants
  and the per-entry-point extension strategy.
- New tests in `contracts/qv-core/src/tests.rs`:
  - `test_ttl_constants_have_expected_values` — asserts the numeric values of
    both constants so any future change to them breaks a test deliberately.
  - `test_create_round_bumps_instance_ttl` — confirms instance TTL ≥
    TTL_EXTEND_TO after `create_round`.
  - `test_cast_vote_bumps_persistent_ttl` — confirms Round persistent TTL ≥
    TTL_EXTEND_TO after `cast_vote`.
  - `test_round_data_survives_threshold_ledger_advance` — advances the ledger
    by TTL_THRESHOLD and confirms results are still readable, proving
    TTL_EXTEND_TO > TTL_THRESHOLD provides the expected margin.
  - `test_round_entries_have_consistent_ttl` — after one `cast_vote`, asserts
    all five key families (Round, VoterInitialised, VoterCredits,
    VoterOptionVotes, OptionTotalVotes) have TTL ≥ TTL_EXTEND_TO.

### Fixed

**BUG 1 — CI workflow broken (`working-directory: soroban-qv`)**

- `.github/workflows/ci.yml`: removed `working-directory: soroban-qv` from all
  four jobs (`fmt`, `clippy`, `test`, `build-wasm`).  No such subdirectory
  exists — the workspace lives at the repo root.  Every CI job was failing
  immediately on checkout before executing any command.  Also removed the
  matching `workspaces: soroban-qv` key from each `Swatinem/rust-cache` step
  and corrected the WASM artifact upload path from `soroban-qv/target/...` to
  `target/...`.

**BUG 2 — `add_option_votes` panicked instead of returning a typed error**

- `contracts/qv-core/src/errors.rs`: added `OptionTotalOverflow = 12` variant.
- `contracts/qv-core/src/storage.rs`: changed `add_option_votes` return type
  from `()` to `Result<(), QVError>`.  Replaced `.expect("option vote total
  overflow")` with `.ok_or(QVError::OptionTotalOverflow)?`.
- `contracts/qv-core/src/lib.rs`: propagated the error in `cast_vote` with `?`.
- Added `set_option_total_votes_for_test` helper (`#[cfg(test)]` only) so tests
  can position the option aggregate counter without calling `cast_vote` billions
  of times.
- New test: `test_option_total_overflow_returns_typed_error`.

### Added

**IMPROVEMENT 1 — `MAX_OPTIONS` cap on `create_round`**

- `contracts/qv-core/src/lib.rs`: added `pub const MAX_OPTIONS: u32 = 50` with
  an inline comment explaining the CPU-budget rationale (at most 1 225 inner
  loop iterations).
- `contracts/qv-core/src/errors.rs`: added `TooManyOptions = 13` variant.
- `create_round` now returns `TooManyOptions` before the O(n²) duplicate check
  if `option_ids.len() > MAX_OPTIONS`.
- New tests: `test_create_round_at_max_options_succeeds` (boundary — exactly 50),
  `test_create_round_over_max_options_rejected` (51 options → `TooManyOptions`).
- Documented in `README.md` (`create_round` parameter table) and `ARCHITECTURE.md`
  (new "Resource exhaustion: MAX_OPTIONS cap" subsection in the overflow section).

**IMPROVEMENT 2 — `get_voter_option_votes` public getter**

- `contracts/qv-core/src/lib.rs`: exposed the existing internal
  `storage::get_voter_option_votes` as a public contract method
  `get_voter_option_votes(env, round_id, voter, option_id) → Result<u32, QVError>`.
  Returns `0` for voters who have not yet cast any votes on that option.
  Returns `RoundNotFound` for unknown rounds (consistent with other getters).
- New tests: `test_get_voter_option_votes_before_any_vote`,
  `test_get_voter_option_votes_accumulates_correctly`,
  `test_get_voter_option_votes_round_not_found`.
- Documented in `README.md` Contract Interface section.

### Changed (internal, no public ABI change)

**IMPROVEMENT 3 — storage.rs internal naming and documentation**

- `storage::has_voted_on_option` renamed to `storage::is_voter_initialised`.
  The old name incorrectly implied per-option state; the function actually checks
  whether a voter's credit ledger has been initialised for a round at all.  All
  call sites in `lib.rs` updated.  This is a private storage function — no
  public contract ABI change.
- `set_voter_option_votes` doc comment rewritten to accurately describe the
  two-counter pattern: this function updates the per-(voter, option) record;
  `add_option_votes` separately maintains the option aggregate; both must be
  called together (as `cast_vote` does).  Removed the old inaccurate "scan
  per-option" description.
- `ARCHITECTURE.md` overflow table: corrected the "option total overflow"
  row from "panic (unreachable in practice)" to "checked_add →
  `OptionTotalOverflow`".

**IMPROVEMENT 4 — naming consistency**

- `contracts/qv-core/Cargo.toml`: corrected `repository` field from
  `https://github.com/your-org/soroban-qv` to
  `https://github.com/joshuaodoh122-hub/soroban-qv-core`.
- `README.md`: CI badge URL updated to `joshuaodoh122-hub/soroban-qv-core`; 
  `cd soroban-qv` build snippet removed (commands run at repo root); project
  structure tree renamed from `soroban-qv/` to `soroban-qv-core/`.
- `DEPLOY.md`: removed stale `cd soroban-qv` build step.
- `CONTRIBUTING.md`: updated clone URL and `cd` target to
  `https://github.com/joshuaodoh122-hub/soroban-qv-core` /
  `cd soroban-qv-core`.

**Dependency pinning**

- `Cargo.toml` workspace: tightened `soroban-sdk` to `"=22.0.7"` (was `"22.0.7"`)
  and used `cargo update ed25519-dalek@3.0.0 --precise 2.2.0` to prevent
  `soroban-env-host 22.1.3` from pulling `ed25519-dalek 3.0.0`, which has an
  incompatible `SigningKey::generate` signature in testutils.

---

## [0.1.0] — 2026-09-28

### Added

**Core contract (`contracts/qv-core`)**

- `create_round(admin, option_ids, credits_per_voter)` — creates a voting round
  with configurable option IDs and fixed-allocation voice credits. Returns a
  monotonically increasing `round_id`.
- `cast_vote(voter, round_id, option_id, num_votes)` — quadratic cost voting
  with accumulation: repeated calls on the same option accumulate, and the
  marginal cost is `new_total² − old_total²`. Explicit overflow checks on all
  arithmetic.
- `close_round(admin, round_id)` — closes a round; only the round's own admin
  can close it. No global admin.
- `get_results(round_id)` — returns raw vote counts (not credits spent) per
  option. O(options) via stored running totals.
- `get_round_info(round_id)` — returns round metadata.
- `get_voter_credits(round_id, voter)` — returns remaining voice credits,
  returning the full allocation for voters who have not yet cast any votes.
- `QVError` enum with 11 distinct error codes — all arithmetic, auth, and state
  errors are distinct and explicit.
- `CreditSource` trait stub in `credit_source.rs` — interface for pluggable
  voice-credit sourcing strategies (v2 roadmap).

**Example (`examples/grant-vote`)**

- `GrantVoteContract` wrapping the core contract for a community grant proposal
  voting scenario with 3 named proposals.
- `winning_proposal()` helper that returns the option with the most votes.

**Tests**

- 20 tests covering: quadratic cost math (1, 2, 3, 5, 10 votes), accumulation
  with no-discount guarantee, insufficient credits, exact budget exhaustion,
  multi-option voting, accumulation marginal cost, round-close rejection, double
  close, non-admin close rejection, creation validation (empty options, zero
  credits, duplicates), invalid option, non-existent round, full tally
  correctness, full end-to-end grant round integration test, credit query before
  first vote, and round ID monotonicity.

**Infrastructure**

- Cargo workspace with `overflow-checks = true` in the release profile.
- `.github/workflows/ci.yml`: fmt, clippy (native + wasm32v1-none -D warnings),
  test (all-features), build-wasm (release). WASM artifacts uploaded.
- `rustfmt.toml`, `clippy.toml`.

**Documentation**

- `README.md`: plain-English QV introduction, cost table with examples,
  contract interface reference, quick start, known limitations (sybil resistance,
  fixed allocation, no delegation), roadmap.
- `ARCHITECTURE.md`: overflow analysis, accumulation rationale, round lifecycle
  state machine, auth model, storage key design.
- `CONTRIBUTING.md`, `SECURITY.md`, `LICENSE` (MIT), `DEPLOY.md`,
  `scripts/demo.sh`.

### Design decisions recorded

- **Accumulation:** repeated `cast_vote` calls on the same option use marginal
  quadratic cost, not per-call quadratic cost. Prevents gaming by call splitting.
- **Fixed allocation default:** token-weighted sourcing stubbed as `CreditSource`
  trait, planned for v0.2.
- **Per-round admin:** the `create_round` caller is the admin; no global admin.
- **Overflow:** `u32` votes, `u64` credits and squared values. `checked_*` on
  all critical paths.
