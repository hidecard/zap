# Benchmarks: how to run and read them

This guide explains how to run Zepa's benchmarks and how to read the output. It contains no benchmark results: numbers depend on your machine, so run the benchmarks yourself instead of trusting figures copied into documentation. For the harness design and methodology, see [BENCHMARK_HARNESS_EN.md](BENCHMARK_HARNESS_EN.md).

## Quick start

From the repository root, run the benchmark harness with the Zepa CLI:

```bash
zepa bench --json
```

`--json` is recommended: it produces machine-readable output you can save, diff, and aggregate. To keep a run for later comparison, redirect it to a file:

```bash
zepa bench --json > my-run.json
```

## Reading the output

Each benchmark reports, among other fields:

| Field | Meaning |
|---|---|
| `name` | Which benchmark ran |
| `median_ns` | Median wall-clock time per iteration, in nanoseconds |
| `p95_ns` | 95th-percentile time per iteration, in nanoseconds |
| `iterations` | How many timed iterations were measured |

When comparing two runs:

- Compare `median_ns` first; it is the most stable figure.
- Check `p95_ns` for tail behavior: a similar median with a much worse p95 means occasional slow iterations.
- Only compare runs from the same machine, under similar load, with the same build. Close other heavy programs first.
- Treat small differences as noise. Re-run before concluding a change helped or hurt.

## Aggregating several runs

If you saved several JSON runs, aggregate them with the helper script:

```bash
scripts/aggregate_benchmark.sh run1.json run2.json run3.json
```

The script prints, per benchmark, the median of the runs' `median_ns` values and the worst `p95_ns` seen, so one noisy run does not dominate the summary.

## Reporting results

When you share benchmark results (for example in an issue or pull request), include:

- the exact command you ran,
- your operating system and CPU,
- the commit you benchmarked,
- the raw JSON output, not just a summary.

Do not paste numbers from someone else's machine as if they were yours, and do not copy numbers from this or any other documentation: there are intentionally none here.
