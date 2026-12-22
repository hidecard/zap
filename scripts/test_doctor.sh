#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT_DIR"

ready_output=$(ZEPA_BIN=/bin/echo bash scripts/doctor.sh)
grep -Fq 'Environment ready: all doctor checks passed.' <<<"$ready_output"
grep -Fq 'runtime-binary     available (/bin/echo)' <<<"$ready_output"

incomplete_output=$(ZEPA_BIN=/definitely/missing/zepa bash scripts/doctor.sh)
grep -Fq 'Environment incomplete:' <<<"$incomplete_output"
grep -Fq 'No tests were run.' <<<"$incomplete_output"

set +e
ZEPA_BIN=/definitely/missing/zepa bash scripts/doctor.sh --strict >/tmp/zepa-doctor-strict-output 2>&1
strict_status=$?
set -e
[[ "$strict_status" -eq 1 ]]
grep -Fq 'Environment incomplete:' /tmp/zepa-doctor-strict-output
rm -f /tmp/zepa-doctor-strict-output

printf 'doctor regression harness passed\n'
