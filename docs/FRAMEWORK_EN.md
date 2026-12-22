**Current release line:** v2.11.19
# Zepa Framework Guide

**Verified baseline:** Zepa v2.11.18
**Framework branch:** `Framework`
**Status:** Framework Foundation v0.1 — Zepa-native Web project scaffold and contract starters; full native runtime integrations remain gated milestones

## Purpose

The `frameworks/` directory provides small, executable Zepa programs that define domain contracts for Web, App, IoT, and AI integrations. These starters are intentionally written with the current stable Zepa syntax. They demonstrate request/response models, application state, telemetry records, and bounded validation without pretending that the current interpreter is already an HTTP server, a native mobile UI runtime, an MCU firmware runtime, or an AI provider client.

The Framework layer is therefore a **Zepa-first application boundary**. Zepa should own the Web project model, routing metadata, request/response policy, DTO validation, service composition, model/migration intent, authentication policy, admin registration, and test workflow. External adapters should be limited to operating-system and provider capabilities such as sockets, TLS, database drivers, identity verification, process supervision, credentials, and platform-specific scheduling. The goal is a coherent Django-like developer experience without hiding behavior behind unsupported syntax or ambient global state.

> A framework starter is complete when it runs with the published Zepa runtime, has a valid manifest and lockfile, documents its host boundary, and has negative cases for invalid input. It is not complete merely because it contains an aspirational DSL.

## Zepa-native Web direction

The Web roadmap is now prioritized over the other starter domains. A new Web project is created with `zepa new <dir>` and validated through `zepa check`, `zepa web check`, `zepa web routes`, `zepa explain route <path>`, `zepa db check`, `zepa db plan`, and `zepa test tests`. The generated project uses ordinary Zepa modules for routes, models, services, middleware, migrations, admin registration, and tests. `zepa db migrate --dry-run` shows a read-only SQLite plan, while `zepa db migrate` applies additive migrations transactionally and records checksums in a migration ledger. `zepa dev` runs the manifest-declared native server, and the CLI resolves imports for nested tests from the nearest project root containing `zepa.toml`.

This is the first step toward a Django-like framework. The current parser does not yet support first-class route/model declarations, a concurrent production server, provider-neutral database drivers beyond the SQLite-first adapter, a session system, or a built-in admin UI. Those features require explicit language/runtime contracts and executable security tests; the scaffold must not pretend they already exist.

The former `host/zepa-host` package remains a reference HTTP adapter for the current contract layer. It is not the primary application model. As Zepa-native server capabilities mature, the adapter should shrink to a platform boundary while route, DTO, auth, migration, admin, and application policy remain authored in Zepa.

## Self-contained runtime and browser boundary

The target developer experience is that an installed Zepa runtime can validate, build, test, and run a Zepa project without requiring Python, Node.js, Rust, Java, or another language runtime on the deployment host. The native Zepa executable is the execution boundary; Rust is a source/build implementation detail, not a project-user prerequisite. A distribution must therefore ship a pinned Zepa binary or installer for each supported operating system and must not silently delegate server execution to a second language runtime.

Browser code remains an interoperability boundary rather than a server dependency. HTML, CSS, and JavaScript are ordinary files under the declared `public` asset root. `frontend_contract.zp`, `web_static`, and `web_static_spa` provide a confined response boundary for text assets, binary images/fonts/Wasm, and client-side SPA fallback. React, Vue, Svelte, Alpine, or another JavaScript framework may be used optionally at build time; its emitted files are then served by Zepa, and Node is not required at runtime. The `[frontend]` manifest section records the framework metadata, output directory, and fallback document without executing a package manager. See [`FRONTEND_INTEGRATION_EN.md`](FRONTEND_INTEGRATION_EN.md) for the complete build and deployment workflow.

This policy keeps the framework Zepa-first without isolating it from the Web ecosystem: Zepa owns project structure, routes, validation, application contracts, and server-side execution; browser frameworks own client rendering when a project chooses them; the integration is explicit through files, HTTP routes, and JSON DTOs.

## Current starter matrix

| Starter | Current deliverable | Host integration still required | Production status |
|---|---|---|---|
| `frameworks/web` | Deterministic route/request/response contract, Zepa-native loopback server, bounded text and binary assets, SPA fallback, JSON API boundary, and SQLite-first migration path | TLS, concurrent production listener, full middleware pipeline, provider-neutral database drivers, identity/persistence adapters, deployment supervision | Development/reference slice; frontend artifact path is runtime-ready |
| `frameworks/mobile` | Portable app model, screens, and actions | Tauri, Flutter, React Native/Expo, or another native shell | Contract prototype |
| `frameworks/iot` | Bounded sensor-event and device-state contract | MQTT/Paho, gateway transport, ESP-IDF, Zephyr, or Embassy host | Contract prototype |
| `frameworks/ai` | Prompt/response boundary example | Provider SDK, local model, credential and quota adapter | Contract prototype |

The starters intentionally do not add new parser syntax. They use functions, maps, lists, loops, `assert`, and `json()` so that a developer can run them today with `zepa main.zp`.

## Quick start

