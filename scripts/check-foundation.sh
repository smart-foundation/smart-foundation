#!/bin/sh
# smart-foundation — the foundation repo's own self-check.
#
# Every check below is the foundation holding itself to its own laws:
#   * the required entry points are present
#   * inventory.json is valid JSON and does not drift from a fresh generation
#   * the generator is deterministic (two runs, byte-identical)
#   * every law L1..L8 is stated in LAWS.md and mapped in GATES.md
#   * every decision 0001..0005 has a receipt with a markdown heading
#
# POSIX sh, no bashisms. `set -o pipefail` is requested but is not in POSIX and
# dash (the /bin/sh on this box) rejects it outright, so it is enabled only
# where the shell has it; no check below depends on a pipeline's exit status.
#
# Quiet unless something fails. Exits 0 when every check passes, 1 otherwise.

set -eu
if (set -o pipefail) 2>/dev/null; then
  set -o pipefail
fi

REPO_ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$REPO_ROOT"

PASSED=0
FAILED=0

ok() {
  PASSED=$((PASSED + 1))
}

bad() {
  FAILED=$((FAILED + 1))
  printf 'FAIL: %s\n' "$1" >&2
}

SKIPPED=0

skip() {
  SKIPPED=$((SKIPPED + 1))
  printf 'SKIP: %s (%s)\n' "$1" "${2:-no reason given}" >&2
}

TMPBASE=${TMPDIR:-/tmp}
OUT=$(mktemp "$TMPBASE/smart-foundation-check.XXXXXX") || {
  printf 'FAIL: cannot create a temporary file\n' >&2
  exit 1
}

run_check() {
  desc=$1
  shift
  if "$@" >"$OUT" 2>&1; then
    ok
    return 0
  fi
  bad "$desc"
  if [ -s "$OUT" ]; then
    while IFS= read -r line; do
      printf '    %s\n' "$line" >&2
    done < "$OUT"
  fi
  return 0
}

# --- required entry points -------------------------------------------------

for f in README.md CHARTER.md LAWS.md GATES.md FROZEN.md FREEZE-TEMPLATE.md \
         inventory.json scripts/inventory.py scripts/check-foundation.sh \
         conformance/README.md; do
  if [ -f "$f" ]; then
    ok
  else
    bad "missing required file: $f"
  fi
done

if [ -d decisions ]; then
  ok
else
  bad "missing required directory: decisions/"
fi

# --- inventory -------------------------------------------------------------

run_check "inventory.json is not valid JSON" \
  python3 -c 'import json; json.load(open("inventory.json"))'

