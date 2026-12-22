#!/usr/bin/env bash
# scripts/demo.sh
#
# Full end-to-end demo of soroban-qv-core on Stellar testnet.
#
# What this script does:
#   1.  Checks prerequisites (stellar CLI, network reachability).
#   2.  If CONTRACT_ID is not set: generates a funded deployer key, builds the
#       WASM and deploys the contract, then sets CONTRACT_ID automatically.
#   3.  Generates three voter accounts and funds them via friendbot.
#   4.  Creates a 3-option voting round (100 credits per voter).
#   5.  Each voter casts votes across multiple options.
#   6.  Verifies credit balances for Alice, Bob and Carol.
#   7.  Verifies intermediate results.
#   8.  Closes the round.
#   9.  Verifies that a post-close vote is rejected with RoundNotOpen.
#   10. Reads and verifies the final tally.
#
# The script exits with a non-zero status if any step fails or if any
# expected value does not match.  Every check is an assertion — there are
# no warnings that allow execution to continue past a wrong result.
# Total assertions: 6 (3 credit balances, 1 intermediate tally,
#                      1 post-close rejection, 1 final tally).
#
# Prerequisites:
#   - Stellar CLI installed and on PATH.
#   - Network configured: `stellar network add testnet ...`
#     (or run with NETWORK=testnet; the script will configure it if absent)
#
# Usage (auto-deploy):
#   bash scripts/demo.sh
#
# Usage (pre-deployed contract):
#   export CONTRACT_ID="C..."
#   bash scripts/demo.sh

set -euo pipefail

# ─── Colour helpers ────────────────────────────────────────────────────────────
RED='\033[0;31m'
GREEN='\033[0;32m'
CYAN='\033[0;36m'
NC='\033[0m'

info()    { echo -e "${CYAN}[demo]${NC} $*"; }
success() { echo -e "${GREEN}[ok]${NC}   $*"; }
die()     { echo -e "${RED}[error]${NC} $*" >&2; exit 1; }

# Assertion counter — incremented by assert_eq and assert_match.
ASSERTIONS=0

# Assert that two values are equal; die with a message if not.
assert_eq() {
    local label="$1" expected="$2" actual="$3"
    ASSERTIONS=$((ASSERTIONS + 1))
    if [[ "$actual" == "$expected" ]]; then
        success "$label: $actual"
    else
        die "$label: expected '$expected', got '$actual'"
    fi
}

# Assert that a string matches an extended-regex pattern; die if not.
assert_match() {
    local label="$1" pattern="$2" actual="$3"
    ASSERTIONS=$((ASSERTIONS + 1))
    if echo "$actual" | grep -qE "$pattern"; then
        success "$label"
    else
        die "$label: pattern '$pattern' not found in: $actual"
    fi
}

# ─── Prerequisites ─────────────────────────────────────────────────────────────
info "Checking prerequisites..."

command -v stellar >/dev/null 2>&1 \
    || die "stellar CLI not found. Install: https://developers.stellar.org/docs/tools/developer-tools/cli/install-and-setup"

NETWORK="${NETWORK:-testnet}"

# Configure testnet network entry if it is not already present.
if ! stellar network ls 2>/dev/null | grep -q "^$NETWORK$"; then
    info "Configuring network: $NETWORK"
    stellar network add "$NETWORK" \
        --rpc-url https://soroban-testnet.stellar.org \
        --network-passphrase "Test SDF Network ; September 2015" 2>/dev/null
fi

info "Using network: $NETWORK"

