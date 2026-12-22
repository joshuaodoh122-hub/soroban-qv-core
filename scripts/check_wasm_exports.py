#!/usr/bin/env python3
"""
check_wasm_exports.py — verify that each WASM binary exports exactly its own
functions and no others.

Usage:
    python3 scripts/check_wasm_exports.py

Exits 0 on success, 1 on any mismatch (unexpected or missing exports).

Expected exports (function kind only; the ABI sentinel "_" is excluded from
the named-function check but its presence is verified):

  soroban_qv_core.wasm:
    cast_vote, close_round, create_round, get_results, get_round_info,
    get_voter_credits, get_voter_option_votes   (7 functions)

  grant_vote_example.wasm:
    close_grant_round, start_grant_round, vote, winning_proposal   (4 functions)

The sentinel "_" must be present in both.
"""

import sys
import os

WASM_DIR = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "target", "wasm32v1-none", "release",
)

EXPECTED = {
    "soroban_qv_core.wasm": {
        "cast_vote",
        "close_round",
        "create_round",
        "get_results",
        "get_round_info",
        "get_voter_credits",
        "get_voter_option_votes",
    },
    "grant_vote_example.wasm": {
        "close_grant_round",
        "start_grant_round",
        "vote",
        "winning_proposal",
    },
}


def parse_exports(path):
    """Return (sentinel_present, set_of_named_function_exports)."""
    with open(path, "rb") as f:
        data = f.read()

    magic = b"\x00asm"
    if data[:4] != magic:
        raise ValueError(f"{path}: not a WASM binary (bad magic)")

    i = 8  # skip 4-byte magic + 4-byte version
    named = set()
    sentinel_present = False

    while i < len(data):
        sec_id = data[i]; i += 1
        # Read LEB128 section size
        size = 0; shift = 0
        while True:
            b = data[i]; i += 1
            size |= (b & 0x7F) << shift
            shift += 7
            if not (b & 0x80):
                break
        sec_start = i

        if sec_id == 7:  # Export section
            count = 0; shift2 = 0
            while True:
                b = data[i]; i += 1
                count |= (b & 0x7F) << shift2
                shift2 += 7
                if not (b & 0x80):
                    break
            for _ in range(count):
                nlen = data[i]; i += 1
                name = data[i : i + nlen].decode("utf-8", "replace")
                i += nlen
                kind = data[i]; i += 1
                # Read LEB128 index (consume but discard)
                idx = 0; shift3 = 0
                while True:
                    b = data[i]; i += 1
                    idx |= (b & 0x7F) << shift3
                    shift3 += 7
                    if not (b & 0x80):
                        break
                if kind == 0:  # function export
                    if name == "_":
                        sentinel_present = True
                    else:
                        named.add(name)
            break
        else:
            i = sec_start + size

    return sentinel_present, named


def main():
    ok = True

    for filename, expected_set in EXPECTED.items():
        path = os.path.join(WASM_DIR, filename)
        if not os.path.exists(path):
            print(f"MISSING  {filename}: file not found at {path}")
            ok = False
            continue

        try:
            sentinel, actual = parse_exports(path)
        except Exception as e:
            print(f"ERROR    {filename}: {e}")
            ok = False
            continue

        if not sentinel:
            print(f"FAIL     {filename}: Soroban ABI sentinel '_' not exported")
            ok = False

        unexpected = actual - expected_set
        missing    = expected_set - actual

        if unexpected:
            for name in sorted(unexpected):
                print(f"FAIL     {filename}: unexpected export '{name}'")
            ok = False

        if missing:
            for name in sorted(missing):
                print(f"FAIL     {filename}: missing expected export '{name}'")
            ok = False

        if not unexpected and not missing and sentinel:
            names = ", ".join(sorted(actual))
            print(f"OK       {filename}: {len(actual)} exports ({names})")

    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
