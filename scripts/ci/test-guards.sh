#!/usr/bin/env bash
# Vérifie que les garde-fous de sb_sim mordent : chaque sonde ci-dessous doit être refusée.
cd "$(dirname "$0")/../.." || exit 1

probe=crates/sb_sim/tests/guard_probe.rs
[ -e "$probe" ] && { echo "$probe already exists" >&2; exit 1; }
mkdir -p "$(dirname "$probe")"
trap 'rm -f "$probe"; rmdir "$(dirname "$probe")" 2>/dev/null' EXIT
failed=0

# expect_rejected <message attendu> <code> <commande...>
expect_rejected() {
  local message=$1 code=$2 out
  shift 2
  printf '%s\n' "$code" > "$probe"
  if out=$("$@" 2>&1); then
    echo "NOT REJECTED: $code" >&2
    failed=1
  elif ! grep -qF "$message" <<< "$out"; then
    printf 'REJECTED FOR ANOTHER REASON: %s\n%s\n' "$code" "$out" >&2
    failed=1
  else
    echo "rejected: $code"
  fi
}

clippy=(cargo clippy -p sb_sim --all-targets -- -D warnings)
expect_rejected 'disallowed type `f32`' 'pub fn p(x: f32) -> f32 { x }' "${clippy[@]}"
expect_rejected 'disallowed type `f64`' 'pub fn p(x: f64) -> f64 { x }' "${clippy[@]}"
expect_rejected 'floating-point arithmetic' 'pub fn p() -> i32 { (1.5 + 2.0) as i32 }' "${clippy[@]}"
expect_rejected 'disallowed type `std::collections::HashMap`' \
  'pub fn p() -> usize { std::collections::HashMap::<u8, u8>::new().len() }' "${clippy[@]}"
expect_rejected 'disallowed type `std::collections::HashSet`' \
  'pub fn p() -> usize { std::collections::HashSet::<u8>::new().len() }' "${clippy[@]}"
expect_rejected 'disallowed type `std::hash::RandomState`' \
  'pub fn p() { let _ = std::collections::hash_map::RandomState::new(); }' "${clippy[@]}"
expect_rejected 'incompatible with previous forbid' \
  '#[allow(clippy::disallowed_types)] pub fn p(x: f32) -> f32 { x }' "${clippy[@]}"

floats=(bash scripts/ci/check-no-floats.sh)
for code in 'let x = 1.5;' 'let x = 1.;' 'let x = 1_f32;' 'let x = 1e3;' 'core::f64::consts::PI'; do
  expect_rejected "$probe:1:" "$code" "${floats[@]}"
done

# Ce qui ressemble à un flottant sans en être un doit passer.
printf '%s\n' 'let y = t.0.1; // 0.5 px' 'for i in 0..5 {}' 'let z = 0x1e3 + 1_000;' 'let w = 1.max(2);' > "$probe"
"${floats[@]}" || failed=1

exit "$failed"
