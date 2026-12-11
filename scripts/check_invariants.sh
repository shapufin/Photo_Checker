
#!/usr/bin/env bash
# Enforces the architecture invariants from Build Spec §9 mechanically.
# Run in CI and as a pre-commit hook. Non-zero exit = build must fail.
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0

check() {  # name, pattern, allowed-path-substring
  local name="$1" pat="$2" allow="${3:-}"
  local hits
  hits=$(grep -rn --include='*.rs' -E "$pat" crates/ || true)
  if [[ -n "$allow" ]]; then
    hits=$(echo "$hits" | grep -Ev "$allow" || true)
  fi
  if [[ -n "$hits" ]]; then
    echo "FAIL [$name]"
    echo "$hits"
    fail=1
  else
    echo "ok   [$name]"
  fi
}

check "no-delete-outside-undo"  'remove_file|remove_dir_all|fs::rename' 'pd-apply/src/undo.rs'
check "no-truncate-open"        'truncate\(true\)'                     ''
core_hits=$(grep -rn --include='*.rs' -E 'std::fs' crates/pd-core/src/ | grep -Ev ':[0-9]+:[[:space:]]*//' || true)
if [[ -n "$core_hits" ]]; then
  echo "FAIL [no-io-in-core]"
  echo "$core_hits"
  fail=1
else
  echo "ok   [no-io-in-core]"
fi
check "no-decode-outside-crate" 'image::open|zune_jpeg::|Decoder'     'pd-decode/src/|pd-integrity/src/'
check "no-magic-thresholds"     'ssim.*0\.99|hamming.*== *[0-9]'      'pd-core/src/config.rs'
check "no-unwrap-in-pipeline"   '\.unwrap\(\)'                        'src/bin/|tests/|//! |#\[cfg\(test\)\]'

if [[ $fail -ne 0 ]]; then
  echo; echo "Invariant check failed. Fix the above before committing."
  exit 1
fi
echo; echo "All invariants hold."
