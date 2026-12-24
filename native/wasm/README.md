# zepa-wasm

The real Zepa evaluator compiled to WebAssembly for the
[Zepa Studio](https://zepalang-dev.github.io/zepa-studio/) playground.

Builds `zepa-native` with `--no-default-features`: the `host` feature
(SQLite via rusqlite, HTTP/TLS via ureq, CLI/LSP/project/registry
modules) is excluded, and host capabilities (filesystem, network,
process, environment) are capability-blocked at runtime — the same
untrusted-mode policy the native runtime already enforces, always on.
Memory/output/depth/loop budgets from the native runtime still apply.
`now`/`utc_now`/`sleep` return a clear error in this build.

## Build

```sh
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown --manifest-path native/wasm/Cargo.toml
wasm-bindgen --target web --out-dir pkg --out-name zepa_wasm \
  native/wasm/target/wasm32-unknown-unknown/release/zepa_wasm.wasm
```

`wasm-bindgen-cli` must match the `wasm-bindgen` crate version pinned in
`Cargo.toml` (0.2.100).

## API

```js
import init, { run_zepa, zepa_wasm_version } from "./zepa_wasm.js";
await init();
JSON.parse(run_zepa('say "hi"')); // {"output":"hi\n","error":null}
```
