# Zap AI-Agent Tools — doctor, fmt, lint

Machine-readable environment, formatting, and style checks for AI agents
and CI. All three commands accept `--json` and emit a versioned envelope:
`{"ok":bool,"schema":"zap.doctor|zap.fmt|zap.lint","schema_version":1,...}`.
Within schema_version 1, fields and codes are only added, never renamed
or removed. Exit codes everywhere: 0 ok, 1 findings/failure, 2 usage.

## zap doctor

`zap doctor [--json] [dir]` checks the runtime version, platform,
project directory, `zap.toml` manifest, and that the manifest `main`
file exists. Each check reports `name`, `status` (`ok`/`warn`/`fail`),
and `detail`. No manifest in the current directory is a warning; an
explicit directory without a manifest, or a missing `main` file, fails.
This complements `scripts/doctor.sh` / `make doctor`, which checks the
developer build environment inside a repository checkout.

## zap fmt

`zap fmt [--check] [--json] <file.zp>` formats in place (tabs to spaces,
trailing whitespace removed). `--check` never writes: it exits 1 with
`"changed":true` when the file would be reformatted, so agents and CI
can verify formatting without mutating files. Plain `zap fmt file`
keeps its legacy silent behavior.

## zap lint

`zap lint [--json] <file.zp>` reports style diagnostics. JSON entries
carry `code`, `kind`, `severity`, `file`, `line`, `column`, `message`.
Codes mirror the LSP: `ZAP-STYLE-001` tabs, `ZAP-STYLE-002` trailing
whitespace, `ZAP-STYLE-003` line over 120 characters, all warnings.
Without `--json`, output stays the legacy `path: line N: message` text.

## Errors

Usage errors (unknown flag, missing or extra argument) exit 2 with code
`ZAP-USAGE-001` in JSON mode. File read/write errors exit 1 with code
`ZAP-IO-001`. Current limits: single file only for fmt/lint, the
formatter does not parse source, and lint has three style rules.
