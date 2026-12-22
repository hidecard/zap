# Contributor Onboarding Metrics and Feedback Loops

**Status:** Draft (Step 15, prepared 2026-12-09, master `8611bc42`)
**Purpose:** The [Community & Adoption Tracker](M7_ADOPTION_TRACKER.md) already defines an onboarding *path* (§2.2) and issue labels (§2.1), but it has no metrics and no feedback loops — every M7 target is still "TBD". This document defines both, using only mechanisms that already exist (GitHub issues, pull requests, and — once enabled — GitHub Discussions). It invents no platform, account, or link.

## 1. Metrics (what we measure)

All metrics are computed from public GitHub data for `hidecard/zepa`. No contributor is tracked outside the repository, and no personal data is collected.

| # | Metric | Definition | Target (first review) | Source |
|---|---|---|---|---|
| M1 | Time to first response | Median hours from a new contributor's first issue/PR to the first maintainer reply | ≤ 72 h | Issue/PR timestamps |
| M2 | Time to first merge | Median days from a new contributor's first PR opened to first PR merged | ≤ 14 days | PR timestamps |
| M3 | First-PR merge rate | Share of first-time contributors with ≥ 1 merged PR within 30 days of their first PR | ≥ 50% | PR author + merged state |
| M4 | Good-first-issue throughput | `good first issue` issues closed per month, and median days open | ≥ 2/month; ≤ 30 days open | Issue labels + timestamps |
| M5 | Onboarding drop-off | Share of first-time PR authors who never open a second PR within 90 days | Track only (no target until 3 months of data) | PR author history |
| M6 | Docs fix rate | `docs`-labelled issues closed per month | ≥ 1/month | Issue labels |
| M7 | Review rounds | Median review rounds before merge for first-time contributors | ≤ 3 | PR review history |
| M8 | Returning contributors | Contributors with a merged PR in two consecutive quarters | Growing quarter over quarter | PR merge history |

### Collection method (no new tooling)

- **Monthly, by hand, until automation exists:** a maintainer runs the GitHub issue/PR search for the month, fills in the eight numbers above, and appends a dated row to the tracker table in §3. This takes ~30 minutes and is the entire process until volume justifies automation.
- **Do not build a dashboard yet.** A dashboard is justified only when M4 exceeds 10 issues/month for two consecutive months. Until then, the table in §3 is the dashboard.

## 2. Feedback loops (how we learn and respond)

| Loop | Trigger | Action | Owner |
|---|---|---|---|
| L1 — First-response SLA breach | M1 > 72 h for any new contributor in the monthly review | Maintainer posts in the monthly review why the reply was late and what changes (e.g. triage rotation, clearer `CONTRIBUTING.md` section) | Maintainer on triage duty |
| L2 — First-PR stall | A first-time PR has no maintainer review after 7 days | Maintainer reviews it or explicitly reassigns it within 48 h; the delay is noted in the monthly review | Maintainer on triage duty |
| L3 — Good-first-issue staleness | A `good first issue` is open > 60 days | Re-scope it, close it as no longer relevant, or confirm it is still valid with a comment | Issue author / maintainer |
| L4 — Drop-off review | M5 rises for two consecutive months | Read the closed-but-unmerged first PRs; list the top 3 reasons (missing tests, bilingual docs, scope) and fix the most common one in `CONTRIBUTING.md` or the relevant guide | Maintainer |
| L5 — Docs friction | A `docs` issue reports a broken link, stale version, or unclear step | Fix in the same release cycle as the report; link the fixing commit in the issue | Docs maintainer |
| L6 — Quarterly retrospective | End of each quarter | Publish a short note in the tracker (M7_ADOPTION_TRACKER.md) with the 8 metrics, what changed, and the next quarter's one onboarding improvement. One improvement per quarter, not five. | Maintainer |

## 3. Monthly log (append-only)

| Month | M1 (h) | M2 (days) | M3 (%) | M4 (/mo) | M5 (%) | M6 (/mo) | M7 (rounds) | M8 (count) | Notes |
|---|---|---|---|---|---|---|---|---|---|
| 2026-12 (baseline) | TBD | TBD | TBD | TBD | TBD | TBD | TBD | TBD | Baseline month: metrics defined, no data collected yet. First real row due end of January 2027. |

## 4. What is NOT created by this document

- **No Discord server.** The tracker lists Discord channels as "needed"; no server exists and no invite link is given here. Creating one is an owner decision (moderation capacity, code of conduct, announcement).
- **No forum.** The tracker names GitHub Discussions as the alternative if a dedicated forum is not viable. Whether Discussions is enabled on `hidecard/zepa` was not verified in this task — the owner must confirm and, if enabled, link it from the tracker.
- **No YouTube channel, blog, or social accounts.** The tracker sets targets (10+ tutorial videos, monthly blog posts); no channel or account exists to link. Do not cite one until the owner creates it.
- **No contributor survey.** A survey is a feedback loop worth adding only after M3 has 3 months of data; designing it now would measure nothing.

## 5. Maintenance

- Review this document quarterly alongside the M7 tracker. Retire any metric that has not informed a decision in two quarters; add a metric only when a loop needs a number it does not have.
- Keep the bilingual rule: public contributor-facing changes (CONTRIBUTING.md, issue templates, onboarding path) need English + Burmese updates, same as public API changes.
