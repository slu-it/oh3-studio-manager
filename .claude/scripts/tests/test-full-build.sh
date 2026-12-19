#!/usr/bin/env bash
# test-full-build.sh — tests full-build.sh's release check (no `test-support` in oh3-app's normal feature graph,
# ADR 0022): the check function of lib/common.sh with a fake `cargo tree`, and that full-build.sh runs it as a step.
# shellcheck disable=SC2016,SC2317  # canned cargo tree text; check() is called through expect_exit
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

FAKE="$WORK/fake"
export FAKE
mkdir -p "$FAKE"
fake_bin cargo <<'F'
#!/usr/bin/env bash
echo "$*" >>"$FAKE/args.log"
[ "$1" = tree ] && cat "$FAKE/tree.out"
[ -f "$FAKE/tree.status" ] && exit "$(cat "$FAKE/tree.status")"
exit 0
F

check() { bash -c 'source "$1/lib/common.sh"; check_release_features' _ "$SCRIPTS_SRC"; }

CLEAN='oh3-app v1.0.0 (/x/crates/oh3-app)
├── eframe feature "default"
├── oh3-core v1.0.0 (/x/crates/oh3-core)
└── oh3-ui v1.0.0 (/x/crates/oh3-ui)'
printf '%s\n' "$CLEAN" >"$FAKE/tree.out"
expect_exit "release check: a clean graph exits 0" 0 check
expect_out "release check: a clean graph says OK" "release features: OK (no test-support in oh3-app's normal graph)"
want_call="tree -p oh3-app -e features,normal --manifest-path $(cd "$SCRIPTS_SRC/../.." && pwd)/Cargo.toml --locked"
if grep -qxF "$want_call" "$FAKE/args.log"; then pass "release check: asks cargo tree for oh3-app's normal features, locked, of this repo"; else fail "release check: asks cargo tree for oh3-app's normal features, locked, of this repo" "calls: $(tr '\n' ';' <"$FAKE/args.log")"; fi

printf '%s\n' "$CLEAN" '├── oh3-ui feature "test-support"' >"$FAKE/tree.out"
expect_exit "release check: a leaking graph exits 1" 1 check
expect_out_has "release check: a leaking graph names the line" 'oh3-ui feature "test-support"'
expect_out_has "release check: a leaking graph says why" "release features: FAILED"

# A failing cargo tree is incomplete, never a clean graph.
echo 'error: package ID specification `oh3-app` did not match any packages' >"$FAKE/tree.out"
echo 101 >"$FAKE/tree.status"
expect_exit "release check: a failing cargo tree exits 2" 2 check
expect_out_has "release check: a failing cargo tree says INCOMPLETE" "release features: INCOMPLETE"
rm "$FAKE/tree.status"

# full-build.sh runs the check as a step of its own.
if grep -qE '^step "release features" ' "$SCRIPTS_SRC/full-build.sh"; then pass "full-build: has the release features step"; else fail "full-build: has the release features step" "no step line"; fi

finish