if [ -f inventory.json ] && [ -f scripts/inventory.py ]; then
  SNAP=$(mktemp "$TMPBASE/smart-foundation-snap.XXXXXX") || SNAP=
  GEN1=$(mktemp "$TMPBASE/smart-foundation-gen1.XXXXXX") || GEN1=
  GEN2=$(mktemp "$TMPBASE/smart-foundation-gen2.XXXXXX") || GEN2=
  TS1=$(mktemp "$TMPBASE/smart-foundation-ts1.XXXXXX") || TS1=
  TS2=$(mktemp "$TMPBASE/smart-foundation-ts2.XXXXXX") || TS2=

  cp inventory.json "$SNAP"

  restore_inventory() {
    if [ -n "${SNAP:-}" ] && [ -f "$SNAP" ]; then
      cp "$SNAP" inventory.json || :
    fi
  }
  trap 'restore_inventory' EXIT

  # The drift comparison needs the Foundation's trees to be present next to
  # this repository. Where they are not (a CI runner that checks out only
  # this repository), the drift check is a SKIP with its reason stated, and
  # the determinism checks below still run.
  SCAN_ROOT="${SMART_FOUNDATION_SCAN_ROOT:-$(dirname "$(pwd)")}"
  COMMITTED_ROOT=$(python3 -c 'import json;print(json.load(open("inventory.json")).get("scan_root",""))' 2>/dev/null || true)
  # The committed scan_root is the stable marker "." (this repository's
  # parent directory, where the trees live) -- the same meaning both
  # Python scripts use. Resolve it (and any other relative value,
  # taken relative to that parent) before comparing, so the drift
  # check still runs on this machine instead of being skipped. An
  # absolute value from an older inventory is compared as written.
  case "$COMMITTED_ROOT" in
    ".") COMMITTED_ROOT=$(dirname "$(pwd)") ;;
    "") ;;
    /*) ;;
    *) COMMITTED_ROOT="$(dirname "$(pwd)")/$COMMITTED_ROOT" ;;
  esac
  if [ -n "$COMMITTED_ROOT" ] && [ "$COMMITTED_ROOT" != "$SCAN_ROOT" ]; then
    skip "scripts/inventory.py --check does not report drift" \
      "the committed inventory was generated for $COMMITTED_ROOT; this run scans $SCAN_ROOT (machine artifact)"
    skip "inventory.json has drifted from a fresh generation" \
      "the committed inventory was generated for $COMMITTED_ROOT; this run scans $SCAN_ROOT (machine artifact)"
    DRIFT_SKIPPED=1
  elif [ -d "$SCAN_ROOT/smart-protocol-official/schema" ]; then
    run_check "scripts/inventory.py --check does not report drift" \
      python3 scripts/inventory.py --check
  else
    skip "scripts/inventory.py --check does not report drift" \
      "the Foundation's trees are not present at $SCAN_ROOT (machine gate, runs on the machine)"
  fi

  run_check "scripts/inventory.py runs" \
    python3 scripts/inventory.py
  cp inventory.json "$GEN1"

  run_check "scripts/inventory.py runs a second time" \
    python3 scripts/inventory.py
  cp inventory.json "$GEN2"

  if cmp -s "$GEN1" "$GEN2"; then
    ok
  else
    bad "inventory generation is not deterministic: two runs are not byte-identical"
  fi

  if cmp -s "$SNAP" "$GEN1"; then
    ok
  elif [ "${DRIFT_SKIPPED:-0}" = "1" ]; then
    ok
  elif [ ! -d "$SCAN_ROOT/smart-protocol-official/schema" ]; then
    skip "inventory.json has drifted from a fresh generation" \
      "the Foundation's trees are not present at $SCAN_ROOT (machine gate, runs on the machine)"
  else
    bad "inventory.json has drifted from a fresh generation"
  fi

  run_check "scripts/inventory.py --no-timestamp runs" \
    python3 scripts/inventory.py --no-timestamp
  cp inventory.json "$TS1"

  run_check "scripts/inventory.py --no-timestamp runs a second time" \
    python3 scripts/inventory.py --no-timestamp
  cp inventory.json "$TS2"

  if cmp -s "$TS1" "$TS2"; then
    ok
  else
    bad "inventory generation with --no-timestamp is not deterministic"
  fi

  restore_inventory
  trap - EXIT
fi

# --- laws ------------------------------------------------------------------

run_check "LAWS.md and GATES.md do not cover every law L1..L8" \
  python3 -c '
import re, sys
laws = ["L%d" % i for i in range(1, 9)]
missing = []
for path in ("LAWS.md", "GATES.md"):
    try:
        text = open(path, encoding="utf-8").read()
    except OSError as exc:
        missing.append("%s: %s" % (path, exc))
        continue
    for law in laws:
        pattern = r"(?<![0-9A-Za-z])" + law + r"(?![0-9A-Za-z\u2013\u2014-])"
        if not re.search(pattern, text):
            missing.append("%s never mentions %s" % (path, law))
if missing:
    print("\n".join(missing))
    sys.exit(1)
'

# --- decision receipts -----------------------------------------------------

for n in 0001 0002 0003 0004 0005; do
  receipt=
  for f in decisions/$n-*.md; do
    if [ -f "$f" ]; then
      receipt=$f
      break
    fi
  done
  if [ -z "$receipt" ]; then
    bad "no receipt for decision $n (expected decisions/$n-*.md)"
    continue
  fi
  heading=$(awk 'NF { print; exit }' "$receipt")
  case "$heading" in
    "# "*) ok ;;
    *) bad "decision receipt $receipt does not open with a '# ' heading" ;;
  esac
done

# --- summary ---------------------------------------------------------------

TOTAL=$((PASSED + FAILED + SKIPPED))
if [ "$FAILED" -eq 0 ]; then
  if [ "$SKIPPED" -gt 0 ]; then
    printf 'smart-foundation self-check: PASS (%d checks, %d skipped)\n' "$PASSED" "$SKIPPED"
  else
    printf 'smart-foundation self-check: PASS (%d checks)\n' "$PASSED"
  fi
  exit 0
fi
printf 'smart-foundation self-check: FAIL (%d of %d checks failed)\n' \
  "$FAILED" "$TOTAL" >&2
exit 1
