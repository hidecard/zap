# Parser fuzz corpus

Release line: v2.11.19

## 1. Contract
For any source bytes, `zepa check --json <project>` terminates
promptly, never panics, crashes, or hangs, and answers with JSON whose
`ok` agrees with the exit code (0 = `ok:true`, 1 = `ok:false` with a
non-empty message). Malformed input is a diagnostic, never a crash.

## 2. Corpus tiers
Accept pins (tricky valid), reject pins (malformed), deterministic
seeded mutations of valid programs (seed 20261220, 120 cases), and
stress shapes (deep nesting, long chains, huge literals, NUL and
invalid-UTF-8 bytes). Mutation and stress outcomes are unpinned; only
the contract above is asserted, plus byte-identical repeat output on
sampled mutations.

## 3. Running
`scripts/bootstrap/verify_parser_fuzz.sh` with `ZEPA_BIN` set.
`ZEPA_FUZZ_MUTATIONS`, `ZEPA_FUZZ_TIMEOUT`, `ZEPA_FUZZ_SEED` override
defaults for local exploration; CI uses the defaults. Checking never
executes mutated code.

## 4. Failures
A failure prints the tier, case name (mutation seed and index), the
contract violation, and an escaped source excerpt — enough to
reproduce exactly. Fix the parser or deliberately re-pin with
justification; never weaken the gate silently.
