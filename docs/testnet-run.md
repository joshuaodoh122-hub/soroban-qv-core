# Testnet Run Record

**Date:** 2026-12-22  
**Network:** Stellar Testnet (`Test SDF Network ; September 2015`)  
**Commit:** `688a791395b08bcc1896d086645301632aaf27fb`  
**Script:** `scripts/demo.sh` (exit status 0, all assertions passed)

---

## Build

| Item | Value |
|------|-------|
| Crate | `soroban-qv-core v0.1.0` |
| WASM file | `target/wasm32v1-none/release/soroban_qv_core.wasm` |
| WASM size | 24 K |
| SHA-256 | `763ff6f36d98d458c795f3bb5698277cdcc6fc530edcd4706a11ae7afa249e5f` |

---

## Accounts

New testnet-only keypairs generated for this run; funded by friendbot. No
secret keys are recorded here or in the repository.

| Alias | Public key |
|-------|-----------|
| deployer | `GCNYCRDFFUBPATLRZK36V4C6PGN3ECVY2MFJKOVEFCQHYJDVRGMNSH2I` |
| alice (admin) | `GBBOXLU2NCCTUY5KDEQJ6UEHYOS5GZRTAKYX5JCKMMJUMNMJH3M6MP6L` |
| bob | `GB2W7V2NWBJELNJYFWBFBHIHRBAGXPVU4LCRD3FGTISWCEDKEHR4GYVG` |
| carol | `GANNQSU4RZ2LIEDGU5XVZRROP27LGPDSWMOKI63TN7MR53GE6KFKVQCV` |

**Friendbot funding transactions:**

| Account | Transaction hash |
|---------|-----------------|
| deployer | `76a97d0a96c096931978b6821876a1da14438fa07b295c981d23be1b14c1a297` |
| alice | `81d07a394f04f003138900a8895912b0a40c9b5d0fad3ab2771acc972be48cdd` |
| bob | `caa890997c20c9695bcdeb1921fc6a4eaccfdfe0e6a3db35d8eca2991ebf2112` |
| carol | `026db3f32a83f89b8d65eac1b1d2b6b7625af94b47d05d1777387833f3c2230f` |

---

## Contract

| Item | Value |
|------|-------|
| Contract ID | `CDBNV5Z7ROBPNJSY2I4YPDGFZXKNZ6VH6Z5M6TZWCQQXW5HV23ZKBRZ4` |
| stellar.expert | <https://stellar.expert/explorer/testnet/contract/CDBNV5Z7ROBPNJSY2I4YPDGFZXKNZ6VH6Z5M6TZWCQQXW5HV23ZKBRZ4> |

---

## Transactions

Each row links to stellar.expert on testnet.

| Step | Description | Transaction hash |
|------|-------------|-----------------|
| 1 | Upload WASM | [`6f53a514…`](https://stellar.expert/explorer/testnet/tx/6f53a5149d5e9b6bfd40deb3b2b4974aae9807a5071fd9e1d0e37241345ee878) |
| 2 | Deploy contract | [`cbcf4caa…`](https://stellar.expert/explorer/testnet/tx/cbcf4caa5f04f1e229e6d6328f0cae7502fbd527a1a592254c4f93eab4533542) |
| 3 | `create_round` (3 options, 100 credits/voter) | [`07b5d9a1…`](https://stellar.expert/explorer/testnet/tx/07b5d9a1c5c6c7dc61bc7be4b24fdfa9c84c2fd791978ada03289ae4864f3d7d) |
| 4 | `cast_vote` Alice: 7 votes, option 2 (cost 49) | [`17d6c5fd…`](https://stellar.expert/explorer/testnet/tx/17d6c5fd164f87f63108259a84e3c9440c9fb64fab2153d130efa02ad04944fa) |
| 5 | `cast_vote` Alice: 1 vote, option 1 (cost 1) | [`648db46e…`](https://stellar.expert/explorer/testnet/tx/648db46e787d2b5277c10821a328044c9464aabd6a54cec08752e099a20f38b5) |
| 6 | `cast_vote` Bob: 5 votes, option 2 (cost 25) | [`9fc469f8…`](https://stellar.expert/explorer/testnet/tx/9fc469f8c08ef5719f784f11ec176e9b30e265e4536237b8af856da17b3548bd) |
| 7 | `cast_vote` Bob: 5 votes, option 3 (cost 25) | [`dd53e178…`](https://stellar.expert/explorer/testnet/tx/dd53e1785a668b0a850cc17b6e7de04c9c0a1abf5ea8c818365d9671b699b09d) |
| 8 | `cast_vote` Carol: 3 votes, option 3 (cost 9) | [`9efe0524…`](https://stellar.expert/explorer/testnet/tx/9efe05245f66444f515d0e0fd147e315b8b39e2a31e8c9a948e6e4a6198fff2c) |
| 9 | `cast_vote` Carol: +4 votes, option 3 (cost 40, accumulation: 7²−3²) | [`c447c0aa…`](https://stellar.expert/explorer/testnet/tx/c447c0aa68d6dad7e2e80f78b27ad3c93c7d2929175f37f97cc4553156f28697) |
| 10 | `close_round` | [`46828365…`](https://stellar.expert/explorer/testnet/tx/4682836571c14c5561f33c929531cf79df3e02cea232a68a8cc667a715a9dec8) |
| 11 | Late `cast_vote` (Bob) — rejected | simulation only; no tx submitted (simulation fails with `Error(Contract, #5)` = `RoundNotOpen`) |

---

## Results

Round 0, read via `get_results` after `close_round`:

| Option | Description | Total votes |
|--------|-------------|-------------|
| 1 | Proposal A | 1 (Alice) |
| 2 | Proposal B | 12 (Alice×7 + Bob×5) |
| 3 | Proposal C | 12 (Bob×5 + Carol×7) |

Raw response from contract: `[[1,1],[2,12],[3,12]]`

### Credit accounting

| Voter | Credits spent | Remaining | Breakdown |
|-------|--------------|-----------|-----------|
| Alice | 50 | 50 | 49 (7 votes opt 2) + 1 (1 vote opt 1) |
| Bob | 50 | 50 | 25 (5 votes opt 2) + 25 (5 votes opt 3) |
| Carol | 49 | 51 | 9 (3 votes opt 3) + 40 (4 more votes, 7²−3²=49−9) |

---

## Script exit status

```
[ok] Alice remaining credits: 50
[ok] Carol remaining credits: 51
[ok] Open-round results: [[1,1],[2,12],[3,12]]
[ok] Round 0 closed.
[ok] Post-close vote correctly rejected with RoundNotOpen (error #5).
[ok] Final results: [[1,1],[2,12],[3,12]]
[ok] Demo complete.
```

Exit status: `0`
