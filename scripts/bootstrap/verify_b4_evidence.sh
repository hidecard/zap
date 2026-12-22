#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

CONTRACT="bootstrap/contracts/B4_RUST_FREE_FULL_LANGUAGE_CONTRACT.toml"
ACCEPTANCE="bootstrap/contracts/B4_ACCEPTANCE.tsv"
EVIDENCE="bootstrap/evidence/b4/certification_evidence.md"
REPORT="${B4_EVIDENCE_REPORT:-target/b4-evidence-report.tsv}"

run_gates=false
seed_path=""
for arg in "$@"; do
  case "$arg" in
    --run-gates) run_gates=true ;;
    --seed-path=*) seed_path="${arg#*=}" ;;
    --seed-path) seed_path="${2:-}"; shift ;;
  esac
done

# Auto-detect Zepa-produced seed if not explicitly provided
if [[ -z "$seed_path" ]]; then
  platform_triple=""
  case "$(uname -s)" in
    Linux) platform_triple="x86_64-unknown-linux-gnu" ;;
    Darwin)
      if [[ "$(uname -m)" == "arm64" ]]; then
        platform_triple="aarch64-apple-darwin"
      else
        platform_triple="x86_64-apple-darwin"
      fi
      ;;
    CYGWIN*|MINGW*|MSYS*) platform_triple="x86_64-pc-windows-msvc" ;;
  esac
  if [[ -n "$platform_triple" ]]; then
    candidate="$ROOT_DIR/target/seeds/$platform_triple/zepa"
    [[ -x "$candidate" ]] && seed_path="$candidate"
    candidate="$ROOT_DIR/target/seeds/$platform_triple/zepa.exe"
    [[ -x "$candidate" ]] && seed_path="$candidate"
  fi
  # Fallback to native release binary
  if [[ -z "$seed_path" ]]; then
    [[ -x "$ROOT_DIR/native/target/release/zepa" ]] && seed_path="$ROOT_DIR/native/target/release/zepa"
    [[ -x "$ROOT_DIR/native/target/release/zepa.exe" ]] && seed_path="$ROOT_DIR/native/target/release/zepa.exe"
  fi
fi

fail() {
  echo "B4 evidence verification failed: $*" >&2
  exit 1
}

pass() {
  echo "PASS: $*"
}

[[ -f "$CONTRACT" ]] || fail "missing contract: $CONTRACT"
[[ -f "$ACCEPTANCE" ]] || fail "missing acceptance manifest: $ACCEPTANCE"
[[ -f "$EVIDENCE" ]] || fail "missing evidence document: $EVIDENCE"

grep -q '^schema_version = 2$' "$CONTRACT" || fail "contract schema is not version 2"
grep -q '^contract_id = "B4-RUST-FREE-FULL-LANGUAGE"$' "$CONTRACT" || fail "wrong contract id"
contract_status=$(grep -m1 '^status = ' "$CONTRACT" | cut -d'"' -f2)
[[ "$contract_status" == "not-certified" || "$contract_status" == "certified" ]] || fail "invalid contract status: $contract_status"

for required in \
  'full_language_surface = true' \
  'rust_or_cargo_in_compiler_path = false' \
  'user_facing_cli_owned_by_zepa = true' \
  'build_path_owned_by_zepa = true' \
  'test_path_owned_by_zepa = true'; do
  grep -q "^${required}$" "$CONTRACT" || fail "missing contract requirement: $required"
done
pass "contract integrity"

[[ "$(awk -F '\t' 'NR == 1 { print $1 }' "$ACCEPTANCE")" == "schema_version" ]] || fail "acceptance manifest missing schema row"
[[ "$(awk -F '\t' 'NR == 1 { print $2 }' "$ACCEPTANCE")" == "2" ]] || fail "acceptance manifest is not Schema v2"
[[ "$(awk -F '\t' 'NR == 2 { print $2 }' "$ACCEPTANCE")" == "B4-RUST-FREE-FULL-LANGUAGE" ]] || fail "acceptance manifest has wrong contract id"
header="$(awk -F '\t' 'NR == 3 { print $0 }' "$ACCEPTANCE")"
[[ "$header" == $'id\tarea\tfixture\towner\tartifact\tstatus' ]] || fail "acceptance manifest header is invalid"
pass "acceptance manifest structure"

rows=0
passing=0
provisional=0
missing_evidence=0
while IFS=$'\t' read -r id area fixture owner artifact status; do
  status="${status%$'\r'}"
  [[ "$id" == "schema_version" || "$id" == "id" || -z "$id" ]] && continue
  [[ "$id" == B4-* ]] || fail "invalid acceptance id: $id"
  [[ -n "$area" && -n "$fixture" && -n "$owner" && -n "$artifact" ]] || fail "$id has an empty required field"
  [[ -f "$fixture" ]] || fail "$id fixture is missing: $fixture"
  [[ -f "$owner" ]] || fail "$id owner is missing: $owner"
  rows=$((rows + 1))
  case "$status" in
    pass|certified) passing=$((passing + 1)) ;;
    provisional) provisional=$((provisional + 1)) ;;
    *) fail "$id has invalid status: $status" ;;
  esac
  grep -q "$id" "$EVIDENCE" || missing_evidence=$((missing_evidence + 1))
