# Major-Version Migration Readiness (v3.0 planning draft)

**Status:** Planning draft — NO v3.0 is planned, scheduled, or released as of 2026-12-09 (master `8611bc42`, release line v2.11.18)
**Purpose:** Step 15 asks for "migration guides for major version transitions". Released transitions are already covered by the [Version Migration Guide](MIGRATION_GUIDE_EN.md) (v0.x → v2.0, v2.0 → v2.1, v2.1 → v2.2, v2.2 → v2.3, v2.10 → v2.11, and a v2.11 → v2.12 stub). This document is the forward-looking companion: what a future major version *could* change, what the stability policy already requires of such a change, and what must exist before any v3.0 is announced. Nothing here is a commitment.

## The governing rule

From the [Standard-Library Stability Policy](STDLIB_POLICY_EN.md): a **major-breaking** change is required when an existing valid program changes meaning, an accepted input becomes invalid, a stable result field is removed or changes type, a documented diagnostic contract is removed, or a platform guarantee is narrowed. Such a change must first be described in the bilingual compatibility template and approved before implementation. A major version is therefore a decision, not an accident — this document is the checklist for making that decision deliberately.

## Candidate v3.0 changes (all deferred, none approved)

These are the only major-version candidates visible in the repo today. Each is deferred; none has an approved migration plan.

| Candidate | Source | Why it would need a major | Current state |
|---|---|---|---|
| Traits / interfaces (`M4-RFC-01`) | [Traits RFC](TRAITS_RFC_EN.md), TODO_REMAINING_PLAN.md Step 11 | New composition syntax could change name resolution and method dispatch for existing programs | Design only. Implementation explicitly deferred until B4 certification completes. Do not plan migration content around it yet. |
| Namespace imports for the standard library | STDLIB_INDEX_EN.md / STDLIB_POLICY_EN.md ("Namespace import syntax … remain later ecosystem milestones") | Moving builtins behind imports would change how every existing program names `len`, `json`, `read_text`, etc. | Not designed. Any import syntax must ship alongside the current direct-builtin surface for a full deprecation window first. |
| Remote standard-library packages | Same as above | Same as above | Not designed. |
| Removal of a deprecated API | STDLIB_POLICY_EN.md (deprecation/removal rules) | Removal is prohibited before the named deprecation window closes, and requires a major-version decision or an approved compatibility exception | No public API is deprecated today. There is nothing to remove. |
| Narrowing a platform guarantee | STDLIB_POLICY_EN.md (platform support) | The `linux,windows,macos-arm64` matrix is normative; dropping a target is a breaking change | No narrowing is proposed. |
| B4 production-path ownership | B4_CERTIFICATION_ACTION_PLAN.md | Certification itself is not a language break, but if the production compiler changes a diagnostic or builtin boundary, that change needs the compatibility template first | In progress, not certified. |

## What a real v3.0 migration guide must contain (template)

When — and only when — a major version is approved, its migration guide section (added to [MIGRATION_GUIDE_EN.md](MIGRATION_GUIDE_EN.md), not here) must contain, per breaking change:

1. **The change, in one paragraph** — what changes, with a before/after code example.
2. **Who is affected** — which programs break (e.g. "any program calling `X`", "any program relying on diagnostic code `Y`").
3. **Detection** — how to find affected code (`zepa check` output, a grep pattern, or a `zepa migrate` command if one is built; do not promise a tool that does not exist).
4. **Migration steps** — ordered, runnable, with the fixed code.
5. **Deprecation window** — first release of deprecation and earliest removal release, per the stability policy.
6. **Rollback** — how to stay on the previous major (pin `zepa.toml`, keep the old toolchain) until migration is complete.

## What users on v2.11.x should do today

Nothing. v2.11.x is the current line, all cataloged APIs are `stable` with no active deprecation window, and every change merged after v2.11.18 is minor-compatible under the policy. The [Version Migration Guide](MIGRATION_GUIDE_EN.md) v2.11 → v2.12 section records this as of master `8611bc42`. If a future release deprecates anything, the deprecation — not a surprise break — is what you will see first, in the changelog and in the catalog.

## Maintenance

- Revisit this draft at each minor release: move any candidate that gains an approved design into a real migration-guide section, and delete candidates that are rejected.
- Do not publish this draft as a v3.0 announcement. It is a readiness checklist, and its first line must stay true: no v3.0 is planned until the owner says otherwise.
