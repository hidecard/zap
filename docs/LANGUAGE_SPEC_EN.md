**Current release line:** v2.11.19
# Zepa Language Specification

**Purpose:** Canonical normative owner for Zepa syntax, typing, runtime behavior, diagnostics, compatibility, and version decisions.
**Navigation:** [Documentation hub](DOCUMENTATION_NAVIGATION_EN.md) · [Learning guide](LEARN_ZEPA_EN.md) · [Syntax reference](SYNTAX_GUIDE_EN.md) · [Stdlib reference](STDLIB_INDEX_EN.md) · [Package author guide](PACKAGE_EN.md) · [Runtime state](RUNTIME_STATE_EN.md) · [Deployment boundaries](DEPLOYMENT_EN.md)

**Specification status:** Normative foundation for Zepa v2.11.18

This document is the canonical index for language semantics. When an older guide conflicts with this document, the implementation and tests must be brought into alignment with this specification; a compatibility exception must be recorded explicitly rather than inferred from legacy behavior.

## 1. Source and execution model

A Zepa program is a UTF-8 source file with the `.zp` extension. The canonical native pipeline is **source → lexer → AST parser → evaluator**. The evaluator executes the parsed AST directly; function and method bodies are not reconstructed from source lines. A source file may be run directly with `zepa <file.zp>` or explicitly with `zepa run <file.zp>`.

Indentation delimits blocks. Statements include declarations, assignment, expression statements, `say`, `return`, conditionals, loops, functions, classes, and explicit module/import forms. The parser must reject malformed structure with a structured diagnostic rather than panicking.

## 2. Expressions and precedence

Operators bind from strongest to weakest in the following order:

| Level | Operators | Associativity |
|---|---|---|
| 1 | grouping `(...)`, calls, indexing, member access | left-to-right evaluation of the written chain |
| 2 | unary `-`, `not` | right-to-left |
| 3 | exponentiation and multiplicative arithmetic | left-to-right within each level |
| 4 | additive arithmetic and concatenation | left-to-right |
| 5 | comparisons: `<`, `<=`, `>`, `>=`, `==`, `!=` | left-to-right |
| 6 | `and` | left-to-right with short-circuiting |
| 7 | `or` | left-to-right with short-circuiting |

Parentheses are the normative escape hatch for ambiguous intent. Boolean operators short-circuit and must not evaluate an unreachable right-hand operand.

## 3. Values and typing

The core value categories are `text`, `number`, `bool`, `list`, `map`, `object`, `function`, `none`, and typed `result`/`option` forms where exposed by the runtime. Annotations may use primitive names and bounded generic forms such as `list<number>`, `map<text, number>`, `option<text>`, and `result<text>`. The `function` annotation accepts first-class callable values. `any` is an explicit escape hatch and does not imply runtime coercion.

Static checks validate declared annotations, collection element expectations, function arguments, return values, and control-flow narrowing where the implementation has enough information. Runtime checks remain authoritative at dynamic boundaries. A mismatch is reported through the structured diagnostic contract, not as an undocumented Rust panic or unstable string.

## 4. Functions, calls, and closures

A function has a name, ordered parameters, optional annotations, optional default expressions, an optional return annotation, and an AST body. A declared function name evaluates to a first-class callable value; that value can be assigned, passed as an argument, returned, and invoked through any callable expression. Arguments may be positional or named according to the call contract. Defaults are evaluated when the corresponding argument is omitted. Duplicate, unknown, multiply supplied, or non-callable invocations are errors, and arity/type failures use deterministic runtime messages. Closures capture the lexical environment defined by the implementation; ownership and cycle behavior must follow the memory contract. Callable values display as `<callable>` and serialize to the deterministic `{"__zepa_variant":"callable"}` marker; the marker is intentionally not deserializable because it does not carry executable code.

## 5. Control flow and modules

`if`/`else`, `while`, and `for` execute in source order. A loop condition is evaluated before every iteration. `return` exits the current function only. Explicit `module` and `import` declarations resolve relative, bounded paths in deterministic source order. Absolute paths, traversal components, malformed entries, and circular module graphs are rejected with stable diagnostics. Legacy `use` imports remain compatibility syntax where documented.

## 6. Runtime ownership and asynchronous boundaries

Object fields use the documented single-threaded `Rc<RefCell>` ownership model. Cyclic object graphs require an explicit cycle-breaking operation before the owning graph is discarded. The runtime is not thread-safe by default; this boundary is intentional.

The current async executor is deterministic and poll-budgeted. Language `async fn` calls schedule their completed values through the caller's `RuntimeState` and return a context-owned `ScheduledFuture`; `await` and `task_join` drive the executor before consuming the result, while `task_is_ready` observes readiness without polling. The runtime also provides joinable tasks, cancellation-aware joins, timeout propagation, and typed task failures. It is not a production I/O reactor. Blocking calls, socket readiness, worker scheduling, shutdown, and forced cancellation of foreign blocking work require the separate production boundary contract in `ASYNC_BOUNDARIES_EN.md`.

## 7. Diagnostics and compatibility

Every user-facing diagnostic must preserve severity, stable code, message, source location where available, notes, and help. CLI and LSP consumers share the same semantic diagnostic fields. Compatibility behavior must be labeled as one of: **normative**, **compatibility**, **deprecated**, or **rejected**. A behavior cannot become normative solely because an old fixture happens to accept it.

