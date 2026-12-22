# Zepa Learning Path Curriculum

This guide provides a structured learning path from beginner to advanced Zepa programming. Each level builds on the previous one and includes practical exercises.

## Table of Contents

- [Level 1: Beginner](#level-1-beginner)
- [Level 2: Intermediate](#level-2-intermediate)
- [Level 3: Advanced](#level-3-advanced)
- [Level 4: Expert](#level-4-expert)
- [Project Ideas](#project-ideas)
- [Resources](#resources)

---

## Level 1: Beginner

**Prerequisites:** Basic programming knowledge (variables, functions, loops)

**Duration:** 1-2 weeks

### Topics

1. **Getting Started**
   - Install Zepa
   - Hello World program
   - Basic syntax structure
   - Running and debugging

2. **Core Concepts**
   - Variables and types (int, text, bool)
   - Arithmetic operations
   - String operations
   - Comments and code organization

3. **Control Flow**
   - `if` / `else` conditionals
   - `while` loops
   - `for` loops
   - `break` and `continue`

4. **Functions**
   - Defining functions
   - Parameters and return values
   - Function scope
   - Basic recursion

### Exercises

1. Write a program that calculates the sum of numbers from 1 to 100
2. Create a function that checks if a number is even or odd
3. Build a simple calculator that performs basic arithmetic
4. Write a program that prints a multiplication table

### Reference
- [Language Specification](LANGUAGE_SPEC_EN.md) - Sections 1-5
- [Learn Zepa](LEARN_ZEPA_EN.md) - Beginner tutorials

---

## Level 2: Intermediate

**Prerequisites:** Level 1 completion

**Duration:** 2-3 weeks

### Topics

1. **Data Structures**
   - Lists (creation, indexing, operations)
   - Maps (key-value pairs)
   - Structs (custom data types)
   - Nested data structures

2. **Advanced Functions**
   - Default parameters
   - Generic functions
   - Closures and captures
   - Higher-order functions

3. **Error Handling**
   - Option type (some/none)
   - Error type
   - Pattern matching
   - Safe error propagation

4. **Modules and Imports**
   - Creating modules
   - Importing symbols
   - Module scope
   - Reusable code organization

### Exercises

1. Build a todo list application with CRUD operations
2. Create a function that filters a list based on a predicate
3. Implement a simple hash map collision resolution
4. Write a module with reusable utility functions

### Reference
- [Language Specification](LANGUAGE_SPEC_EN.md) - Sections 6-10
- [Standard Library Index](STDLIB_INDEX_EN.md)
- [Package Guide](PACKAGE_EN.md)

---

## Level 3: Advanced

**Prerequisites:** Level 2 completion

**Duration:** 3-4 weeks

### Topics

1. **Object-Oriented Programming**
   - Classes and methods
   - Constructors
   - Inheritance
   - Member access and mutation

2. **Type System**
   - Type annotations
   - Generic types
   - Type inference
   - Type constraints

3. **Async Programming**
   - Tasks and async/await
   - Task scheduling
   - Resource limits
   - Async best practices

4. **Database Integration**
   - SQLite operations
   - Models and migrations
   - Query builders
   - Transactions

### Exercises

1. Build a REST API with web framework
2. Create a database-backed application
3. Implement async file processing pipeline
4. Build a class hierarchy for a domain model

### Reference
- [Language Specification](LANGUAGE_SPEC_EN.md) - Sections 11-15
- [Web Framework Guide](WEB_FRAMEWORK_EN.md)
- [Database Production Guide](DATABASE_PRODUCTION_EN.md)

---

## Level 4: Expert

**Prerequisites:** Level 3 completion

**Duration:** 4-6 weeks

### Topics

1. **Compiler Internals**
   - Bootstrap stages (B0-B4)
   - Type checking algorithms
   - Bytecode generation
   - Runtime execution

2. **Performance Optimization**
   - Benchmarking
   - Memory management
   - Algorithm optimization
   - Profiling techniques

3. **System Programming**
   - Filesystem operations
   - Process management
   - Network programming
   - System integration

4. **Package Ecosystem**
   - Creating packages
   - Publishing to registry
   - Dependency management
   - Semantic versioning

### Exercises

1. Contribute to the Zepa compiler
2. Build a custom LSP language server
3. Create a production-ready web application
4. Publish a reusable package to the registry

### Reference
- [Bootstrap Contract](../bootstrap/contracts/BOOTSTRAP_CONTRACT_EN.md)
- [Benchmark Harness](BENCHMARK_HARNESS_EN.md)
- [Registry Auth](REGISTRY_AUTH_EN.md)

---

## Project Ideas

### Beginner Projects
- [x] Hello World - Print "Hello, World!"
- [ ] Number Guessing Game - Random number with hints
- [ ] Temperature Converter - Celsius/Fahrenheit/Kelvin
- [ ] Simple Calculator - Basic arithmetic operations
- [ ] String Reverser - Reverse input strings

### Intermediate Projects
- [ ] Todo List - CRUD with file persistence
- [ ] Contact Manager - Store and search contacts
- [ ] File Analyzer - Count lines, words, characters
- [ ] Simple Game - Number guessing with scores
- [ ] Data Validator - Validate JSON-like structures

### Advanced Projects
- [ ] REST API - Web framework with endpoints
- [ ] CLI Tool - Command-line application
- [ ] Database App - SQLite-backed application
- [ ] Web Scraper - Fetch and parse web data
- [ ] Async Processor - Parallel file processing

### Expert Projects
- [ ] LSP Extension - VS Code language server
- [ ] Custom Package - Reusable library
- [ ] Compiler Contribution - Add language feature
- [ ] Performance Tool - Benchmarking framework
- [ ] System Monitor - Process/file watcher

---

## Resources

### Official Documentation
- [Language Specification](LANGUAGE_SPEC_EN.md)
- [Current Status](CURRENT_STATUS_EN.md)
- [Migration Guide](MIGRATION_GUIDE_EN.md)
- [Release Notes](RELEASE_2.11.18_EN.md)

### Learning Materials
- [Learn Zepa](LEARN_ZEPA_EN.md)
- [Examples](../examples/)
- [Syntax Guide](SYNTAX_GUIDE_EN.md)
- [Language Guide](LANGUAGE_GUIDE.md)

### Developer Tools
- [VS Code Extension](../vscode-extension/)
- [LSP Guide](ASYNC_LSP_EN.md)
- [Debugging Guide](RUNTIME_STATE_EN.md)
- [Testing Example](../examples/testing.zp)

### Community
- [GitHub Issues](https://github.com/hidecard/zepa/issues)
- [Contributing Guide](../CONTRIBUTING.md)
- [RFC Template](../RFC_TEMPLATE.md)
- [Security Policy](../SECURITY.md)

---

## Learning Checklist

### Level 1: Beginner
- [ ] Install Zepa and run hello world
- [ ] Understand basic types and operations
- [ ] Write if/else and loop programs
- [ ] Define and call functions
- [ ] Complete 3 beginner exercises

### Level 2: Intermediate
- [ ] Work with lists and maps
- [ ] Use default parameters and generics
- [ ] Handle errors with Option/Error types
- [ ] Create and import modules
- [ ] Complete 3 intermediate exercises

### Level 3: Advanced
- [ ] Define classes and methods
- [ ] Use type annotations and generics
- [ ] Write async code with tasks
- [ ] Integrate with SQLite database
- [ ] Complete 3 advanced exercises

### Level 4: Expert
- [ ] Understand bootstrap stages
- [ ] Profile and optimize code
- [ ] Work with system APIs
- [ ] Create and publish packages
- [ ] Complete 3 expert exercises

---

## Next Steps

After completing all levels:

1. **Contribute to Zepa** - Open a pull request to fix a bug or add a feature
2. **Build a Real Project** - Create a production-ready application
3. **Share Your Knowledge** - Write tutorials or help others learn
4. **Stay Updated** - Follow the [roadmap](ROADMAP_EN.md) and changelog

---

## Tips for Success

1. **Practice Daily** - Code every day, even for 15 minutes
2. **Read Source Code** - Study examples and the compiler implementation
3. **Build Projects** - Apply knowledge to real problems
4. **Ask Questions** - Use GitHub issues when stuck
5. **Teach Others** - Explaining concepts reinforces learning

---

## Getting Help

If you're stuck:

- Check the [Language Specification](LANGUAGE_SPEC_EN.md)
- Review [Examples](../examples/)
- Search [GitHub Issues](https://github.com/hidecard/zepa/issues)
- Open a new issue with your question

---

## Appendix: Staged Path with Checkpoints (added 2026-12-09)

> **Source and scope.** Everything above (Levels 1–4, Project Ideas, Resources, Learning Checklist, Next Steps, Tips for Success, Getting Help) is the existing master curriculum, reproduced verbatim. This appendix adds **only** the genuinely new material from the Step 15 draft (148 lines, prepared 2026-12-09 at master `8611bc42`, release line v2.11.18). The draft's Stage 1–3 reading lists largely restate Levels 1–3 above, so they are **not** copied in full here — only the parts with no counterpart in the master curriculum are carried over: the three checkpoints with acceptance criteria, the section map into `LEARN_ZEPA_EN.md`, the curriculum map, the current B4 boundary, the explicit non-promises, and maintenance / bilingual notes. Section numbers, document names, and links below are taken from the draft as written; they were **not** re-verified against the master docs tree in this pass. The draft's own rule still applies: where a stage references material that does not exist yet, it is marked **TODO (owner)** and no link is invented.

**How to use this appendix:** work through the levels above in order, and treat each checkpoint below as the gate for its stage. Do not skip a checkpoint; later stages assume its skills. Each checkpoint is a small program you can write and run with `zepa run`.

### Section map (from the draft)

| Stage | `LEARN_ZEPA_EN.md` sections | Outcome |
|---|---|---|
| 1 Beginner | §2–§9, §12–§15 | Run and test small Zepa programs |
| 2 Intermediate | §10–§11, §16–§20 | Ship a tested JSON API with SQLite |
| 3 Advanced | §21–§22, plus the runtime / spec contracts listed in Stage 3.1 of the draft | Contribute to Zepa with passing tests |

Stage 1 core sequence (draft §1.2): §5 Values and Variables → §6 Operators and Expressions → §7 Conditions and Loops → §8 Functions (default/named arguments §8.1, closures §8.2) → §9 Lists, Maps, and JSON → §12 Result and Option (handle a missing map key with `get` + `Option`) → §13 Errors and Diagnostics. Stage 1 also points at §14 Standard Library Essentials (§14.1 text/math, §14.2 files/paths, §14.3 environment/time, §14.4 HTTP/processes), the [Standard Library Index](STDLIB_INDEX_EN.md), the [Stability Policy](STDLIB_POLICY_EN.md), the [Syntax Reference](SYNTAX_GUIDE_EN.md), and §15 Test, Format, Lint, and Build. Verify with `zepa --version` (draft expects `2.11.18`) and run the "Hello, Zepa" program in §3; if installation fails, see §24 Troubleshooting and `make doctor` in the repository README.

### ✅ Checkpoint 1 — CLI text tool (gates Stage 1)

Write a program that reads a text file with `read_text`, counts lines/words/characters, and prints a summary map as JSON. It must:

- accept the file path as a program argument,
- report a clean error (not a crash) when the file does not exist — use `exists` first,
- pass `zepa check` and `zepa test` (see [§15, Test, Format, Lint, and Build](LEARN_ZEPA_EN.md)).

### ✅ Checkpoint 2 — Small web service (gates Stage 2)

Build a JSON API with two endpoints (create + list), SQLite persistence, and a `zepa test` suite covering the happy path and one validation failure. It must:

- validate request bodies with `web_validate_request`,
- return structured errors, never a stack trace,
- run behind the deployment checklist in the [Cloud Deployment Guide](DEPLOYMENT_CLOUD_EN.md) (TLS, secrets, sandbox, quota) before you expose it beyond localhost.

Stage 2 reading (draft §§2.1–2.5, condensed): §10 Classes and Objects, §11 Modules, Imports, and Workspaces, §16 Project Manifest and Dependencies, and the [Package Guide](PACKAGE_EN.md) (`zepa.toml`, `zepa.lock`, `zepa install`); §17 Web Development with Zepa and the [Zepa-first Web Guide](ZEPA_WEB_NATIVE_EN.md); §18 Database and Migrations and the [Database Provider Strategy](DATABASE_PROVIDER_STRATEGY_EN.md) — practice: persist the web app's data in SQLite, write one migration and roll it back; §19 Async Programming and the [Async Boundaries](ASYNC_BOUNDARIES_EN.md) contract — especially what is cancellable, what has a poll budget, and what is explicitly unsupported (no production reactor yet) — practice: run two bounded tasks with `spawn`/`task_join_timeout` and verify a timeout produces the documented `TimedOut` diagnostic; §20 LSP and Editor Workflow and the [Async/LSP Guide](ASYNC_LSP_EN.md) — install the canonical VS Code extension from `vscode-extension/` and confirm hover, completion, and diagnostics work. Known limits (draft): rename is file-local only; incremental range changes are unsupported (full document sync).

### ✅ Checkpoint 3 — First contribution (gates Stage 3; graduation criterion)

Submit a pull request that fixes a documentation gap, adds a conformance fixture, or extends a test — with tests passing and bilingual docs updated where a public surface changed. A merged docs/test PR is the graduation criterion for this stage.

Stage 3 reading (draft §§3.1–3.4, condensed): §21 Runtime Safety and Advanced Practices and §22 A Complete Small Example; the [Memory Model](MEMORY_MODEL_EN.md), [Diagnostic Model](DIAGNOSTIC_MODEL_EN.md), [Runtime State](RUNTIME_STATE_EN.md), and [Memory Budget / Object Store](MEMORY_BUDGET_OBJECT_STORE_EN.md) contracts; the [Language Specification](LANGUAGE_SPEC_EN.md) with the [Specification Ownership Index](SPEC_OWNERSHIP_INDEX.tsv) beside it; the [Bootstrap Contract](BOOTSTRAP_CONTRACT_EN.md), the [B4 Certification Action Plan](B4_CERTIFICATION_ACTION_PLAN.md), and the [Rust-independence Roadmap](RUST_INDEPENDENCE_ROADMAP_EN.md); the [Release Version Policy](RELEASE_VERSION_POLICY_EN.md) and the [Benchmark Harness](BENCHMARK_HARNESS_EN.md). Run `make doctor`, then `make test`, on a clean checkout before submitting anything. For public API changes, follow the stability-policy checklist: catalog metadata, English + Burmese docs, regression test, compatibility record. Pick a `good first issue` (see the [Community & Adoption Tracker](M7_ADOPTION_TRACKER.md) §2.1 for labels), then follow the onboarding path in the tracker §2.2.

### Current boundary — B4 is not certified (as stated in the draft)

Understand the current boundary (draft, master `8611bc42`): B4 is **not certified**. Bounded Zepa-owned backend slices exist (including the 31-builtin call-dispatch manifest), but full production ownership and Rust-free seed provenance remain open. Do not claim self-hosting in any contribution or post until B4 is certified. Optional deep dive: `bootstrap/b4/c_backend.zp` (Zepa-owned C backend) and `host/zepa-bootstrap/c_backend.py` (Python reference lowering).

### Curriculum map (from the draft)

| Stage | Core docs | Outcome |
|---|---|---|
| 1 Beginner | LEARN_ZEPA_EN.md §2–§9, §12–§15; STDLIB_INDEX_EN.md; SYNTAX_GUIDE_EN.md | Run and test small Zepa programs |
| 2 Intermediate | LEARN_ZEPA_EN.md §10–§11, §16–§20; PACKAGE_EN.md; ZEPA_WEB_NATIVE_EN.md; DATABASE_PROVIDER_STRATEGY_EN.md; ASYNC_BOUNDARIES_EN.md; DEPLOYMENT_CLOUD_EN.md | Ship a tested JSON API with SQLite |
| 3 Advanced | LANGUAGE_SPEC_EN.md; MEMORY_MODEL_EN.md; BOOTSTRAP_CONTRACT_EN.md; B4_CERTIFICATION_ACTION_PLAN.md; RELEASE_VERSION_POLICY_EN.md | Contribute to Zepa with passing tests |

### What this path deliberately does not promise (from the draft)

- **No video course yet.** The [Community & Adoption Tracker](M7_ADOPTION_TRACKER.md) §5.1 lists 10 planned tutorial videos; none are published as of 2026-12-09. Do not link learners to a channel that does not exist.
- **No interactive playground.** There is no public hosted Zepa playground; all practice is local (`zepa run`, `zepa test`).
- **No v3.0 migration content.** The next major version is not planned; see [Major-Version Migration Readiness](MIGRATION_V3_READINESS_EN.md) for what a future major *could* contain, and the [Version Migration Guide](MIGRATION_GUIDE_EN.md) for released transitions.

### Maintenance (from the draft)

- Owner: docs maintainers. Review this path on every minor release; update the release-line stamp, checkpoint expectations, and any link that moved.
- Bilingual rule: a Burmese `LEARNING_PATH_MM.md` should accompany this file before it is linked from the documentation hub; it does not exist yet — **TODO (owner)**.
- Feedback: open an issue on [hidecard/zepa](https://github.com/hidecard/zepa/issues) with label `docs` if a stage is unclear, a checkpoint is unachievable, or a link is broken.
