#!/usr/bin/env bash
# scripts/check_claims.sh
#
# Verifies that every file and test name referenced in docs/claims-audit.md
# actually exists.  Exits 1 if any reference is broken.
#
# Checks performed:
#   1. Every bare filename mentioned in the "Referenced file / test" column
#      (e.g. `contracts/qv-core/src/tests.rs`) exists on disk relative to the
#      repo root.
#   2. Every test function name of the form `test_<name>` mentioned in the
#      audit exists in contracts/qv-core/src/tests.rs.
#
# Usage (from repo root):
#   bash scripts/check_claims.sh

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

FAIL=0
PASS=0

die_check() { echo -e "${RED}[FAIL]${NC} $*"; FAIL=$((FAIL+1)); }
ok_check()  { echo -e "${GREEN}[ok]${NC}   $*"; PASS=$((PASS+1)); }

# Locate repo root (the directory containing this script's parent).
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

AUDIT_FILE="$REPO_ROOT/docs/claims-audit.md"
TESTS_FILE="$REPO_ROOT/contracts/qv-core/src/tests.rs"

[[ -f "$AUDIT_FILE" ]] || { echo "docs/claims-audit.md not found"; exit 1; }
[[ -f "$TESTS_FILE" ]] || { echo "contracts/qv-core/src/tests.rs not found"; exit 1; }

# ── 1. Check that every referenced file exists ────────────────────────────────
# Extract backtick-quoted paths that look like file paths (contain / or .)
# and are not URLs.
echo "=== Checking file references ==="
while IFS= read -r path; do
    # Skip empty, URLs, function names (no slash, no dot-extension pattern)
    [[ -z "$path" ]] && continue
    [[ "$path" == http* ]] && continue
    # Must contain a / to be a file path
    [[ "$path" != */* ]] && continue
    # Skip if it looks like a Rust path (::) rather than a filesystem path
    [[ "$path" == *::* ]] && continue

    if [[ -e "$REPO_ROOT/$path" ]]; then
        ok_check "file exists: $path"
    else
        die_check "file missing: $path"
    fi
done < <(grep -oP '`[^`]+`' "$AUDIT_FILE" | tr -d '`' | sort -u)

# ── 2. Check that every test_* function name exists in tests.rs ───────────────
echo ""
echo "=== Checking test names ==="
while IFS= read -r test_name; do
    [[ -z "$test_name" ]] && continue
    if grep -q "fn ${test_name}(" "$TESTS_FILE"; then
        ok_check "test exists: $test_name"
    else
        die_check "test missing: $test_name (not found in contracts/qv-core/src/tests.rs)"
    fi
done < <(grep -oP '`test_[a-z0-9_]+`' "$AUDIT_FILE" | tr -d '`' | sort -u)

# ── Summary ───────────────────────────────────────────────────────────────────
echo ""
echo "Passed: $PASS   Failed: $FAIL"
if [[ $FAIL -gt 0 ]]; then
    echo -e "${RED}check_claims FAILED${NC}" >&2
    exit 1
else
    echo -e "${GREEN}check_claims passed${NC}"
fi
