# Zepa Language Support for VS Code

This extension adds first-class `.zp` editing support for the Zepa programming language. It is intentionally dependency-light and uses the Zepa CLI already installed on the developer machine for workspace validation and execution.

## Features

| Feature | Description |
|---|---|
| Language registration | Recognizes `.zp` files as Zepa source files. |
| Syntax highlighting | Highlights declarations, keywords, types, literals, comments, operators, and standard-library calls. |
| Completion | Uses the Zepa LSP for workspace-aware symbols and falls back to built-in keywords, types, and functions. |
| Signature help | Shows function parameter labels and the active argument while typing a call. |
| Formatting | Formats a Zepa document through the LSP using normalized newlines, four-space indentation, and trimmed trailing whitespace. |
| Hover | Shows LSP documentation for functions, classes, modules, imports, and bindings. |
| Go to definition | Resolves top-level Zepa declarations through the LSP definition provider. |
| Workspace symbols | Makes Zepa declarations searchable through VS Code symbol search. |
| Rename | Resolves file-local lexical bindings, including parameters, closures, shadowing, and import aliases; cross-file rename remains unsupported. |
| Snippets | Includes functions, loops, conditionals, `try`/`catch`, imports, `main`, and `raise`. |
| Diagnostics | Receives `textDocument/publishDiagnostics` from the Zepa LSP and retains CLI JSON checking as a fallback. |
| Run current file | Runs `zepa run <file.zp>` in the integrated terminal or Output panel. |
| Workspace check | Runs `zepa check --json <workspace>` on demand. |

## Marketplace installation

The official **Zepa Language Support v2.2.0** extension is available from the [Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=ArkarYan.zap-language-support). This repository's canonical distributable source is the `vscode-extension/` directory. Install it from a terminal with:

```bash
code --install-extension ArkarYan.zap-language-support
```

After installation, reload VS Code if prompted and ensure the Zepa CLI is available on `PATH`.

## Installation from the repository

Open this folder in VS Code and choose **Extensions: Install from VSIX...** after creating a package with the repository script. For development, use **Developer: Install Extension from Location...** and select the `vscode-extension` directory.

The extension requires the Zepa CLI to be available as `zepa` on `PATH`, or configured explicitly through `zepa.executable`. The extension launches `zepa lsp` as a stdio JSON-RPC server and synchronizes open and changed `.zp` documents with it. The native server advertises full synchronization, consumes standard `params.contentChanges`, tracks newer document versions, negotiates UTF-8/UTF-16/UTF-32 positions, and rejects unsupported incremental edits safely.

## Commands

The Command Palette provides **Zepa: Run Current File**, **Zepa: Check Workspace**, and **Zepa: Restart Diagnostics**. A play button and context-menu entry are also shown when a `.zp` editor is active.

## Settings

```json
{
  "zepa.executable": "zepa",
  "zepa.enableLsp": true,
  "zepa.enableDiagnostics": true,
  "zepa.diagnosticDelay": 350,
  "zepa.runInTerminal": true
}
```

The LSP client uses standard `Content-Length` JSON-RPC framing and supports initialize, document open/change/close, completion, signature help, hover, definition, rename, document formatting, workspace symbols, and publish-diagnostics notifications. Signature help is triggered after `(` and `,`; document formatting is available through **Format Document** and **Format Selection** where supported by VS Code. Diagnostics are intentionally bounded by the native LSP and CLI and are refreshed after edits with a short debounce. The extension does not reimplement the Zepa parser; it consumes the CLI's stable JSON diagnostic boundary, which keeps editor behavior aligned with command-line behavior. Workspace indexing is capped at 256 documents, 32 import levels, and 32 MiB of source text. The native LSP currently exposes file-local rename only; review edits before automated refactoring.

## Development

Run `node scripts/test-extension.js` to validate the v2.2.0 manifest, canonical grammar, snippets, and extension JavaScript. Run `node scripts/package-extension.js` to create a repository-local `.vsix` package under `dist/`; the resulting archive is the release candidate produced from this canonical directory.
