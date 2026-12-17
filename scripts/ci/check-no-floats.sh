#!/usr/bin/env bash
# Cherche les flottants que clippy laisse passer dans sb_sim (ADR 0002) :
# littéral au type déduit (`let x = 1.5;`), suffixe (`1_f32`), constantes (`core::f64::consts`).
# Les commentaires `//` sont ignorés ; une chaîne contenant « 1.5 » est signalée aussi.
cd "$(dirname "$0")/../.." || exit 1

type_name='(^|[^a-zA-Z])f(16|32|64|128)([^a-zA-Z0-9_]|$)'
decimal='(^|[^.a-zA-Z0-9_])[0-9][0-9_]*\.([^.a-zA-Z_]|$)'
exponent='(^|[^.a-zA-Z0-9_])[0-9][0-9_]*[eE][+-]?[0-9]'

found=$(find crates/sb_sim -name '*.rs' -print0 |
  while IFS= read -r -d '' file; do
    sed 's|//.*||' "$file" | grep -nE "$type_name|$decimal|$exponent" | sed "s|^|$file:|"
  done)

if [ -n "$found" ]; then
  printf 'Floats are forbidden in sb_sim (ADR 0002):\n%s\n' "$found" >&2
  exit 1
fi