The current release line is v2.11.18. A semantics change requires a specification update, bilingual documentation parity, conformance tests, changelog entry, and an explicit version decision. Release artifacts must continue to pass the pinned Rust toolchain, formatting, strict Clippy, native tests, provenance, and signature gates. Future changes must use the bilingual [`COMPATIBILITY_CHANGE_TEMPLATE_EN.md`](COMPATIBILITY_CHANGE_TEMPLATE_EN.md) and [`COMPATIBILITY_CHANGE_TEMPLATE_MM.md`](COMPATIBILITY_CHANGE_TEMPLATE_MM.md) records.

## 8. Conformance ownership

The parser owns syntax and AST construction. The evaluator owns runtime expression and statement behavior. The diagnostics module owns the stable error contract. The registry module owns package transport, authentication, checksums, signatures, and cache policy. CI owns enforcement of the repository's declared gates. No subsystem may silently redefine another subsystem's contract.

## Feature coverage at v2.11.18

The current release line implements the following language features; this list is a closed-form summary that links each feature to the section that defines it.

| Feature | Defined in | Notes |
|---|---|---|
| Indentation-based blocks, `#` comments, `say` | §1 | Canonical pipeline: `source → lexer → AST parser → evaluator` |
| Numeric, text, boolean, list, map, none, object, function values | §3 | First-class callable values; `any` is the explicit escape hatch |
| `list<T>`, `map<K,V>`, `option<T>`, `result<T>` annotations | §3, §4 | Bounded generics; full generic declaration/inference is deferred |
| Functions, named/positional arguments, default values | §4 | `function` annotation accepts callable values |
| Lexical closures with captured environment | §4 | Bounded canonical AST closure slice shipped in v2.11.18; deferred to A3 generic expansion |
| `if`/`else`, `while`, `for ... in <list>`, `break`, `continue` | §5 | Literal-list `for` only; general iterators are deferred |
| `module`/`import` declarations and resolver | §5 | Deterministic source order; rejects absolute/traversal paths and cycles |
| `raise`/`try`/`catch` structured control flow | §5 | Bounded; bare `raise` is a parser error |
| Single-threaded `Rc<RefCell>` ownership | §6 | Explicit cycle breaking is required; no automatic collector |
| Async functions, `await`, `task_cancel`, `task_join`, `task_join_timeout` | §6 | Deterministic executor-backed scheduling; not a production I/O reactor |
| Result construction `ok(...)`/`err(...)`, `?` propagation | §4, §5 | `is_ok`/`is_err`/`unwrap_or` for safe access |
| Option construction `some(...)`/`option_none()`, `is_some` | §4, §5 | Branch-local narrowing remains a deferred design gate |
| Generic identity/same declarations, multiple-parameter substitution | §3, §4 | Bounded A3 slice; broader declaration coverage is deferred |

## Specification ownership index

The machine-readable rule-to-section-to-fixture map is [`SPEC_OWNERSHIP_INDEX.tsv`](SPEC_OWNERSHIP_INDEX.tsv), with the field and migration contract documented in [`SPEC_OWNERSHIP_EN.md`](SPEC_OWNERSHIP_EN.md) and [`SPEC_OWNERSHIP_MM.md`](SPEC_OWNERSHIP_MM.md). CI validates that every indexed English section, Burmese section, and fixture owner exists; the validator also enforces unique rule IDs and required domain coverage.

## Related normative contracts

The following documents provide detailed subcontracts and must remain bilingual with this specification:

| Contract | English | Burmese |
|---|---|---|
| Diagnostics | `DIAGNOSTIC_MODEL_EN.md` | `DIAGNOSTIC_MODEL_MM.md` |
| Memory | `MEMORY_MODEL_EN.md` | `MEMORY_MODEL_MM.md` |
| Async boundary | `ASYNC_BOUNDARIES_EN.md` | `ASYNC_BOUNDARIES_MM.md` |
| Syntax reference | `SYNTAX_GUIDE_EN.md` | `SYNTAX_GUIDE_MM.md` |
| Standard library | `STDLIB_TEXT_MATH_COLLECTION_EN.md` | `STDLIB_TEXT_MATH_COLLECTION_MM.md` |
| Bootstrap/self-hosting | `BOOTSTRAP_CONTRACT_EN.md` and [`bootstrap/contracts/BOOTSTRAP_CONTRACT_EN.md`](../bootstrap/contracts/BOOTSTRAP_CONTRACT_EN.md) | `BOOTSTRAP_CONTRACT_MM.md` and [`bootstrap/contracts/BOOTSTRAP_CONTRACT_MM.md`](../bootstrap/contracts/BOOTSTRAP_CONTRACT_MM.md) |

**Current limitation:** This is the canonical semantic foundation and navigation point. The expanded ownership index now covers 36 stable rules, including post-review LSP, standard-library determinism, memory-budget, registry-transport, benchmark-provenance, and release-version contracts. Remaining work is to migrate every other fragmented rule into this document or an explicitly linked normative subcontract, add parser/evaluator conformance fixtures for each rule, and record version ownership for unresolved legacy behavior.
