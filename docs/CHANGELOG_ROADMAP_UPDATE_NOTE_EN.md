# CHANGELOG / Roadmap Update Note (Step 14, prepared 2026-12-09)

**Baseline:** master `8611bc42`, release line v2.11.18
**Scope:** what the prepared CHANGELOG_EN.md and docs/ROADMAP_EN.md in this batch change, and what still needs a live check before push.

## Prepared changes

### CHANGELOG_EN.md (base blob `5ce46cd81849a2d66494cacf7281d4…` — see PUSH_NOTES.md)

1. **Relocated the stray `## v2.2.7` block.** On master it sits at lines 1–5, *before* the `# Zepa Changelog` title, and no `## [2.2.7]` section exists in the descending version list (the list jumps from `## [2.3.0]` to `## [2.2.6]`). The prepared file moves the block to its chronological position between `## [2.3.0]` and `## [2.2.6]`, formatted as `## [2.2.7]` (no date — the original block carries none, and none was invented).
2. **Added post-2.11.18 master work to `## [Unreleased]`** (the correct home for it — these commits are dated 2026-12-09, after the 2026-09-03 v2.11.18 release, so they must NOT be filed under `## [2.11.18]`):
   - Step 5 Zepa-owned builtin dispatch slices (24 builtins, then the final 5: `json`, `read_file`, `write_file`, `exists`, `diagnostic`; manifest now 31/31 of `_BUILTIN_SPECS`).
   - C3 MRO gate and break/payload stderr-separation gate fixes.
   - RustSec remediation (serde_json 1.0.154 → 1.0.157, url 2.5.8 → 2.5.9, form_urlencoded 1.2.2 → 1.2.3).
   - Step 12 documentation verification entries, including the known remaining catalog drift.
3. **`## [2.11.18] - 2026-09-03` left empty deliberately.** The section has no entries on master. Its contents should come from `docs/RELEASE_2.11.18_EN.md` via the release process; inventing entries here would be fabrication. Flagged for the owner/release operator.

### docs/ROADMAP_EN.md (base blob `b3fd8cc16098fd8d88e32e801139d4…`)

- "Current evidence" paragraph refreshed: master `b5b5fa1` → `8611bc42`; CI run `42849365359` (failed smoke) → smoke-success runs 48195734317 / 48198429451 / 48201179181, with run 48203479329 noted as in progress at check time and flagged for re-verification before the paragraph is cited as evidence.
- Milestone table and phase table untouched — M3 still "B4 candidate", M7 still "📊 Tracking".

### docs/MIGRATION_GUIDE_EN.md (base blob `c1d3bb36e66441d1be6ee026c5ab04…`)

- Fixed the v0.x → v2.0 section's release link, which incorrectly pointed at the v2.11.18 notes; now points at GitHub Releases with an explicit note about the correction.
- Expanded the v2.11.x → v2.12.x section from a stub to a statused note (current as of `8611bc42`): no breaking changes landed, no API deprecated, re-check at v2.12 release.

## Not changed (deliberate)

- `docs/CURRENT_STATUS_EN.md` (19 KB) cites the same stale CI run `42849365359` and master evidence as the roadmap did. It was read, not prepared — it is a status page whose CI paragraph should be refreshed by its owner together with the next CI result, not by a static docs edit that could go stale again before push.
- `TODO_REMAINING_PLAN.md` and `TODO.md` were read, not edited. Step 12/14 checkboxes in the plan are for the parent orchestrator to tick after this batch is reviewed and pushed; this worker does not mark its own work complete in the plan.
- No version numbers were bumped anywhere. The release line remains v2.11.18.

## Pre-push checklist for the parent

1. Re-check CI run 48203479329 (was in progress) and update the ROADMAP_EN.md evidence sentence if it finished red or green.
2. Decide the `## [2.11.18]` changelog gap: fill from `docs/RELEASE_2.11.18_EN.md` or leave empty with a note.
3. Run `scripts/validate_release_version.sh` and the release preflight after applying the prepared files — the version validator is the authority on cross-surface agreement, and it was not run here.
4. Apply `native/stdlib_catalog.patch` only together with a `cargo test` run (catalog tests); the patch is verified to apply cleanly but not to pass tests.
