# zepa check --json — diagnostic schema

**Current release line:** v2.11.19

`zepa check [--json] [dir|file.zp]` validates a project directory (default
`.`) or, with `--json` only, a single source file (non-JSON single-file
check is not supported; the path is treated as a project directory).
With `--json` it prints one JSON object (schema_version 1) to stdout.
For a single file, the success `project` field is the file path as given.

- Success (exit 0): `{"ok":true,"schema":"zepa.check","schema_version":1,"diagnostics":[],"project":"<name> <version> (main: <file>)"}`
- Failure (exit 1): `ok:false`, same `schema`/`schema_version`, a
  `diagnostics` array, and the first diagnostic also flattened at top level
  for legacy consumers. Each diagnostic: `code` (stable, e.g.
  `ZEPA-TYPE-001`), `kind`, `severity`, `file`, `line`, `column`, `message`,
  `notes`, `help`, `error`.
- Usage error (exit 2): same envelope with code `ZEPA-USAGE-001`;
  without `--json` the message goes to stderr, still exit 2.

Within schema_version 1 fields and codes are only added, never renamed or
removed; a breaking change bumps `schema_version`.
