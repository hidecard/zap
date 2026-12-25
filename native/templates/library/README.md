# {{name}}

A small Zepa library, generated from the Zepa Studio `library`
template. `src/main.zp` defines reusable functions (`add`, `clamp`,
`is_even`, `greet`, `sum_list`) followed by a short demo that calls
them.

## About exports

This template deliberately uses no `export` keyword and makes no claim
about import/export syntax. The functions are plain top-level `fn`
definitions and the demo at the bottom of `src/main.zp` runs whenever
the file is executed. When you embed these functions in a larger
program, delete or comment out the demo section; how other files load
this one depends on the module support in your Zepa version, which this
template does not assume.

## Run

```sh
zepa run src/main.zp
```

Expected output:

```text
Hello, {{name}}!
add(2, 3) =
5
clamp(15, 0, 10) =
10
clamp(-4, 0, 10) =
0
4 is even
sum_list([1, 2, 3, 4]) =
10
```

## Test

```sh
zepa run tests/main_test.zp
```

Expected output:

```text
All tests passed!
```