From the repository root, run the following commands for any starter:

```bash
cd frameworks/web
zepa lock
zepa check
zepa run main.zp
```

The same sequence works for `frameworks/mobile`, `frameworks/iot`, and `frameworks/ai`. `zepa.lock` is generated output and should be committed with each starter. If a future adapter dependency is added, regenerate the lockfile and run `zepa install --locked` before testing.

The starter programs produce deterministic JSON or text output and exit without opening a network socket, native window, device connection, or external model session. This makes them suitable for CI smoke tests and learning examples.

## Package boundaries

The Framework layer follows a one-way dependency direction:

```text
Zepa source and domain contract
          ↓
framework starter package
          ↓
zepa-host capability and DTO boundary
          ↓
platform adapter
          ↓
OS, network, native UI, device SDK, or provider
```

A starter must not import an undeclared provider package, silently read credentials, open a socket, spawn an unrestricted process, or assume that a host has a particular operating system. Platform behavior belongs in a separately versioned adapter package.

| Layer | Owns | Must not own |
|---|---|---|
| Zepa core | Parsing, evaluation, diagnostics, deterministic values | HTTP, mobile rendering, MCU drivers |
| Framework contract | Domain records, validation, routing/state/telemetry policy | OS handles, credentials, native threads |
| `zepa-host` boundary | Capability names, typed DTOs, limits, errors, tracing | Hidden global state or unrestricted ambient authority |
| Platform adapter | HTTP/TLS, native UI lifecycle, MQTT, board SDK, provider API | New language semantics without an RFC |
| Deployment | Identity, sandbox, egress, quotas, supervision, secrets | Assumptions that runtime limits are OS isolation |

## Web starter

`frameworks/web/web_contract.zp` is the reusable Web contract module. It exports `normalize_request`, `security_headers`, `response`, and `route`. The request contract normalizes `GET`/`POST`, rejects traversal-shaped paths, bounds paths to 2,048 bytes, bounds bodies to 65,536 bytes, and requires a request ID of 1–128 bytes. The response contract contains `status`, `content_type`, `headers`, and `body`.

`frameworks/web/main.zp` demonstrates root, health, echo, not-found, traversal-rejection, and unsupported-method cases. The Web API layer now also includes reusable `api_contract.zp`, `dto_contract.zp`, `database_contract.zp`, `auth_contract.zp`, and `rate_limit_contract.zp` modules, with `api_contract_test.zp` covering 200/201/400/401/403/404/429 behavior, mapping, quota transitions, and policy failures. The detailed schema, threat controls, database boundary, authentication policy, rate-limit semantics, adapter pipeline, and Web-specific definition of done are documented in [`WEB_FRAMEWORK_EN.md`](WEB_FRAMEWORK_EN.md).

The Web starter and the Zepa-native scaffold define the request, response, DTO, database, authentication, rate-limit, migration, admin, and browser asset contracts. The current `host/zepa-host` package can translate these contracts to an operational Axum/Tower boundary, but it remains an adapter and must not become a second application framework. The long-term direction is for a native Zepa Web runtime to own the project lifecycle and invoke provider-neutral capabilities through explicit interfaces. The current `web_static` slice serves bounded UTF-8 text assets only; binary media, cache manifests, server-side rendering, and production asset fingerprints remain separate work.

A production native server must still define method/path normalization, maximum headers and body bytes, timeout, cancellation, error mapping, logging redaction, connection shutdown, readiness, and backpressure. These are runtime responsibilities and require dedicated implementation and test gates before a production claim is made.

## App starter

`frameworks/mobile/main.zp` models an application manifest containing a name, initial route, screens, and actions. It demonstrates that navigation and action policy can be expressed as ordinary data before selecting a native shell.

