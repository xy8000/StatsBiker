#!/usr/bin/env bash
# Architecture gate (PLT-18, NFR-56; ADR-0002).
#
# Fails CI, not review, when:
#   * an inner crate depends on an outer one (R1/R2),
#   * sb-domain's (or any crate's) dependency set grows past its allowlist (R3),
#   * a dev-dependency reaches past sb-testkit or the crate's dev_external
#     allowlist in the rules table (R4 — a test-only dependency is a table
#     change, never a drive-by; the domain's allowlist is not widened by a test),
#   * serde/async/fs/a clock appears where it is forbidden (R5),
#   * a radio stack is named outside sb-adapter-* (R6),
#   * a workspace member is missing from the table (R7).
#
# Usage:
#   scripts/check-architecture.sh              # check this tree
#   scripts/check-architecture.sh --self-test  # prove the check still bites
#
# Needs: cargo (for `cargo metadata`) and python3. No network, no build.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

self_test=0
for arg in "$@"; do
  case "$arg" in
    --self-test) self_test=1 ;;
    -h|--help)
      sed -n '2,20p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done

command -v python3 >/dev/null 2>&1 || { echo "python3 is required" >&2; exit 2; }

if [ "$self_test" -eq 1 ]; then
  rm -rf /tmp/arch-selftest
  python3 scripts/arch-rules.py --self-test
  rm -rf /tmp/arch-selftest
  exit $?
fi

command -v cargo >/dev/null 2>&1 || { echo "cargo is required" >&2; exit 2; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# --no-deps is deliberate: the check reads the manifests, so it runs before and
# without a build, and a poisoned Cargo.lock cannot change the verdict.
cargo metadata --format-version 1 --no-deps > "$work/metadata.json"

python3 scripts/arch-rules.py "$work/metadata.json"
