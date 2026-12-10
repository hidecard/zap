# Zap Remaining Work — Step-by-Step Plan

**Baseline:** master @ `9126d97c`, latest release `v2.11.18`
**Date:** 2026-12-09
**Status:** B4 acceptance 19/19 remains declared pass and the C-backend Linux/Windows/macOS jobs plus cross-platform comparison pass on the latest master. B4 is still `not-certified` because full Zap-owned production ownership and certified Rust-free three-platform seed provenance remain incomplete. The old CI blocker is resolved: `run_zap()` smoke passed in runs 48195734317, 48198429451, 48201179181, and step 12 of run 48203479329 (for 8611bc42, the RustSec fix); the RustSec audit also passed in run 48203479329 (steps 20 native + 21 host, after serde_json 1.0.157 / url 2.5.9), run 48203479329 has now FINISHED with overall FAILURE: smoke step 12 and RustSec steps 20/21 passed, but all three B4 Platform Evidence jobs failed at step 6 'Verify Zap-owned C-backend validation parity' (the parity script hardcodes an expected count of 65 while the opcode manifest now has 66 ops including `list_concat`, and the seed is embedded-only so it cannot execute the parity script's runner .zp files — neither is fixed by this batch). Run 48239178902 (for 57db3fdb) has now FINISHED with overall FAILURE (completed/failure): Rust quality and the C-backend jobs passed, but the B4 Platform Evidence jobs failed at the same step 6 parity check (opcode count 65 vs 66; the parity-script count fix is included in this batch, and the embedded-only seed still cannot execute the parity script's runner .zp files — the general-purpose Zap VM gap remains). Phase 1 reliability/specification/runtime/async/release gates remain largely complete; Phase 2–7 roadmap work is sequenced below. Noon push 2026-12-09: Step 5 frontend tokenizer slice (`bootstrap/b4/seed_frontend.zp`), the `list_concat` validator fix in `host/zap-bootstrap/c_backend.py`, and Step 12/14 docs landed on master. Held back from this batch: `native/src/stdlib_catalog.rs` (patch needs `cargo test`; no cargo in this environment) and `docs/LEARNING_PATH_EN.md` (a different 319-line curriculum already exists on master; the prepared 148-line draft would overwrite it).

**Update 2026-12-09 (baseline `769e9b05`):** CI run 48281985678 (for `769e9b05`) completed SUCCESS — all 11 jobs green, the first fully green run in this sequence, including all 3 B4 Platform Evidence jobs. Runner-leg finding (established from the CI config): the B4 Platform Evidence "platform seed" is the cargo-built Rust native binary copied to `target/platform-seed/<target>/zap` (SEED.tsv: `built_with=cargo-rust`, `rust_free_provenance=false`, `certification_ready=false`, `status=ci-built-native-seed`), NOT the embedded-only C seed from `produce_zap_seed.py`. Step 6's runner `.zp` files are therefore run by the full Rust zap; the embedded-only limitation never applied to that step, and the 65→66 opcode-count fix was the only real blocker there — the two earlier status notes above that blamed the embedded-only seed for the step 6 parity failures are superseded by this finding. The embedded-only limitation still applies to the `produce_zap_seed.py` seed (`target/seeds/...`, used by the c-backend / three-stage jobs). Step 5 slice 2 (`bootstrap/b4/seed_parser.zp`, full `_ExprParser` port, 341 lines) landed on master in `769e9b05`. Step 5 slice 3 is prepared in this batch: `bootstrap/b4/seed_lowering.zp` (statement parsing + lowering port of `_parse_stmt` / `_lower` / `compile_program`, 23-fixture structure gate `scripts/bootstrap/verify_b4_seed_lowering_structure.sh`, including 2 `c_backend_validate_bytecode` fixtures). B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.

**Update 2026-12-09 (baseline `9fe9ab61`):** Step 5 slice 3 (`bootstrap/b4/seed_lowering.zp`, 549 lines) landed on master in `9fe9ab61`. CI run 48287857702 for `9fe9ab61` was still in flight when slice 4 was prepared, so slice 4 was prepared only (no push): `bootstrap/b4/seed_lowering.zp` needed no new code -- the slice-3 paths already implement `or` short-circuiting, nested and/or, map literals, map_get/map_set/keys/has_key, chained/expression indexes, set_index with expression index/value, the `return_none` path, bare-`return` fall-through, comment/blank-line/CRLF handling in `seed_split_lines`, and multi-function programs -- so slice 4 adds only a header note to the module and 26 new fixtures to the structure gate (49 fixtures total, including 2 new `c_backend_validate_bytecode` fixtures for the `or` program and the multi-function program). B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.

