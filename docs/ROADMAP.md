# Zepa Roadmap

Honest status: v2.13.0 prepared (pending tag), v2.12.0 latest published; B4 contract certified (CI #1231, 20/20,
2026-12-25); shipped CLI is still the Rust reference (`self_hosted=false`).
Language first — compiler correctness before ecosystem features.

## Now (compiler maturity)
- [ ] Parser completeness / arbitrary-input diagnostics parity (owned parser guard landed)
- [ ] Type inference depth + typed IR coverage
- [ ] Deterministic diagnostics everywhere (landed for named-args; sweep remaining)
- [ ] Seed / C-backend parity follow-ups (e.g. sorted `keys()`)

## Next (reliability + packages)
- [ ] Package registry backend + `zepa add / search / publish`
- [ ] Official packages: http, json, sqlite, test, log, env, datetime, csv, markdown, jwt
- [ ] Reproducible package resolution (offline, pinned)
- [ ] VM differential testing wired to seed

## Later (ecosystem + adoption)
- [ ] Self-hosting: Zepa builds itself (`self_hosted=true` only when proven)
- [ ] Zepa course on AtuThin, example gallery, Studio share links
- [ ] Registry/SDK hardening (npm 2FA + Trusted Publishing)

## RFC process
Language changes that affect syntax/semantics need an RFC:
1. Copy `docs/rfcs/0000-template.md` to `docs/rfcs/NNNN-short-name.md` in a PR.
2. Discuss in the PR + link a Discussion thread (EN/MM both welcome).
3. Maintainer accepts/rejects with reasons; accepted RFCs get a milestone.
Small fixes, docs, examples and tests need no RFC — just a PR.

## Milestones (GitHub)
Create: `compiler-maturity`, `packages-v1`, `self-hosting`, `docs-and-course`.
Issues/PRs are tagged to a milestone so progress is visible without asking.