The first App implementation should generate or consume a shell rather than implement a custom renderer. Suitable host options include [Tauri](https://v2.tauri.app/) for a Rust/native-web shell, [Flutter](https://docs.flutter.dev/) for a widget-based multiplatform UI, or [React Native with Expo](https://reactnative.dev/docs/environment-setup) when the project needs the established JavaScript/native ecosystem. The Zepa contract should remain independent of the chosen renderer.

App adapters must define lifecycle events, foreground/background behavior, offline storage, IPC authentication, permission prompts, deep links, update/rollback behavior, and crash reporting. A screen map alone is not a mobile runtime.

## IoT starter

`frameworks/iot/main.zp` models a device identity, bounded sensor samples, an accepted-reading count, and a device state record. It deliberately simulates readings instead of touching GPIO, serial, Bluetooth, Wi-Fi, or a real broker.

The first IoT implementation should target a gateway or Linux/SBC process. It can use MQTT through an established client such as [Eclipse Paho](https://eclipse.dev/paho/) and should make topic policy, payload size, QoS, retained messages, reconnect behavior, duplicate handling, and offline replay explicit. For firmware, Zepa should initially generate bindings or communicate with an existing [ESP-IDF](https://docs.espressif.com/projects/esp-idf/en/latest/esp32/) or [Zephyr](https://docs.zephyrproject.org/latest/) component. A full Zepa interpreter on a small MCU remains out of scope because interrupts, DMA, `no_std`, flash/RAM budgets, watchdogs, and board support require a different execution boundary. [Embassy](https://embassy.dev/book/) is a useful reference for those embedded constraints.

IoT adapters must reject malformed or oversized telemetry, authenticate device identity, make commands idempotent, record a correlation identifier, support safe reconnect, and define what happens after reset or brownout. A successful simulated loop is not hardware-in-the-loop evidence.

## AI starter

The AI starter is a contract example only. It models prompt and response records without contacting a provider or storing credentials. A future provider adapter must define model selection, timeout, request/response size limits, retry policy, quota errors, prompt/response redaction, content handling, and audit retention.

## Capability and security contract

Every real adapter should receive an explicit host capability object rather than ambient access. At minimum, the boundary should carry:

| Field | Requirement |
|---|---|
| `capability` | Stable name such as `web.listen`, `iot.publish`, or `app.storage.read` |
| `identity` | Authenticated caller/device/app identity; never inferred only from a string field |
| `limits` | Input, output, task, timeout, queue, and payload bounds |
| `deadline` | Monotonic deadline or documented poll budget |
| `cancellation` | Cooperative cancellation and resource-close behavior |
| `idempotency_key` | Required for commands that may be retried |
| `trace_id` | Correlates domain result, host operation, and audit record |
| `redaction` | Secret/token/password fields excluded from diagnostics |
| `error` | Stable typed category rather than an unstructured provider string |
| `replay_class` | Whether the operation is pure, input-deterministic, runtime-dependent, or external I/O |

The host must default to deny. A denied capability must produce a deterministic typed error before an external side effect. Runtime logical budgets are useful but are not a replacement for an OS sandbox, network egress policy, process identity, or secret manager.

## Testing and acceptance

Every Framework starter should have four kinds of evidence:

1. **Executable smoke:** `zepa check`, `zepa build`, and `zepa run main.zp` succeed from a clean directory with a committed lockfile.
2. **Contract assertions:** Valid output shape, deterministic ordering, and representative error/edge behavior are asserted in Zepa source or host tests.
3. **Negative security cases:** Oversized input, unsupported capability, malformed route/topic/action, and missing identity are rejected before side effects.
4. **Adapter parity:** The fake host and real host produce the same normalized domain result for the same fixture, while external errors remain typed and traceable.

The CI gate should fail if a starter contains undeclared dependencies, a missing lockfile, unresolved placeholder imports, unsupported aspirational syntax, or a documentation claim that calls a contract prototype a production runtime.

## What is deliberately not implemented in v0.1

The Framework branch now provides a Zepa-native Web project scaffold, CLI validation commands, binary-safe static assets, SPA fallback, and a bilingual frontend integration guide. It still does not provide a custom mobile renderer, MCU interpreter, MQTT client, OTA manager, cloud deployment command, provider-neutral ORM/database driver, session store, built-in admin UI, or provider-specific AI client. Those capabilities require explicit contracts and security evidence rather than aspirational syntax.

The `zepa-host` adapter remains available under `host/zepa-host` as an operational reference boundary. It provides Axum/Tower HTTP handling, capability-facing traits, typed DTO mapping, bounded request/response handling, deterministic tests, structured errors, sensitive-header redaction, and graceful shutdown. Its detailed setup is documented in [`ZEPA_HOST_EN.md`](ZEPA_HOST_EN.md), while the Zepa-first project workflow is documented in [`ZEPA_WEB_NATIVE_EN.md`](ZEPA_WEB_NATIVE_EN.md). Real native runtime embedding, database/authentication providers, shared quota storage, TLS, and deployment-specific evidence remain separate follow-up work.

## Definition of done for Framework Foundation v0.1

The Framework Foundation is complete when all four starters have valid manifests and lockfiles, use only current Zepa syntax, pass clean smoke validation, document their non-production boundary, expose deterministic domain records, contain no secret or unrestricted host access, and are linked from the bilingual documentation navigation. Real platform adapters are separate milestones and must not be implied by the starter directory alone.

## References

[1]: https://docs.rs/axum/latest/axum/ — Axum HTTP routing and request-handling documentation
[2]: https://v2.tauri.app/ — Tauri desktop and mobile application shell documentation
[3]: https://docs.flutter.dev/ — Flutter multiplatform UI toolkit documentation
[4]: https://reactnative.dev/docs/environment-setup — React Native and Expo environment guidance
[5]: https://eclipse.dev/paho/ — Eclipse Paho MQTT client project
[6]: https://docs.zephyrproject.org/latest/ — Zephyr RTOS and embedded platform documentation
[7]: https://docs.espressif.com/projects/esp-idf/en/latest/esp32/ — Espressif ESP-IDF documentation
[8]: https://embassy.dev/book/ — Embassy embedded async framework documentation
[9]: https://github.com/hidecard/zepa/blob/master/docs/ASYNC_BOUNDARIES_EN.md — Zepa v2.2.7 async boundary contract
[10]: https://github.com/hidecard/zepa/blob/master/SECURITY.md — Zepa security policy and untrusted-execution boundary