# ─── Auto-deploy when CONTRACT_ID is not provided ─────────────────────────────
if [[ -z "${CONTRACT_ID:-}" ]]; then
    info ""
    info "=== CONTRACT_ID not set: building and deploying ==="

    # Locate the workspace root (the directory containing Cargo.toml with [workspace]).
    SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    WORKSPACE_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

    info "Building WASM (release)..."
    cargo build \
        --manifest-path "$WORKSPACE_ROOT/Cargo.toml" \
        --target wasm32v1-none \
        --release \
        -p soroban-qv-core \
        2>/dev/null

    WASM_PATH="$WORKSPACE_ROOT/target/wasm32v1-none/release/soroban_qv_core.wasm"
    [[ -f "$WASM_PATH" ]] || die "WASM not found at $WASM_PATH after build"
    success "WASM built: $WASM_PATH"

    # Generate a fresh deployer key and fund it.
    info "Generating deployer key..."
    stellar keys generate demo-deployer --network "$NETWORK" --fund --overwrite \
        2>/dev/null
    DEPLOYER_ADDR=$(stellar keys address demo-deployer 2>/dev/null)
    success "Deployer: $DEPLOYER_ADDR"

    info "Deploying contract..."
    CONTRACT_ID=$(stellar contract deploy \
        --wasm "$WASM_PATH" \
        --source demo-deployer \
        --network "$NETWORK" \
        2>/dev/null | grep -E '^C[A-Z0-9]{55}$' | tail -1)

    [[ -n "$CONTRACT_ID" ]] || die "contract deploy produced no contract ID"
    success "Deployed contract: $CONTRACT_ID"
fi

info "Contract ID: $CONTRACT_ID"

# ─── Generate voter identities ────────────────────────────────────────────────
info ""
info "=== Step 1: Generate and fund voter accounts ==="

for VOTER in alice bob carol; do
    info "Generating key: demo-$VOTER"
    # --fund asks friendbot directly; secret key is never printed.
    stellar keys generate "demo-$VOTER" --network "$NETWORK" --fund --overwrite \
        2>/dev/null
done

ALICE=$(stellar keys address demo-alice 2>/dev/null)
BOB=$(stellar keys address demo-bob 2>/dev/null)
CAROL=$(stellar keys address demo-carol 2>/dev/null)
ADMIN="$ALICE"   # Alice is also the admin

success "Alice: $ALICE"
success "Bob:   $BOB"
success "Carol: $CAROL"

# ─── Create round ─────────────────────────────────────────────────────────────
info ""
info "=== Step 2: Create voting round (3 options, 100 credits/voter) ==="

ROUND_ID=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-alice \
    --network "$NETWORK" \
    -- create_round \
    --admin "$ADMIN" \
    --option_ids '[1, 2, 3]' \
    --credits_per_voter 100 \
    2>/dev/null | tr -d '"' | tr -d ' ')

[[ -n "$ROUND_ID" ]] || die "create_round returned empty output"
success "Round created with ID: $ROUND_ID"

# ─── Cast votes ───────────────────────────────────────────────────────────────
info ""
info "=== Step 3: Cast votes ==="

info "Alice: 7 votes on option 2 (cost: 49 credits)"
stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-alice \
    --network "$NETWORK" \
    -- cast_vote \
    --voter "$ALICE" \
    --round_id "$ROUND_ID" \
    --option_id 2 \
    --num_votes 7 \
    2>/dev/null

info "Alice: 1 vote on option 1 (cost: 1 credit)"
stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-alice \
    --network "$NETWORK" \
    -- cast_vote \
    --voter "$ALICE" \
    --round_id "$ROUND_ID" \
    --option_id 1 \
    --num_votes 1 \
    2>/dev/null

info "Bob: 5 votes on option 2 (cost: 25 credits)"
stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-bob \
    --network "$NETWORK" \
    -- cast_vote \
    --voter "$BOB" \
    --round_id "$ROUND_ID" \
    --option_id 2 \
    --num_votes 5 \
    2>/dev/null

info "Bob: 5 votes on option 3 (cost: 25 credits)"
stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-bob \
    --network "$NETWORK" \
    -- cast_vote \
    --voter "$BOB" \
    --round_id "$ROUND_ID" \
    --option_id 3 \
    --num_votes 5 \
    2>/dev/null

info "Carol: 3 votes on option 3 (cost: 9 credits) — first call"
stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-carol \
    --network "$NETWORK" \
    -- cast_vote \
    --voter "$CAROL" \
    --round_id "$ROUND_ID" \
    --option_id 3 \
    --num_votes 3 \
    2>/dev/null

info "Carol: 4 more votes on option 3 (marginal cost: 7²−3²=40) — demonstrates accumulation"
stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-carol \
    --network "$NETWORK" \
    -- cast_vote \
    --voter "$CAROL" \
    --round_id "$ROUND_ID" \
    --option_id 3 \
    --num_votes 4 \
    2>/dev/null

