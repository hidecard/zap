# {{name}}

A deterministic Zepa command-line task list, generated from the Zepa
Studio `cli` template. It builds a fixed list of tasks (maps in a list),
prints each one with a `[x]` / `[ ]` status label, and counts how many
are done.

The tasks are hard-coded in `src/main.zp`. This template makes no claim
about reading command-line arguments, environment variables, or files:
argv handling for Zepa programs is CLI-side roadmap work. When the CLI
exposes it, `make_task`, `status_label`, and `count_done` are the pieces
you would wire up to real input.

## Run

```sh
zepa run src/main.zp
```

Expected output:

```text
{{name}} task list
[x] Write Zepa code
[ ] Add more tasks
[x] Run it with zepa
Tasks done:
2
Tasks total:
3
```

## Test

```sh
zepa run tests/main_test.zp
```

Expected output:

```text
All tests passed!
```