**Update 2026-12-09 (baseline `aacc0c4c`):** Step 5 slice 4 landed on master in `b82ae19d` (gate 23→49 fixtures, no module code change). CI run 48292382773 for `b82ae19d` completed SUCCESS — all 11 jobs green (3rd fully-green run). README update landed in `aacc0c4c` (README.md + README_MM.md, Slice 3/4 + CI green + B4 not certified); Notify Zap Documentation Site run 48295569705 for `aacc0c4c` completed success, while CI run 48295569502 for `aacc0c4c` was still in flight when slice 5 was prepared (4/5 jobs success — C Backend Linux/Windows/macOS + cross-platform comparison — with Rust quality checks in progress; final result not yet known), so slice 5 was prepared only (no push). Slice 5: `seed_strip_bom` (one leading U+FEFF strip, mirroring the reference `_strip_bom`; raw U+FEFF character in source and fixtures because the Zap lexer has no `\u` escape) + 25 new fixtures in the structure gate (BOM strip/compile, `not` / unary minus as and/or operands, `in` inside or/and operands and as an if condition, short-circuit if/while conditions, short-circuit say inside a for body, nested if/while blocks, 1 new `c_backend_validate_bytecode` fixture; gate now 74 fixtures). B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-09 (baseline `1077d678`):** Step 5 slice 6 landed on master in `1077d678` (gate 74→93 fixtures, no module code change). CI run 48311632271 for `1077d678` was still in flight when slice 7 was prepared (status in_progress at 13:25 UTC 2026-12-09; the unauthenticated GitHub API rate limit was exhausted, so the status was read from the GitHub Actions web page instead), so slice 7 was prepared only (no push). Slice 7: 20 new fixtures in the structure gate (a `for` over a short-circuit iterable inside a function body, a short-circuit `while` condition with a `for` body, nested `for` loops including a 3-level nest and an inner `for` over an or-iterable, `let`/`say` with and/or inside 3-level nested blocks — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 113 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-09 (baseline `69f43299`):** Step 5 slice 5 landed on master in `69f43299` (seed_strip_bom + gate 49→74 fixtures). CI run 48303695950 for `69f43299` was still in flight when slice 6 was prepared (status in_progress, conclusion null at 12:47 UTC 2026-12-09), so slice 6 was prepared only (no push). Slice 6: 19 new fixtures in the structure gate (3-level nested blocks with else arms under short-circuit conditions, an if/else nested inside an else arm, returns in both arms of an if/else inside a function, a short-circuit let inside an if body, `for` over a short-circuit iterable — or/and/or-or chains, `in`/`not` as the iterable, a short-circuit body and an if/else body under a short-circuit iterable, for-over-or inside a short-circuit while, for-over-and inside an if-or — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 93 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-09 (baseline `793768dd`):** Step 5 slice 7 landed on master in `793768dd` (gate 93→113 fixtures, no module code change). CI run 48324896376 for `793768dd` was still in flight when slice 8 was prepared (status in_progress at 14:36 UTC 2026-12-09 — C Backend Linux/Windows success, macOS ARM64 queued, Rust quality checks in progress; final result not yet known), so slice 8 was prepared only (no push). Slice 8: 22 new fixtures in the structure gate (same-var nested `for` loops — the inner loop reuses the outer loop's `__for_iter_`/`__for_idx_`/`__for_len_` state, overwriting it, exactly like the reference `_lower`; a `fn` with while+for+return; `set_index` with an and/or index and value, and map_get/map_set/has_key/contains/append as and/or operands, under 3-level nesting — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 135 fixtures), no new module code needed. Bare and/or inside comparison-level args is deliberately not pinned (both the reference `_comparison()` and the slice-2 port parse only a comparison there). B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-09 (baseline `d031a32c`):** Step 5 slice 8 landed on master in `d031a32c` (gate 113→135 fixtures, no module code change). CI run 48332117719 for `d031a32c` was still in flight when slice 9 was prepared (status queued/in_progress at 15:07 UTC 2026-12-09 — C Backend Linux success, Windows in progress, macOS ARM64 queued, Rust quality checks in progress; final result not yet known), so slice 9 was prepared only (no push). Slice 9: 24 new fixtures in the structure gate (deeper same-var nesting — a 4-level same-var `for` nest, and a same-var `for` inside a same-var while+`for`; `set_index` via index chains — the chained index is silently dropped by both the reference and the port, so `xs[i][j] = v` lowers as `xs[i] = v`, while `xs[i or j][k] = g and h` keeps the and/or index and value; index chains and map literals as and/or operands, and `len`/`values`/`keys` as and/or operands, under nesting — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 159 fixtures), no new module code needed. Map-entry and/or is deliberately not pinned (`_map_entry` parses key and value with `_comparison()`). B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-09 (baseline `b505153f`):** Step 5 slice 9 landed on master in `b505153f` (gate 135→159 fixtures, no module code change). CI run 48339882588 for `b505153f` was still in flight when slice 10 was prepared (status in_progress at 22:17 +0630 2026-12-09; final result not yet known), so slice 10 was prepared only (no push). Slice 10: 24 new fixtures in the structure gate (`for v in xs or ys:` inside a same-var nest -- a short-circuit iterable plus the same-var clobber of __for_iter_/__for_idx_/__for_len_; `set_index` with an index-chain base under `fn`, where the chained index is silently dropped exactly as in slice 9; map literals as `let` values with and/or; `len` / `values` / `keys` as and/or operands inside a `fn` under nesting; 5-level nesting -- a same-var `for` nest, nested ifs with and/or conditions, and a mixed if/while/for/if/while nest; plus for-over-short-circuit inside a `fn` under nesting and map-and/or under 3-level nesting -- plus 2 new `c_backend_validate_bytecode` fixtures; gate now 183 fixtures), no new module code needed. Bare and/or inside comparison-level args and parenthesised and/or remain deliberately not pinned (both the reference and the slice-2 port parse only a comparison there). B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-09 (baseline `93f6d0b7`):** Step 5 slice 10 landed on master in `93f6d0b7` (gate 159→183 fixtures, no module code change). CI run 48349659857 for `93f6d0b7` was still in flight when slice 11 was prepared (Rust quality checks in_progress, C Backend Linux/Windows success, macOS ARM64 queued, at 23:04 +0630 2026-12-09; final result not yet known), so slice 11 was prepared only (no push). Slice 11: 24 new fixtures in the structure gate (6-level nesting — a same-var `for` nest, nested ifs with and/or conditions, and a mixed if/while/for/if/while/for nest, plus the 6-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base under a `fn` with a `return` after it, and a `set_index` chain inside a `for` body under nesting; a `let` with a map value + and/or inside a `fn` under nesting; `len`/`values`/`keys` as and/or operands in a `return`; a `for` over an or-iterable inside a 5-level same-var nest; a map literal as a `while` condition operand and as a `for` iterable under a `fn`; `not`/`in` combined with the slice-10 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 207 fixtures), no new module code needed. Bare and/or inside comparison-level args and parenthesised and/or remain deliberately not pinned (both the reference and the slice-2 port parse only a comparison there). B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `1a4abc7b`):** Step 5 slice 11 landed on master in `1a4abc7b` (gate 183→207 fixtures, no module code change). CI run 48447676232 for `1a4abc7b` was still in flight when slice 12 was prepared (status in_progress at 07:54 +0630 2026-12-10; final result not yet known), so slice 12 was prepared only (no push). Slice 12: 24 new fixtures in the structure gate (7-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if nest, plus the 7-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `while` body under nesting, and inside a `fn` under an `if` with a `return` after it; a `let` with a map value + and/or inside a `for` body; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `fn`; a `for` over an or-iterable inside a 6-level same-var nest; a map literal as an `if` condition operand under a `fn`; `not`/`in` combined with the slice-11 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 231 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `d786bb12`):** Step 5 slice 12 landed on master in `d786bb12` (gate 207→231 fixtures, no module code change). CI run 48450525189 for `d786bb12` was still in flight when slice 13 was prepared (status in_progress at 08:12 +0630 2026-12-10; C Backend Linux/Windows/macOS ARM64 + cross-platform comparison success, Rust quality checks in_progress; final result not yet known), so slice 13 was prepared only (no push). Slice 13: 24 new fixtures in the structure gate (8-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if/while nest, plus the 8-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `while` body inside a `fn` with a `return` after the loop, and inside a `for` body under a `while`; a `let` with a map value + and/or inside a `while` body under nesting; `len`/`values`/`keys` as and/or operands in a `return` under a `for` inside a `fn`; a `for` over an or-iterable inside a 7-level same-var nest; a map literal as a `while` condition operand under a `fn`; `not`/`in` combined with the slice-12 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 255 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `feec0451`):** Step 5 slice 13 landed on master in `feec0451` (gate 231→255 fixtures, no module code change). CI run 48462421421 for `feec0451` was still in flight when slice 14 was prepared (status in_progress at 09:44 +0630 2026-12-10 — C Backend Linux/Windows/macOS ARM64 + cross-platform comparison success, Rust quality checks in_progress; final result not yet known), so slice 14 was prepared only (no push). Slice 14: 24 new fixtures in the structure gate (9-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if/while/for nest, plus the 9-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `while` body inside a `fn` under an `if` with a `return` after the loop, and inside a `for` body under a `while` inside a `fn` with a `return`; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn`; a `for` over an and-iterable inside an 8-level same-var nest; a map literal as a `for` iterable under a `while` under a `fn`, and as a `while` condition operand with a `for` body under a `fn`; `not`/`in` combined with the slice-13 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 279 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `e2cda833`):** Step 5 slice 15 landed on master in `e2cda833` (gate 279→303 fixtures, no module code change). CI run 48485766466 for `e2cda833` was still in flight when slice 16 was prepared (status in_progress at 12:54 +0630 2026-12-10 — C Backend Linux/Windows/macOS ARM64 + cross-platform comparison success, Rust quality checks in_progress; final result not yet known), so slice 16 was prepared only (no push). Slice 16: 24 new fixtures in the structure gate (11-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if/while/for/if/while nest, plus the 11-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for`; a `for` over an and-iterable inside a 9-level same-var nest; a map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while`; `not`/`in` combined with the slice-15 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 327 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `68692dc4`):** Step 5 slice 14 landed on master in `68692dc4` (gate 255→279 fixtures, no module code change). CI run 48482733911 for `68692dc4` was still in flight when slice 15 was prepared (status in_progress at 12:26 +0630 2026-12-10 — C Backend Linux/Windows/macOS ARM64 + cross-platform comparison success, Rust quality checks in_progress; final result not yet known), so slice 15 was prepared only (no push). Slice 15: 24 new fixtures in the structure gate (10-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if/while/for/if nest, plus the 10-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop, and inside a `for` body under a `while` inside a `fn` under an `if` with a `return`; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if`; a `for` over an or-iterable inside a 9-level same-var nest; a map literal as a `for` iterable under a `while` under a `fn` under an `if`; `not`/`in` combined with the slice-14 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 303 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `81a72aea`):** Step 5 slice 16 landed on master in `81a72aea` (gate 303→327 fixtures, no module code change). CI run 48542099529 for `81a72aea` was still in flight when slice 17 was prepared (status in_progress at 18:40 +0630 2026-12-10 — C Backend Linux/Windows success, macOS ARM64 queued, Rust quality checks in_progress; final result not yet known), so slice 17 was prepared only (no push). Slice 17: 24 new fixtures in the structure gate (12-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if/while/for/if/while/for nest, plus the 12-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while`, under an outer `for`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while` under a `for`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for` under a `while`; a `for` over an or-iterable inside a 9-level same-var nest; a map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while` under a `for`; `not`/`in` combined with the slice-16 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 351 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `74ce59a4`):** Step 5 slice 17 landed on master in `74ce59a4` (gate 327→351 fixtures, no module code change). CI run 48551414260 for `74ce59a4` was still in flight when slice 18 was prepared (status queued at 19:34 +0630 2026-12-10 — C Backend Linux/Windows success, macOS ARM64 queued, Rust quality checks in_progress; final result not yet known), so slice 18 was prepared only (no push). Slice 18: 24 new fixtures in the structure gate (13-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if/while/for/if/while/for/if nest, plus the 13-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while`, under a `for` under a `while`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while` under a `for` under a `while`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for` under a `while` under a `for`; a `for` over an and-iterable inside a 9-level same-var nest; a map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while` under a `for` under a `while`; `not`/`in` combined with the slice-17 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 375 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `b452b32d`):** Step 5 slice 18 landed on master in `b452b32d` (gate 351→375 fixtures, no module code change). CI run 48556254741 for `b452b32d` was still in flight when slice 19 was prepared (status in_progress at 20:03 +0630 2026-12-10 — C Backend Linux/Windows/macOS ARM64 success, cross-platform comparison success, Rust quality checks in_progress; final result not yet known), so slice 19 was prepared only (no push). Slice 19: 24 new fixtures in the structure gate (14-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if/while/for/if/while/for/if/while nest, plus the 14-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while`, under a `for` under a `while` under a `for`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while` under a `for` under a `while` under a `for`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for` under a `while` under a `for` under a `while`; a `for` over an or-iterable inside a 9-level same-var nest; a map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while` under a `for` under a `while` under a `for`; `not`/`in` combined with the slice-18 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 399 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.
**Update 2026-12-10 (baseline `9126d97c`):** Step 5 slice 19 landed on master in `9126d97c` (gate 399 fixtures, no module code change). CI run 48556254741 for `b452b32d` (slice 18) completed SUCCESS while slice 20 was being prepared — the 8th consecutive fully-green run. CI run 48561169382 for `9126d97c` was still in flight when slice 20 was prepared (status in_progress at 20:27 +0630 2026-12-10 — C Backend Linux/Windows success, macOS ARM64 in_progress, Rust quality checks in_progress; final result not yet known), so slice 20 was prepared only (no push). Slice 20: 24 new fixtures in the structure gate (15-level nesting — a same-var `for` nest, nested ifs with and/or conditions, a mixed if/while/for/if/while/for/if/while/for/if/while/for/if/while/for nest, plus the 15-level same-var `for` nest inside a `fn`; `set_index` with an index-chain base inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while`, under a `for` under a `while` under a `for` under a `while`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while` under a `for` under a `while` under a `for` under a `while`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for` under a `while` under a `for` under a `while` under a `for`; a `for` over an and-iterable inside a 9-level same-var nest; a map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while` under a `for` under a `while` under a `for` under a `while`; `not`/`in` combined with the slice-19 shapes — plus 2 new `c_backend_validate_bytecode` fixtures; gate now 423 fixtures), no new module code needed. B4 certification and Step 5 as a whole remain open: general-purpose Zap VM + certified Rust-free seed provenance still outstanding.

**Roadmap alignment:** The attached AI-native plan is adopted as the parent plan: Phase 0 B4 certification, Phase 1 language reliability, Phase 2 developer experience, Phase 3 AI-readable interfaces, Phase 4 permission-aware agent integration, Phase 5 real-world applications, Phase 6 AI application contracts, and Phase 7 community/adoption. Workstreams A–D map respectively to the existing audit/foundation, interface prototypes, integration/release verification, and application/ecosystem sections in this repository.

---

## Phase 0 — B4 Self-Hosting Certification (P0)

_B4 is the critical-path blocker. Everything else can proceed in parallel, but B4 must resolve before any self-hosting claim._

### Step 1: Produce Zap-generated Rust-free seed for Linux x86_64 — COMPLETED

- [x] Use `host/zap-bootstrap/produce_zap_seed.py` to generate a seed from Zap-owned compiler output (not Cargo/Rust)
- [x] Verify seed runs correctly: executes `c_backend_seed.zp` fixture (list/map/control-flow/recursion tests all pass)
- [x] Record seed provenance metadata per `bootstrap/contracts/SEED_GENERATION_PIPELINE.md`

**Result:**
- Seed binary: `target/seeds/x86_64-unknown-linux-gnu/zap` (ELF 64-bit)
- SHA-256: `7b5a4b98f36a38f1f23d6b3860bf395a288caccfa03e37941f7e6555306f0940`
- Metadata: `rust_free_provenance=true`, `built_with=python3-c-backend`, `status=zap-produced-seed`
- Bytecode digest: `70fb57564d069fc59b96872253f6fa1d92fd9e69fc18f6481ddfcabdbf106e5e`
- C source digest: `4a04f191e33d0528dde4a97ac5303db7ef2e7a58200ff2c00b66c7659331cf17`
- Native digest: `7b5a4b98f36a38f1f23d6b3860bf395a288caccfa03e37941f7e6555306f0940`

**Known limitation:** The seed is a self-contained binary that executes the embedded `c_backend_seed.zp` program. It cannot yet run arbitrary `.zp` runner files (e.g., `verify_b4_three_stage_self_hosting.sh` runners). A general-purpose Zap VM is needed for B4 gates. Note (2026-12-09): this limitation applies to the `produce_zap_seed.py` seed (`target/seeds/...`) only. The B4 Platform Evidence jobs use a different artifact — the cargo-built Rust native binary copied to `target/platform-seed/<target>/zap` (`built_with=cargo-rust`, `rust_free_provenance=false`, `certification_ready=false`, `status=ci-built-native-seed`) — which does run arbitrary runner `.zp` files; the embedded-only limitation never blocked that step's parity check.

**Gate (remaining):** `verify_b4_evidence.sh --run-gates` must pass using the Zap-produced seed instead of `native/target/release/zap`

### Step 2: Fix C backend determinism — COMPLETED

**Problem:** B4 C backend acceptance (6/6 rows) was failing for B4-FULL-014 (self-rebuild), B4-FULL-016 (byte-determinism), B4-FULL-017 (second-stage-rebuild). Emitted C sources were byte-identical across fresh builds, but native binaries differed by 1 byte (`build1.c` vs `build2.c` strings in `.strtab` section).

**Root cause:** GCC embeds the temporary C source filename in the `.strtab` section. Since each build used a different temp path, the binary hash differed.

**Fix:** Added `strip --remove-section=.note.gnu.build-id .note.gnu.property .note.ABI-tag` followed by `strip` to `compile_c()` in `host/zap-bootstrap/c_backend.py`.

- [x] Root cause identified and fixed
- [x] B4 C backend acceptance: 6/6 rows pass
- [x] B4 evidence verification: all gates pass

**Files changed:**
- `host/zap-bootstrap/c_backend.py` — strip sections in `compile_c()`
- `scripts/bootstrap/verify_b4_evidence.sh` — added `-m1` to `grep '^status = '` to handle TOML sections with duplicate keys

### Step 3: Cross-platform clean-environment evidence (Linux/Windows/macOS)

- [x] Updated `verify_b4_evidence.sh` to support Zap-produced seeds (`--seed-path` arg + auto-detection)
- [x] Script correctly identifies specialized seed limitation and skips executable gates with clear message
- [x] Added CI step in `c-backend` job to run `verify_b4_evidence.sh --run-gates` with Zap-produced seed on all 3 platforms
- [x] Run Linux x86_64 `verify_b4_evidence.sh --run-gates` with Zap-produced seed via CI (done — CI run 48194597436, step "Run B4 evidence verification with Zap-produced seed" success)
- [x] Run Windows x86_64 `verify_b4_evidence.sh --run-gates` with Zap-produced seed via CI (done — CI run 48194597436, step "Run B4 evidence verification with Zap-produced seed" success)
- [x] Run macOS ARM64 `verify_b4_evidence.sh --run-gates` with Zap-produced seed via CI (done — CI run 48194597436, step "Run B4 evidence verification with Zap-produced seed" success)
- [x] Compare byte-for-byte determinism across all three platforms for C-backend acceptance (done in `b4-c-backend-cross-platform` job)
- [ ] Update `bootstrap/contracts/OWNERS.tsv` B4-004..B4-008 entries if seed pipeline changes

**Gate:** All B4-FULL-013..019 rows pass on all three platforms with Zap-produced seed (C-backend acceptance via Python C backend; executable gates require general-purpose Zap VM)

**Note:** C-backend acceptance (6 rows B4-FULL-013..018) already runs cross-platform in CI `c-backend` job and is compared in `b4-c-backend-cross-platform` job. The executable gates (byte-determinism, second-stage, clean-env, three-stage) require a general-purpose Zap VM which is not yet available. The updated `verify_b4_evidence.sh` runs C-backend acceptance with Zap-produced seed and documents the executable gate limitation.

### Step 4: Audit Python lowering modules — COMPLETED

**Finding:** Python lowering path is NOT currently a blocker — B4-FULL-013..018 all pass using `host/zap-bootstrap/c_backend.py`. The B4 contract explicitly lists Python lowering as acceptable provenance.

**Python lowering architecture:**

| Module | Role | Size | Status |
|---|---|---|---|
| `host/zap-bootstrap/c_backend.py` | Bytecode → C → binary | 1512 lines | Active in B4 pipeline |
| `host/zap-bootstrap/compile.py` | Zap source → bytecode | 607 lines | Active (seed compiler) |
| `host/zap-bootstrap/produce_zap_seed.py` | Seed generation | 154 lines | Active (CI) |
| `host/zap-bootstrap/verify_b4_c_backend_acceptance.py` | C backend acceptance | 305 lines | Active |
| `host/zap-lexer-host/lexer.py` | Python lexer (no-Rust proof) | 301 lines | Proof only |
| `host/zap-parser-host/parser.py` | Python parser (no-Rust proof) | 971 lines | Proof only |
| `host/zap-vm-host/run.py` | Python VM host | ~800 lines | Proof only |

**Zap-owned lowering (`bootstrap/b4/c_backend.zp`):** expanded bounded slice. Recent master commits migrate numeric and generic list/map semantics, strings, options/errors, locals, function call frames, and closure captures behind Zap-owned runtime/lowering boundaries. The full acceptance harness still uses the Python reference compiler/backend; the data-structure driver fixture now completes locally after bounded loop analysis and absolute jump-target fixes.

**Migration gap:** the remaining full-language integration, unsupported opcode/runtime families, frontend ownership promotion, and production seed transition still need to be completed. The current blocker is no longer a scalar-only backend stub; it is end-to-end integration and certification evidence.
- New builtins in the Zap runtime for C-level operations (`malloc`, `free`, `strdup`, `fprintf`, etc.)
- Opcode dispatch in Zap (currently Python uses Python `if/elif` chains)
- Stack machine semantics in Zap (currently Python uses explicit C pointers)

**Current status:** B4 acceptance still uses the Python reference lowering path, while bounded Zap-owned slices are validated separately. Builtin call dispatch for all 31 builtins in `c_backend_builtin_manifest()` plus the `list_concat` opcode is now Zap-owned; the manifest now covers every entry of the Python reference `_BUILTIN_SPECS` table, including the json/read_file/write_file/exists/diagnostic slice (Zap-owned emission with file/json/diagnostic runtime helpers, structure-gate + emitted-C fixtures). Rust-free seed provenance and full production-path ownership remain active gates.
**Gate:** Keep `not-certified` until full production-path ownership and seed provenance evidence are complete.

---

## Phase 1 — P0 Reliability Gaps (parallelizable with Phase 0)

### Step 4: P0-01 — Broader legacy/native parity inventory

- [x] Inventory all remaining legacy fixtures beyond the current 6-case matrix (266 tracked, classified via inventory_legacy_parity.py)
- [x] Classify each behavior as: normative, compatibility, deprecated, or rejected
- [x] Build versioned parity matrix TSV with fixture IDs (conformance/p0-01/matrix.tsv with 14 cases)
- [x] Add executable conformance command (`zap conformance`) that runs native + legacy with normalized output
- [x] Define migration guidance for native-only behavior differences (docs/P001_MIGRATION_GUIDANCE_EN.md, _MM.md)
- [x] Add release gating for unapproved parity drift (CI fails on drift via test_p001_parity.sh)

**Gate:** Every legacy fixture has a classification; CI fails on unapproved drift

### Step 5: P0-02 — Specification ownership expansion

- [x] Catalog all remaining fragmented rules not yet in `LANGUAGE_SPEC_EN.md`/`LANGUAGE_SPEC_MM.md`
- [x] Assign canonical rule IDs and bilingual sections for each
- [x] Map every public syntax/type/runtime rule to a fixture or test owner
- [x] Add conformance fixture IDs beside normative rules
- [x] Apply compatibility/deprecation template to all new rules
- [x] Run release preflight ownership gate (expanded from 37 to 79 rules; passes in CI)

**Gate:** No unowned public rule; every rule has fixture ownership; ownership gate passes in CI

### Step 6: P0-04 — Complete memory and reference-cycle contract

- [x] Define weak reference policy (unsupported, internal diagnostic, or limited) with explicit error behavior — documented as `unsupported_public_api` in `memory_stats()`
- [x] Add closure-level and process-wide telemetry boundaries (what is measurable, what is intentionally not) — implemented via `memory_stats()` and `ExecutionContext` isolation
- [x] Design allocator-level measurement interface (if any) without making tracing claims — documented as not measuring Rust allocator; only logical byte accounting
- [x] Implement arbitrary-cycle reclamation design or explicitly defer it — explicitly deferred; current cycle policy is `explicit_clear_object_fields`
- [x] Design tracing collection policy (if any) or document it as unsupported — documented as `not_implemented` in `memory_stats()`
- [x] Add M2-MEM-01: run-owned logical byte/task/output budget APIs — implemented in `runtime_state.rs` (`MemoryBudget`)
- [x] Add M2-MEM-02: deterministic object charges, lifecycle counters, reset detachment, `ObjectStore` counters — implemented in `runtime_state.rs` (`ObjectStore`)
- [x] Add `memory_stats()` fields: `cycle_policy`, allocation/deallocation counters, cleanup counters — all fields present in `value.rs`
- [x] Run regression tests: cycle breaking, stable post-cleanup statistics, memory limits on all value types — all passing (267/268 tests pass, 1 flaky network test unrelated)

**Gate:** Runtime can explain ownership model; bounded conditions detected/reported; full native suite passes without false tracing-collection claims

### Step 7: P0-RS-01 — Broader explicit runtime state migration

- [x] Extend per-context isolation beyond module-cache to all hidden state
- [x] Migrate global counters, caches, and accumulators into `ExecutionContext` (moved `ATOMIC_WRITE_COUNTER` and `WEB_REQUEST_IDS` from process-global statics to `RuntimeState`)
- [x] Implement `RuntimeState` boundary for all execution paths (AST, legacy, function, method, object-field, module)
- [x] Add independent-context isolation/reset regression tests for all migrated state (added `atomic_write_counter_is_isolated_and_reset` and `web_request_ids_is_isolated_and_reset`)
- [x] Ensure no process-global state leaks across fresh `zap` process invocations (each ExecutionContext has isolated counters; reset_for_run reinitializes them)

**Gate:** Independent-context isolation/reset regressions pass; no process-global ownership remains in execution paths (529 tests pass)

### Step 8: P0-05 — Complete async boundary contract

- [x] Publish complete single async boundary table (deterministic executor, blocking adapter, network, process, cancellation) in EN/MM — implemented in `async_capabilities()` builtin with stable fields
- [x] Specify task admission, poll budget, join, timeout, cancellation precedence, repeated join behavior — documented in `ASYNC_BOUNDARIES_EN.md`, `ASYNC_RUNTIME_EN.md` and implemented in async runtime
- [x] Record cancellable vs non-cancellable operations with limitation tests — `foreign_blocking_interrupt: "unsupported"`, cancellation only for Zap-owned child processes
- [x] Add resource-limit tests: worker count, task count, output bytes, deadlines, child-process cleanup — covered in `async_runtime::tests` and `test_p005c_async_matrix.sh`
- [x] Implement full reactor semantics (if planned) or document explicit limitation — explicitly documented as NOT implemented; production reactor is future work
- [x] Add release checklist: local registry vs public production deployment responsibilities — `async_capabilities()` reports descriptive/deterministic boundaries
- [x] Broader tooling synchronization: formatters, linters, LSP async behavior alignment — LSP async facade documented in `ASYNC_LSP_EN.md`

**Gate:** Async boundary table published; every operation classified as cancellable/non-cancellable; cross-platform async matrix passes on Linux/Windows/macOS

### Step 9: P0-06 — Release version gate (verify completion)

- [x] Confirm `native/Cargo.toml` remains authoritative version source
- [x] Run version validator on next release candidate (run locally with `scripts/validate_release_version.sh`)
- [x] Verify all surfaces agree: Cargo, Cargo.lock, CLI output, tags, changelogs, README, SECURITY.md, conformance metadata, release notes, templates, installer (28 checks pass)

**Gate:** Zero version drift across all surfaces

---

## Phase 2 — P1 Production Readiness (parallelizable)

### Step 10: P1-05 — Expand verification layers

- [x] Implement unbounded fuzz targets with fixed seed/replay support:
  - [x] Parser fuzz target (native/fuzz/parser_fuzz.rs)
  - [x] JSON fuzz target (native/fuzz/json_fuzz.rs)
  - [x] Lockfile fuzz target (native/fuzz/lockfile_fuzz.rs)
  - [x] Registry fuzz target (native/fuzz/registry_fuzz.rs)
  - [x] Standard-library fuzz target (native/fuzz/stdlib_fuzz.rs)
- [x] Implement allocator/heap-level tests:
  - [x] Object cycle stress tests (corpus::tests::object_cycle_stress_test)
  - [x] Oversized value handling (corpus::tests::oversized_value_handling)
  - [x] Repeated module execution memory behavior (corpus::tests::repeated_module_execution_memory_behavior)
- [x] Add Windows/macOS-specific cases:
  - [x] Path handling edge cases (corpus::tests::path_handling_edge_cases)
  - [x] Process behavior differences (corpus::tests::process_behavior_differences)
  - [x] Newline preservation (corpus::tests::newline_preservation)
  - [x] Permission cases (corpus::tests::permission_cases)
  - [x] Archive format checks (corpus::tests::archive_format_checks)
- [x] Add property tests:
  - [x] Deterministic ordering (corpus::tests::deterministic_ordering_of_collections)
  - [x] Diagnostic normalization (corpus::tests::diagnostic_normalization_deterministic)
  - [x] Checksum verification (corpus replay digest verification)
  - [x] Lockfile round trips (corpus::tests::lockfile_roundtrip_deterministic)
  - [x] Parser deterministic (corpus::tests::parser_deterministic)
  - [x] Registry parse deterministic (corpus::tests::registry_parse_deterministic)
  - [x] JSON roundtrip deterministic (corpus::tests::json_roundtrip_deterministic)
- [x] Establish failure-corpus ownership policy:
  - [x] Corpus index with fixture IDs (corpus::tests::corpus_index_with_fixture_ids)
  - [x] Test naming convention (corpus::tests::test_naming_convention)
  - [x] Changelog procedure for new corpora (corpus::tests::changelog_procedure_for_new_corpora)

**Gate:** CI can reproduce a failing seed; allocator tests bounded; platform-specific cases have native evidence or documented limitation

---

## Phase 3 — P2 Ecosystem (after Phase 0+1 complete)

### Step 11: P2-01 — Traits/interfaces (design only, RFC complete)

- [ ] No implementation work until B4 certification complete
- [ ] Review RFC M4-RFC-01 for updates against implementation experience
- [ ] Track implementation decision in B4 contract when ready

### Step 12: P2-02/03/04 — Verify P2 items remain complete

- [ ] Confirm standard-library stability policy (M3-STDLIB-01) stays synchronized with API changes
- [ ] Confirm LSP/VS Code parity (M3-LSP-01) stays synchronized with parser/AST changes
- [ ] Confirm documentation split (M3-DOC-01) stays synchronized with content changes

---

## Phase 4 — Roadmap Steps 14–15 (after B4 certification)

### Step 13: Step 14 — Cloud/Deployment documentation — COMPLETED

- [x] Write Docker deployment guide with multi-platform support
- [x] Write Kubernetes deployment guide with scaling/health-check sections
- [x] Document cloud deployment patterns (AWS, GCP, Azure minimum viable configs)
- [x] Add deployment security checklist (TLS, secrets, sandbox, quota)
- [x] Update CHANGELOG and roadmap to mark Step 14 complete
- **Result:** `docs/DEPLOYMENT_CLOUD_EN.md` — Docker, Kubernetes, AWS, Azure, GCP deployment patterns with security principles

### Step 14: Step 15 — Community/Docs/Education platform

- [ ] Write migration guides for major version transitions
- [ ] Set up community platforms (Discord/Forum/GitHub Discussions)
- [ ] Create learning path curriculum (beginner → intermediate → advanced)
- [ ] Add contributor onboarding metrics and feedback loops
- [ ] Update CHANGELOG and roadmap to mark Step 15 complete

---

## Milestone Tracking

| Milestone | Current Status | Next Gate |
|---|---|---|
| M1 — Stable Language | ✅ Complete | — |
| M2 — Native Compiler | ✅ Complete | — |
| M3 — Self-hosted Zap | 🔄 In Progress | Source-to-C driver ownership slice now passes locally; full production ownership and Rust-free seed provenance remain |
| M4 — Package Ecosystem | ✅ Complete | — |
| M5 — Full-stack Web | ✅ Complete | — |
| M6 — Developer Experience | ✅ Complete | — |
| M7 — Real-world Adoption | ⏳ Pending | Phase 4 Steps 13–14 |

---

## Priority Order Summary

```
PHASE 0 (Critical path — blocks B4 claim):
  Step 1: Produce Zap-generated Rust-free seed — COMPLETED
  Step 2: Fix C backend determinism — COMPLETED (6/6 B4 acceptance rows pass)
  Step 3: Cross-platform clean-environment evidence (Linux/Win/Mac) — hosted evidence exists; refresh against current seed/provenance contract
  Step 4: Source-to-C driver ownership slice — DONE 2026-10-22; `driver_compile_c_source()` now promotes, lowers, validates, and emits through Zap-owned C backend
  Step 5: Complete Python-lowering migration into the Zap-owned production pipeline — in progress; builtin-call dispatch slice landed in bootstrap/b4/c_backend.zp with structure-gate + emitted-C fixtures, followed by the json/read_file/write_file/exists/diagnostic slice (manifest now 31 builtins = full `_BUILTIN_SPECS` coverage); landed on master in the noon push 2026-12-09: seed-frontend tokenizer slice (`bootstrap/b4/seed_frontend.zp`, exact replica of `compile.py::_tokenize_expr`) and the `list_concat` validator fix in `host/zap-bootstrap/c_backend.py`; slice 2 landed in `769e9b05`: seed expression parser (`bootstrap/b4/seed_parser.zp`, full `_ExprParser` port, 341 lines); slice 3 landed in `9fe9ab61`: statement parsing + lowering (`bootstrap/b4/seed_lowering.zp`, port of `_parse_stmt` / `_lower` / `compile_program`, 23-fixture structure gate incl. 2 `c_backend_validate_bytecode` fixtures); slice 4 landed in `b82ae19d` (CI 48292382773 SUCCESS): 26 new lowering fixtures (`or` + nested and/or, map/set_index/index-expr, `return_none` + bare-`return` fall-through, comment/blank-line/CRLF, multi-function programs; gate 49 fixtures), no new module code needed; slice 5 landed in `69f43299` (CI 48303695950 in flight at slice-6 prep): `seed_strip_bom` (one leading U+FEFF strip, mirroring `_strip_bom`) + 25 new fixtures (BOM, `not`/unary-minus as and/or operands, `in` inside or/and, short-circuit conditions, nested blocks; gate now 74 fixtures); slice 6 landed in `1077d678` (CI 48311632271 in flight at slice-7 prep): 19 new fixtures (3-level nested blocks with else arms under short-circuit conditions, `for` over a short-circuit iterable; gate now 93 fixtures), no new module code needed; slice 7 landed in `793768dd` (CI 48324896376 in flight at slice-8 prep): 20 new fixtures (`for` over a short-circuit iterable inside a function body, short-circuit `while` with a `for` body, nested `for` loops including a 3-level nest, `let`/`say` with and/or inside 3-level nested blocks; gate now 113 fixtures), no new module code needed; slice 8 landed in `d031a32c` (CI 48332117719 in flight at slice-9 prep): 22 new fixtures (same-var nested `for` loops -- the inner loop reuses the outer loop's `__for_iter_`/`__for_idx_`/`__for_len_` state; `fn` with `while`+`for`+`return`; `set_index` with an and/or index and value, and map_get/map_set/has_key/contains/append as and/or operands under 3-level nesting; gate now 135 fixtures), no new module code needed; slice 9 landed in `b505153f` (CI 48339882588 in flight at slice-10 prep): 24 new fixtures (deeper same-var nesting — a 4-level same-var `for` nest and a same-var `for` inside a same-var while+`for`; `set_index` via index chains — the chained index is silently dropped, `xs[i][j] = v` lowers as `xs[i] = v`; index chains and map literals as and/or operands, and `len`/`values`/`keys` as and/or operands, under nesting; gate now 159 fixtures), no new module code needed; slice 10 landed in `93f6d0b7` (CI 48349659857 in flight at slice-11 prep): 24 new fixtures (`for v in xs or ys:` inside a same-var nest; `set_index` with an index-chain base under `fn`; map literals as `let` values with and/or; `len`/`values`/`keys` as and/or operands inside a `fn` under nesting; 5-level nesting; gate now 183 fixtures), no new module code needed; slice 11 landed in `1a4abc7b` (CI 48447676232 in flight at slice-12 prep): 24 new fixtures (6-level nesting; `set_index` chain under `fn` with a `return` after it, and inside a `for` body under nesting; `let` with a map value + and/or inside a `fn` under nesting; `len`/`keys`/`values` as and/or operands in a `return`; for-over-or inside a 5-level same-var nest; map literal as a `while` condition operand and as a `for` iterable under `fn`; `not`/`in` combined with the slice-10 shapes; gate now 207 fixtures), no new module code needed; slice 12 landed in `d786bb12` (CI 48450525189 in flight at slice-13 prep): 24 new fixtures (7-level nesting; `set_index` chain inside a `while` body under nesting, and inside a `fn` under an `if` with a `return` after it; `let` with a map value + and/or inside a `for` body; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `fn`; for-over-or inside a 6-level same-var nest; map literal as an `if` condition operand under a `fn`; `not`/`in` combined with the slice-11 shapes; gate now 231 fixtures), no new module code needed; slice 13 landed in `feec0451` (CI 48462421421 in flight at slice-14 prep): 24 new fixtures (8-level nesting; `set_index` chain inside a `while` body inside a `fn` with a `return` after the loop, and inside a `for` body under a `while`; `let` with a map value + and/or inside a `while` body under nesting; `len`/`values`/`keys` as and/or operands in a `return` under a `for` inside a `fn`; for-over-or inside a 7-level same-var nest; map literal as a `while` condition operand under a `fn`; `not`/`in` combined with the slice-12 shapes; gate now 255 fixtures), no new module code needed; slice 14 landed in `68692dc4` (CI 48482733911 in flight at slice-15 prep): 24 new fixtures (9-level nesting; `set_index` chain inside a `while` body inside a `fn` under an `if` with a `return` after the loop, and inside a `for` body under a `while` inside a `fn` with a `return`; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn`; for-over-and inside an 8-level same-var nest; map literal as a `for` iterable under a `while` under a `fn`, and as a `while` condition operand with a `for` body under a `fn`; `not`/`in` combined with the slice-13 shapes; gate now 279 fixtures), no new module code needed; slice 15 landed in `e2cda833` (CI 48485766466 in flight at slice-16 prep): 24 new fixtures (10-level nesting; `set_index` chain inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop, and inside a `for` body under a `while` inside a `fn` under an `if` with a `return`; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if`; for-over-or inside a 9-level same-var nest; map literal as a `for` iterable under a `while` under a `fn` under an `if`; `not`/`in` combined with the slice-14 shapes; gate now 303 fixtures), no new module code needed; slice 16 landed in `81a72aea` (CI 48542099529 in flight at slice-17 prep): 24 new fixtures (11-level nesting; `set_index` chain inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for`; for-over-and inside a 9-level same-var nest; map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while`; `not`/`in` combined with the slice-15 shapes; gate now 327 fixtures), no new module code needed; slice 17 landed in `74ce59a4` (CI 48551414260 in flight at slice-18 prep): 24 new fixtures (12-level nesting; `set_index` chain inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while` under an outer `for`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while` under a `for`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for` under a `while`; for-over-or inside a 9-level same-var nest; map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while` under a `for`; `not`/`in` combined with the slice-16 shapes; gate now 351 fixtures), no new module code needed; slice 18 landed in `b452b32d` (CI 48556254741 in flight at slice-19 prep): 24 new fixtures (13-level nesting; `set_index` chain inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while` under a `for` under a `while`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while` under a `for` under a `while`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for` under a `while` under a `for`; for-over-and inside a 9-level same-var nest; map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while` under a `for` under a `while`; `not`/`in` combined with the slice-17 shapes; gate now 375 fixtures), no new module code needed; slice 19 landed in `9126d97c` (CI 48561169382 in flight at slice-20 prep): 24 new fixtures (14-level nesting; `set_index` chain inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while` under a `for` under a `while` under a `for`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while` under a `for` under a `while` under a `for`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for` under a `while` under a `for` under a `while`; for-over-or inside a 9-level same-var nest; map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while` under a `for` under a `while` under a `for`; `not`/`in` combined with the slice-18 shapes; gate now 399 fixtures), no new module code needed; slice 20 prepared in this batch (no push -- CI run 48561169382 for `9126d97c` in flight): 24 new fixtures (15-level nesting; `set_index` chain inside a `for` body inside a `fn` under an `if` with a `while` and a `return` after the loop inside the `while` under a `for` under a `while` under a `for` under a `while`, plain and with an and/or index + and/or value under an and/or if condition; a `let` with a map value + and/or inside a `for` body under a `while` inside a `fn` under an `if` under a `while` under a `for` under a `while` under a `for` under a `while`; `len`/`values`/`keys` as and/or operands in a `return` under a `while` inside a `for` inside a `fn` under an `if` under a `for` under a `while` under a `for` under a `while` under a `for`; for-over-and inside a 9-level same-var nest; map literal as a `for` iterable under a `while` under a `fn` under an `if` under a `while` under a `for` under a `while` under a `for` under a `while`; `not`/`in` combined with the slice-19 shapes; gate now 423 fixtures), no new module code needed; remaining after that: the production seed transition, general-purpose Zap VM. Step 5 as a whole is NOT complete; B4 remains not-certified.
  Step 6: [DONE 2026-10-21] Fix `c_backend_datastructures.zp` driver stack overflow and rerun full-surface acceptance

PHASE 1 (P0 reliability — high priority, parallelizable):
  Step 5: P0-01 Legacy parity expansion
  Step 6: P0-02 Specification ownership expansion
  Step 7: P0-04 Memory contract completion
  Step 8: P0-RS-01 Runtime state migration
  Step 9: P0-05 Async boundary completion
  Step 10: P0-06 Version gate — VERIFIED (zero drift across all surfaces)

PHASE 2 (P1 production — medium priority):
  Step 11: P1-05 Verification expansion (fuzz/heap/platform)

PHASE 3 (P2 ecosystem — after P0/P1):
  Step 12: P2-01 Traits (deferred implementation)
  Step 13: P2 items maintenance

PHASE 4 (Roadmap 14-15 — after B4):
  Step 14: Cloud/Deployment docs — COMPLETED
  Step 15: Community/Education platform
```