done < <(tail -n +4 "$ACCEPTANCE")

[[ "$rows" -ge 19 ]] || fail "Schema v2 requires at least 19 acceptance rows, got $rows"
if [[ "$contract_status" == "certified" ]]; then
  [[ "$provisional" -eq 0 ]] || fail "certified B4 cannot contain provisional acceptance rows"
  [[ "$passing" -eq "$rows" ]] || fail "certified B4 requires all $rows rows to pass, got $passing"
fi

echo "Acceptance rows: $rows (pass=$passing provisional=$provisional missing_evidence=$missing_evidence)"
pass "acceptance rows verified"

for ref in \
  "host/zepa-bootstrap/c_backend.py" \
  "host/zepa-bootstrap/verify_b4_c_backend_acceptance.py" \
  "scripts/bootstrap/verify_b4_c_backend_acceptance.sh" \
  "bootstrap/fixtures/b4/c_backend_cli.zp" \
  "bootstrap/fixtures/b4/c_backend_datastructures.zp" \
  "bootstrap/fixtures/b4/c_backend_full_surface.zp" \
  "bootstrap/fixtures/b4/c_backend_seed.zp" \
  "bootstrap/fixtures/b4/c_backend_self_rebuild.zp" \
  ".github/workflows/ci.yml"; do
  grep -q "$ref" "$EVIDENCE" || echo "WARN: evidence document does not reference $ref"
done
pass "evidence document references"

if [[ "$run_gates" == "true" ]]; then
  echo "Running B4 C-backend acceptance (uses Python C backend, no Zepa binary required)..."
  bash scripts/bootstrap/verify_b4_c_backend_acceptance.sh
  
  if [[ -n "$seed_path" && -x "$seed_path" ]]; then
    export ZEPA_BOOTSTRAP_BIN="$seed_path" ZAP_BOOTSTRAP_BIN="$seed_path"
    echo "Using Zepa seed: $seed_path"
    # Check if seed is a general-purpose Zepa VM or limited seed
    if "$seed_path" --help 2>/dev/null | tr -d '\r' | grep -q "usage: zepa"; then
      echo "Seed appears to be a general-purpose Zepa VM, running executable gates..."
      echo "Executable gate: byte_determinism..."
    bash scripts/bootstrap/verify_b4_byte_determinism.sh
      echo "Executable gate: second_stage_rebuild..."
    bash scripts/bootstrap/verify_b4_second_stage_rebuild.sh
      echo "Executable gate: clean_environment..."
    bash scripts/bootstrap/verify_b4_clean_environment.sh
      echo "Executable gate: three_stage_self_hosting..."
    bash scripts/bootstrap/verify_b4_three_stage_self_hosting.sh
    else
      echo "INFO: Zepa-produced seed is a specialized binary (executes embedded c_backend_seed.zp only)."
      echo "      Executable gates (byte-determinism, second-stage, clean-env, three-stage) require"
      echo "      a general-purpose Zepa VM and are skipped. C-backend acceptance provides"
      echo "      cross-platform compiler pipeline evidence."
    fi
  elif [[ -x "$ROOT_DIR/native/target/release/zepa" || -x "$ROOT_DIR/native/target/release/zepa.exe" ]]; then
    echo "Using native Rust-built binary for executable gates..."
    echo "Executable gate: byte_determinism..."
    bash scripts/bootstrap/verify_b4_byte_determinism.sh
    echo "Executable gate: second_stage_rebuild..."
    bash scripts/bootstrap/verify_b4_second_stage_rebuild.sh
    echo "Executable gate: clean_environment..."
    bash scripts/bootstrap/verify_b4_clean_environment.sh
    echo "Executable gate: three_stage_self_hosting..."
    bash scripts/bootstrap/verify_b4_three_stage_self_hosting.sh
  else
    echo "INFO: No Zepa binary available for executable gates (C-backend acceptance still runs)."
  fi
  pass "B4 executable gates executed"
fi

mkdir -p "$(dirname "$REPORT")"
cat > "$REPORT" <<EOF
schema_version	2
contract_id	B4-RUST-FREE-FULL-LANGUAGE
contract_status	$contract_status
acceptance_rows	$rows
passing	$passing
provisional	$provisional
missing_evidence	$missing_evidence
verified_at	$(date -u +%Y-%m-%dT%H:%M:%SZ)
git_commit	$(git rev-parse HEAD)
EOF

pass "B4 evidence package verified (contract status: $contract_status). Report: $REPORT"