# ─── Verify credit balances ────────────────────────────────────────────────────
info ""
info "=== Step 4: Verify credit balances ==="

# Read-only calls still need --source for the fee account.
ALICE_CREDITS=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-alice \
    --network "$NETWORK" \
    --send=no \
    -- get_voter_credits \
    --round_id "$ROUND_ID" \
    --voter "$ALICE" \
    2>/dev/null | tr -d '"' | tr -d ' ')

# Alice spent 49 (7 votes on opt 2) + 1 (1 vote on opt 1) = 50. Remaining: 50.
assert_eq "Alice remaining credits" "50" "$ALICE_CREDITS"

BOB_CREDITS=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-bob \
    --network "$NETWORK" \
    --send=no \
    -- get_voter_credits \
    --round_id "$ROUND_ID" \
    --voter "$BOB" \
    2>/dev/null | tr -d '"' | tr -d ' ')

# Bob spent 25 (5 votes on opt 2) + 25 (5 votes on opt 3) = 50. Remaining: 50.
assert_eq "Bob remaining credits" "50" "$BOB_CREDITS"

CAROL_CREDITS=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-carol \
    --network "$NETWORK" \
    --send=no \
    -- get_voter_credits \
    --round_id "$ROUND_ID" \
    --voter "$CAROL" \
    2>/dev/null | tr -d '"' | tr -d ' ')

# Carol spent 9 (3 votes) + 40 (4 more, 7²−3²) = 49. Remaining: 51.
assert_eq "Carol remaining credits" "51" "$CAROL_CREDITS"

# ─── Intermediate results ──────────────────────────────────────────────────────
info ""
info "=== Step 5: Intermediate results ==="

RESULTS_OPEN=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-alice \
    --network "$NETWORK" \
    --send=no \
    -- get_results \
    --round_id "$ROUND_ID" \
    2>/dev/null | tr -d ' ')

info "Raw results: $RESULTS_OPEN"
assert_eq "Open-round results" "[[1,1],[2,12],[3,12]]" "$RESULTS_OPEN"

# ─── Close round ──────────────────────────────────────────────────────────────
info ""
info "=== Step 6: Close the round ==="

stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-alice \
    --network "$NETWORK" \
    -- close_round \
    --admin "$ADMIN" \
    --round_id "$ROUND_ID" \
    2>/dev/null

success "Round $ROUND_ID closed."

# ─── Verify post-close vote rejected ──────────────────────────────────────────
info ""
info "=== Step 7: Verify voting is rejected after close ==="

# The contract returns QVError::RoundNotOpen (discriminant 5).
# The CLI renders this as: Error(Contract, #5)
LATE_OUTPUT=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-bob \
    --network "$NETWORK" \
    -- cast_vote \
    --voter "$BOB" \
    --round_id "$ROUND_ID" \
    --option_id 1 \
    --num_votes 1 \
    2>&1 || true)

# Accept either the human-readable name or the numeric discriminant.
assert_match "Post-close vote rejected with RoundNotOpen (error #5)" \
    "RoundNotOpen|Contract, #5" "$LATE_OUTPUT"

# ─── Final results ─────────────────────────────────────────────────────────────
info ""
info "=== Step 8: Final results ==="

RESULTS_FINAL=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source demo-alice \
    --network "$NETWORK" \
    --send=no \
    -- get_results \
    --round_id "$ROUND_ID" \
    2>/dev/null | tr -d ' ')

info "Raw results: $RESULTS_FINAL"
assert_eq "Final results" "[[1,1],[2,12],[3,12]]" "$RESULTS_FINAL"

echo ""
echo "────────────────────────────────────────"
echo "  Final vote tally for round $ROUND_ID"
echo "────────────────────────────────────────"
echo "  Option 1 (Proposal A):   1 vote  (Alice)"
echo "  Option 2 (Proposal B):  12 votes (Alice×7 + Bob×5)"
echo "  Option 3 (Proposal C):  12 votes (Bob×5 + Carol×7)"
echo "────────────────────────────────────────"
echo ""
success "Demo complete. $ASSERTIONS assertions passed. Contract: $CONTRACT_ID  Round: $ROUND_ID"
