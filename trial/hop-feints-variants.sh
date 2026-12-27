v() { name=$1; shift; echo "######## $name: $*"; ( export "$@"; echo "[lib]"; cargo test --locked --release -p sb_sim --lib hop -- --nocapture > lib.out 2>&1; grep -E "^test .*FAILED|^error|test result|panicked" -A3 lib.out | cut -c1-260; cp lib.out "$T/lib-$name.txt"; rm lib.out; cargo test --locked --release -p sb_sim --no-fail-fast --test hop -- --nocapture > hop.out 2>&1;  cp hop.out "$T/hop-$name.txt"; rm hop.out; grep -E "^PACE|^== t|^  (avant|mort)|^     graine|FAILED|panicked|rounds failed|tricked passes" "$T/hop-$name.txt" | cut -c1-430 ); }
v BASE HOP_X=0
v E HOP_FAST=70 HOP_ONE=1 HOP_MIRROR=16 HOP_MIRROR_FEINTS=1
v A HOP_MIRROR=34
v B HOP_NOTICE=36 HOP_MIRROR=22
v C HOP_FAST=70
v D HOP_ONE=1
