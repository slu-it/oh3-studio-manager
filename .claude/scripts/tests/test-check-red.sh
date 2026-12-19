#!/usr/bin/env bash
# test-check-red.sh — tests check-red.sh in fixture git repos (only git and files, no cargo).
# shellcheck disable=SC2016,SC2119,SC2317  # attribute text in fixtures
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

TAB=$'\t'
AB="crates/oh3-core/src/a/b.rs"
W="crates/oh3-core/src/w.rs"
BASE_AB='pub fn prod() {}

#[cfg(test)]
mod tests {
    #[test]
    fn old_one() {}

    #[rstest]
    #[case(1)]
    #[case::named(2)]
    fn old_cases(#[case] n: u32) {}
}
'

# new_repo: a fixture repo whose base commit ($base) has $AB; $red is the red file.
new_repo() {
  repo="$(make_fixture_repo)"
  mkdir -p "$repo/$(dirname "$AB")"
  printf '%s' "$BASE_AB" >"$repo/$AB"
  printf '#[cfg(test)]\nmod tests {\n    #[test]\n    fn works() {}\n}\n' >"$repo/$W"
  git -C "$repo" add -A
  git -C "$repo" commit -q -m base
  base="$(git -C "$repo" rev-parse HEAD)"
  red="$WORK/red.txt"
  : >"$red"
}
check() { bash "$repo/.claude/scripts/check-red.sh" "$base" --red "$red"; }
# add_tests <file> <text>: appends text (a test module) to the file
add_tests() { printf '%s\n' "$2" >>"$repo/$1"; }
# red_line <test path>: a line as prove-red writes it, for a test of the fixture crate oh3-core
red_line() { printf '%s\tbefore-code\tassertion failed\toh3-core\n' "$1" >>"$red"; }
red_bin() { printf '%s\tbefore-code\tassertion failed\t%s\n' "$1" "$2" >>"$red"; } # <test path> <binary id>

NEW_ONE='
#[cfg(test)]
mod more {
    #[test]
    fn new_one() {}
}'

# --- plain #[test]
new_repo
expect_exit "no change: exit 0" 0 check
expect_last "no change: last line" "check-red: OK (0 new tests, all red)"

new_repo; add_tests "$AB" "$NEW_ONE"
expect_exit "new #[test] without a red line: exit 1" 1 check
expect_out "new #[test] without a red line: missing line names file, line, fn" "missing: $AB:17 new_one"
expect_last "new #[test] without a red line: last line" "check-red: FAILED (1 missing)"

red_line "a::b::more::new_one"
expect_exit "new #[test] with its red line: exit 0" 0 check
expect_last "new #[test] with its red line: last line" "check-red: OK (1 new tests, all red)"

new_repo; add_tests "$AB" "$NEW_ONE"
printf 'a::b::more::new_one\tbefore-code\tassertion failed\n' >>"$red"
expect_exit "a line without binary id (3 fields) counts for nothing: exit 1" 1 check
expect_out "a line without binary id counts for nothing: the test is missing" "missing: $AB:17 new_one"

# a line counts only for the test of its full path: a same-named test elsewhere (old, also run) does not stand in
new_repo; add_tests "$W" '
mod more {
    #[test]
    fn old_one() {}
}'
red_line "a::b::tests::old_one"
expect_exit "a line of a same-named old test in another module does not count: exit 1" 1 check
expect_out "a line of a same-named old test in another module: the new test is missing" "missing: $W:9 old_one"

new_repo
awk '{ print } /#\[case::named\(2\)\]/ { print "    #[case(3)]" }' "$repo/$AB" >"$WORK/ab.rs" && mv "$WORK/ab.rs" "$repo/$AB"
red_line "w::tests::old_cases::case_3"
expect_exit "a case line of a same-named rstest in another module does not count: exit 1" 1 check
expect_out_has "a case line of a same-named rstest in another module: the new case is missing" "old_cases (0 of 1 cases red): case_3"

new_repo; add_tests "$AB" "$NEW_ONE"; red_line "a::b::more::new_one_but_longer"
expect_exit "a red line of another name does not match" 1 check
new_repo; add_tests "$AB" "$NEW_ONE"; red_line "a::b::more::old_new_one"
expect_exit "a red line whose name only ends alike does not match" 1 check

# --- attribute forms
new_repo; add_tests "$AB" '
#[tokio::test]
async fn async_one() {}

#[test]

// a comment
#[should_panic]
fn attrs_between() {}

fn not_a_test() {}
'
expect_exit "tokio::test and attributes between are found, plain fn is not: exit 1" 1 check
expect_out_has "tokio::test is found" " async_one"
expect_out_has "test with blank line, comment and attribute between is found" " attrs_between"
expect_out_lacks "a plain fn is not a test" "not_a_test"
expect_last "two missing" "check-red: FAILED (2 missing)"

# --- rstest cases
new_repo; add_tests "$AB" '
#[rstest]
#[case(1)]
#[case::big(2)]
fn many(#[case] n: u32) {}
'
expect_exit "new rstest with two cases, none red: exit 1" 1 check
expect_out_has "new rstest: missing case line" "missing case: $AB:"
expect_out_has "new rstest: names the fn and the count" "many (0 of 2 cases red)"
expect_last "new rstest: both cases count" "check-red: FAILED (2 missing)"
printf 'a::b::many::case_1\tbefore-code\tx\na::b::many::case_2_big\tbefore-code\tx\n' >>"$red"
expect_exit "new rstest, case lines without binary id count for nothing: exit 1" 1 check
expect_out_has "new rstest, case lines without binary id: none red" "many (0 of 2 cases red)"
: >"$red"
red_line "a::b::many::case_1"
expect_exit "new rstest with one of two cases red: exit 1" 1 check
expect_out_has "new rstest: one of two" "many (1 of 2 cases red)"
red_line "a::b::many::case_2_big"
expect_exit "new rstest with both cases red: exit 0" 0 check
expect_out_lacks "new rstest with both cases red: no case line is listed as unmatched" "unmatched red:"
expect_last "new rstest: both red, counted as two tests" "check-red: OK (2 new tests, all red)"

new_repo
awk '{ print } /#\[case::named\(2\)\]/ { print "    #[case(3)]" }' "$repo/$AB" >"$WORK/ab.rs" && mv "$WORK/ab.rs" "$repo/$AB"
expect_exit "a case added to an old rstest: exit 1" 1 check
expect_out_has "a case added to an old rstest: one case missing" "old_cases (0 of 1 cases red)"
expect_last "a case added to an old rstest: one missing" "check-red: FAILED (1 missing)"
red_line "a::b::tests::old_cases::case_3"
expect_exit "a case added to an old rstest, red: exit 0" 0 check
expect_last "a case added to an old rstest: counted as one test" "check-red: OK (1 new tests, all red)"

# which cases are new: the #[case…] texts at base and now, compared as a multiset; the new ones need their case_<n>
new_repo
awk '{ print } /#\[case::named\(2\)\]/ { print "    #[case(3)]" }' "$repo/$AB" >"$WORK/ab.rs" && mv "$WORK/ab.rs" "$repo/$AB"
red_line "a::b::tests::old_cases::case_1"
expect_exit "a case added to an old rstest, only an old case red: exit 1" 1 check
expect_out_has "a case added to an old rstest, only an old case red: names the new case" "old_cases (0 of 1 cases red): case_3"

new_repo
sed -i 's/#\[case(1)\]/#[case(0)]\n    #[case(1)]/' "$repo/$AB"
red_line "a::b::tests::old_cases::case_3"
expect_exit "a case inserted in front, a line for the last position: exit 1" 1 check
expect_out_has "a case inserted in front: its position is the new case" "old_cases (0 of 1 cases red): case_1"
red_line "a::b::tests::old_cases::case_1"
expect_exit "a case inserted in front, its line: exit 0" 0 check

new_repo
sed -i 's/#\[case(1)\]/#[case(5)]/' "$repo/$AB"
expect_exit "an edited case counts as new: exit 1" 1 check
expect_out_has "an edited case counts as new: names it" "old_cases (0 of 1 cases red): case_1"

# rstest pads the number once a fn has 10 cases or more (case_01): compared as numbers
new_repo; add_tests "$AB" "
#[rstest]
$(for i in 1 2 3 4 5 6 7 8 9 10; do printf '#[case(%s)]\n' "$i"; done)
fn ten(#[case] n: u32) {}"
for i in 01 02 03 04 05 06 07 08 09 10; do red_line "a::b::ten::case_$i"; done
expect_exit "ten cases, padded case numbers: exit 0" 0 check
expect_last "ten cases, padded case numbers: ten tests" "check-red: OK (10 new tests, all red)"

new_repo
sed -i 's/#\[case(1)\]/#[case(1)]\n    #[case(1)]/' "$repo/$AB"
expect_exit "a second copy of an old case text counts as new: exit 1" 1 check
expect_out_has "a second copy of an old case text: names its position" "old_cases (0 of 1 cases red): case_2"

new_repo
printf '\n#[rstest]\n#[case::long(\n    1,\n    2\n)]\nfn spread(#[case] a: u32) {}\n' >>"$repo/$AB"
git -C "$repo" commit -q -am "multi-line case"
base="$(git -C "$repo" rev-parse HEAD)"
sed -i 's/^    2$/    3/' "$repo/$AB"
expect_exit "an edit inside a multi-line case counts as new: exit 1" 1 check
expect_out_has "an edit inside a multi-line case: names it" "spread (0 of 1 cases red): case_1"

new_repo; add_tests "$AB" '
#[rstest]
#[case(1)]
#[cfg_attr(
    not(target_os = "macos"),
    ignore
)]
fn guarded_case(#[case] n: u32) {}
'
expect_exit "a multi-line attribute after a case, no red line: exit 1" 1 check
expect_out_has "a multi-line attribute after a case is no case" "guarded_case (0 of 1 cases red): case_1"

# --- renamed test
new_repo
sed -i 's/fn old_one/fn renamed_one/' "$repo/$AB"
expect_exit "renamed test counts as new: exit 1" 1 check
expect_out_has "renamed test: named" " renamed_one"

# --- committed, staged, untracked
new_repo; add_tests "$AB" "$NEW_ONE"
git -C "$repo" commit -q -am committed
expect_exit "committed test: exit 1" 1 check
expect_out_has "committed test: found" " new_one"

new_repo; add_tests "$AB" "$NEW_ONE"
git -C "$repo" add -A
expect_exit "staged test: exit 1" 1 check
expect_out_has "staged test: found" " new_one"

new_repo
printf '#[test]\nfn fresh_one() {}\n' >"$repo/crates/oh3-core/src/fresh.rs"
expect_exit "untracked file: exit 1" 1 check
expect_out_has "untracked file: found" "crates/oh3-core/src/fresh.rs:2 fresh_one"
red_line "fresh::fresh_one"
expect_exit "untracked file with red line: exit 0" 0 check

new_repo
printf 'fn x() {}\n#[test]\nfn in_txt() {}\n' >"$repo/notes.txt"
expect_exit "only *.rs files count: exit 0" 0 check

# --- moved file: compare by name within the crate
new_repo
git -C "$repo" mv "$AB" crates/oh3-core/src/moved.rs
expect_exit "moved file with old tests: exit 0" 0 check
expect_last "moved file: nothing new" "check-red: OK (0 new tests, all red)"

# --- same name in two modules
new_repo
printf '#[test]\nfn same() {}\n' >"$repo/crates/oh3-core/src/c.rs"
printf '#[cfg(test)]\nmod tests {\n    #[test]\n    fn same() {}\n}\n' >"$repo/crates/oh3-core/src/d.rs"
red_line "c::same"
expect_exit "same name twice, one red line: exit 1" 1 check
expect_out "same name twice: the module-less one is the missing one" "missing: crates/oh3-core/src/d.rs:4 same"
red_line "other::same"
expect_exit "same name twice, a line of a third module does not count: exit 1" 1 check
red_line "d::tests::same"
expect_exit "same name twice, both red by module path: exit 0" 0 check
expect_last "same name twice: two tests" "check-red: OK (2 new tests, all red)"

# same full key in two crates or two test binaries: the binary id (4th field, as prove-red writes it) decides
new_repo
mkdir -p "$repo/crates/a/src" "$repo/crates/b/src"
printf '[lib]\nname = "a_lib"\n\n[package]\nname = "pkg-a"\nversion = "0.1.0"\n' >"$repo/crates/a/Cargo.toml"
for c in a b; do printf '#[cfg(test)]\nmod tests {\n    #[test]\n    fn x() {}\n}\n' >"$repo/crates/$c/src/settings.rs"; done
printf 'settings::tests::x\tbefore-code\tassertion failed\n' >>"$red" # a red line of the 3-field form
expect_exit "same key in two crates, a line without binary id: exit 1" 1 check
expect_last "same key in two crates, a line without binary id counts for neither" "check-red: FAILED (2 missing)"
red_bin "settings::tests::x" "a"
red_bin "settings::tests::x" "oh3-core"
expect_exit "same key in two crates, the dir name or another crate as binary id: exit 1" 1 check
expect_last "same key in two crates, the dir name or another crate as binary id counts for neither" "check-red: FAILED (2 missing)"
red_bin "settings::tests::x" "pkg-a"
expect_exit "same key in two crates, one crate's line: exit 1" 1 check
expect_out "same key in two crates, the other crate's test is missing" "missing: crates/b/src/settings.rs:4 x"
: >"$red"; red_bin "settings::tests::x" "pkg-a"; red_bin "settings::tests::x" "b"
expect_exit "same key in two crates, both crates' lines (package from Cargo.toml, else the dir name): exit 0" 0 check

new_repo
mkdir -p "$repo/crates/oh3-core/tests"
for t in one two; do printf '#[test]\nfn same() {}\n' >"$repo/crates/oh3-core/tests/$t.rs"; done
printf '#[test]\nfn same() {}\n' >"$repo/crates/oh3-core/src/lib.rs"
red_bin "same" "oh3-core::one"
expect_exit "same name in two test binaries and the lib, one binary's line: exit 1" 1 check
expect_out "same name in two test binaries: the other binary's test is missing" "missing: crates/oh3-core/tests/two.rs:2 same"
expect_out "same name in a test binary and the lib: the lib's test is missing" "missing: crates/oh3-core/src/lib.rs:2 same"
red_bin "same" "oh3-core::two"; red_bin "same" "oh3-core::bin/tool"
expect_exit "same name in two test binaries and the lib, all three lines (a bin target's id for the src test): exit 0" 0 check

# files under src/**/tests/ are modules (x/tests/a.rs -> x::tests::a); only crates/<c>/tests/ holds integration tests
new_repo
mkdir -p "$repo/crates/oh3-core/src/x/tests" "$repo/crates/oh3-core/src/y/tests"
printf '#[test]\nfn same() {}\n' >"$repo/crates/oh3-core/src/x/tests/a.rs"
printf '#[test]\nfn same() {}\n' >"$repo/crates/oh3-core/src/y/tests/b.rs"
red_line "x::tests::a::same"
expect_exit "same name in two src/**/tests/ files, one red line: exit 1" 1 check
expect_out "same name in two src/**/tests/ files: the other one is missing" "missing: crates/oh3-core/src/y/tests/b.rs:2 same"
red_line "y::tests::b::same"
expect_exit "same name in two src/**/tests/ files, both red by module path: exit 0" 0 check

new_repo
mkdir -p "$repo/crates/oh3-core/tests"
printf '#[test]\nfn same() {}\n' >"$repo/crates/oh3-core/tests/it.rs"
printf '#[test]\nfn same() {}\n' >"$repo/crates/oh3-core/src/c.rs"
red_bin "same" "oh3-core::it"; red_line "c::same"
expect_exit "an integration test under crates/<c>/tests/ has no module path: exit 0" 0 check

# --- lines not written by prove-red
new_repo; add_tests "$AB" "$NEW_ONE"
printf 'a::b::more::new_one\tmanual\tI saw it fail\toh3-core\n' >>"$red"
expect_exit "foreign line: exit 1" 1 check
expect_out "foreign line: reported" "not written by prove-red: a::b::more::new_one${TAB}manual${TAB}I saw it fail${TAB}oh3-core"
expect_out_has "foreign line: does not count as red" "missing: $AB:"

printf 'unchanged, green at once\nall 1 red\n' >"$red"
red_line "a::b::more::new_one"
expect_exit "heading and summary lines are foreign: exit 1" 1 check
expect_out "heading is reported" "not written by prove-red: unchanged, green at once"
expect_last "foreign lines alone fail, no test is missing" "check-red: FAILED (0 missing, 2 not written by prove-red)"

new_repo; add_tests "$AB" "$NEW_ONE"
printf 'a::b::more::new_one\tbroken %s:3\tassertion failed\toh3-core\n' "$AB" >"$red"
expect_exit "broken <path>:<line> form is accepted: exit 0" 0 check

new_repo
printf '\n' >"$red"
expect_exit "blank lines are ignored: exit 0" 0 check

new_repo; add_tests "$AB" '
#[rstest]
#[case(1)]
#[case(2)]
fn twice(#[case] n: u32) {}
'
red_line "a::b::twice::case_1"; red_line "a::b::twice::case_1"
expect_exit "a repeated line does not stand in for the second case: exit 1" 1 check

# #[case] x #[values]: nextest runs <fn>::case_<n>_<label>::<param>_<k>_<value>; a case counts once, whatever its runs
new_repo; add_tests "$AB" '
#[rstest]
#[case::one(1)]
#[case::two(2)]
fn combo(#[case] n: u32, #[values(false, true)] paid: bool) {}
'
red_line "a::b::combo::case_1_one::paid_1_false"; red_line "a::b::combo::case_1_one::paid_2_true"
expect_exit "cases x values: two runs of case 1 do not stand in for case 2: exit 1" 1 check
expect_out_has "cases x values: one of two cases red" "combo (1 of 2 cases red)"
red_line "a::b::combo::case_2_two::paid_1_false"
expect_exit "cases x values: one run per case is enough: exit 0" 0 check
expect_last "cases x values: two tests" "check-red: OK (2 new tests, all red)"

new_repo
expect_exit "red file absent: no new tests, exit 0" 0 bash "$repo/.claude/scripts/check-red.sh" "$base" --red "$WORK/none.txt"
add_tests "$AB" "$NEW_ONE"
expect_exit "red file absent: new test, exit 1" 1 bash "$repo/.claude/scripts/check-red.sh" "$base" --red "$WORK/none.txt"
expect_exit "usage: no --red exits 3" 3 bash "$repo/.claude/scripts/check-red.sh" "$base"
# --- multi-line attributes (rustfmt's form) and trailing comments
new_repo; add_tests "$AB" '
#[rstest]
#[case::planning_from_studios(
    1,
    2
)]
#[case(3)]
fn multi(#[case] a: u32) {}
'
expect_exit "multi-line #[case(…)]: exit 1" 1 check
expect_out_has "multi-line #[case(…)]: both cases are counted" "multi (0 of 2 cases red)"
red_line "a::b::multi::case_1_planning_from_studios"; red_line "a::b::multi::case_2"
expect_exit "multi-line #[case(…)] with both red lines: exit 0" 0 check
expect_last "multi-line #[case(…)]: two tests" "check-red: OK (2 new tests, all red)"

new_repo; add_tests "$AB" '
#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore
)]
fn guarded() {}
'
expect_exit "multi-line #[cfg_attr(…)] between attribute and fn: exit 1" 1 check
expect_out_has "multi-line #[cfg_attr(…)]: the test is found" " guarded"

new_repo; add_tests "$AB" '
#[test] // explained
pub(in crate::a) fn commented() {}
'
expect_exit "#[test] with a trailing comment and pub(in path) fn: exit 1" 1 check
expect_out_has "#[test] with a trailing comment and pub(in path) fn: found" " commented"

# --- #[values]-only rstest: nextest names them <fn>::<param>_1_…
new_repo; add_tests "$AB" '
#[rstest]
fn vals(#[values(1, 2)] n: u32) {}
'
expect_exit "values-only rstest, no red line: exit 1" 1 check
red_line "a::b::vals_more::n_1_1"
expect_exit "values-only rstest, a line of another fn with the same start: exit 1" 1 check
red_line "a::b::vals::n_1_1"
expect_exit "values-only rstest with a line for one combination: exit 0" 0 check
expect_last "values-only rstest: one test" "check-red: OK (1 new tests, all red)"

# fn and mod live in different namespaces: a test of a module `f` beside a #[values] rstest `f` is no run of it
new_repo; add_tests "$AB" '
#[rstest]
fn f(#[values(1, 2)] n: u32) {}

mod f {
    #[test]
    fn works() {}
}
'
red_line "a::b::f::works"
expect_exit "values-only rstest beside a module of its name, only the module test's line: exit 1" 1 check
expect_out "values-only rstest beside a module of its name: the rstest is missing" "missing: $AB:15 f"
red_line "a::b::f::n_2_2"
expect_exit "values-only rstest beside a module of its name, a values run's line: exit 0" 0 check

new_repo; add_tests "$AB" '
#[rstest]
fn fixtured(value: u32) {}
'
red_line "a::b::fixtured"
expect_exit "rstest with fixtures only, a line of exactly its key: exit 0" 0 check

new_repo; add_tests "$AB" '
#[test]
fn g() {}

mod g {
    #[test]
    fn works() {}
}
'
red_line "a::b::g::works"
expect_exit "a plain test beside a module of its name, only the module test's line: exit 1" 1 check
expect_out "a plain test beside a module of its name: the plain test is missing" "missing: $AB:15 g"

# --- a test for another OS cannot be shown red here: listed, neither missing nor counted
fake_bin uname <<'F'
#!/usr/bin/env bash
echo "${FAKE_UNAME:-Linux}"
F
check_on() { FAKE_UNAME="$1" bash "$repo/.claude/scripts/check-red.sh" "$base" --red "$red"; }
MAC_TESTS='
#[cfg(target_os = "macos")]
#[test]
fn on_macos() {}

#[cfg(not(target_os = "macos"))]
#[test]
fn not_on_macos() {}
'
new_repo; add_tests "$AB" "$MAC_TESTS"
red_line "a::b::not_on_macos"
expect_exit "a macOS test on Linux: not missing, exit 0" 0 check_on Linux
expect_out "a macOS test on Linux: listed as not runnable here" "not runnable here: $AB:16 on_macos (cfg target_os)"
expect_last "a macOS test on Linux: not counted" "check-red: OK (1 new tests, all red)"
expect_exit "a macOS test on macOS: missing without its red line, exit 1" 1 check_on Darwin
expect_out "a macOS test on macOS: reported missing" "missing: $AB:16 on_macos"
expect_out_lacks "a macOS test on macOS: not listed as not runnable" "not runnable here"

new_repo; add_tests "$AB" '
#[cfg(target_os = "macos")]
mod mac {
    mod inner {
        #[test]
        fn in_mac_module() {}
    }
}

#[test]
fn after_mac_module() {}
'
red_line "a::b::after_mac_module"
expect_exit "a test in a module of a macOS module on Linux: not missing, exit 0" 0 check_on Linux
expect_out "a test in a module of a macOS module on Linux: listed as not runnable here" "not runnable here: $AB:18 in_mac_module (cfg target_os)"
expect_last "a test in a module of a macOS module on Linux: the test after the module counts" "check-red: OK (1 new tests, all red)"

# --- a module file named by #[path = "…"] has the declaring module's path (layout.rs: tests -> layout_tests.rs)
new_repo
mkdir -p "$repo/crates/oh3-core/src/t"
printf 'pub fn size() {}\n\n#[path = "layout_tests.rs"]\n#[cfg(test)]\nmod tests;\n' >"$repo/crates/oh3-core/src/t/layout.rs"
printf '#[test]\nfn sizes() {}\n' >"$repo/crates/oh3-core/src/t/layout_tests.rs"
red_line "t::layout_tests::sizes"
expect_exit "a #[path] module, a line with the path of its file name: exit 1" 1 check
expect_out "a #[path] module, a line with the path of its file name: missing" "missing: crates/oh3-core/src/t/layout_tests.rs:2 sizes"
: >"$red"; red_line "t::layout::tests::sizes"
expect_exit "a #[path] module, a line with the declaring module's path: exit 0" 0 check

# --- module nesting by brace depth: a module ends with its block; braces in strings, chars and comments do not count
M="crates/oh3-core/src/m.rs"
new_repo
printf 'mod inner {\n    #[test]\n    fn same() {}\n}\n\n#[test]\nfn same() {}\n' >"$repo/$M"
red_line "m::inner::same"
expect_exit "a test after a closed module, only the module's one red: exit 1" 1 check
expect_out "a test after a closed module has the file's module path" "missing: $M:7 same"
red_line "m::same"
expect_exit "a test after a closed module, both red: exit 0" 0 check

# brace_case <name> <line holding a "}" that is no code>: inner::same is missing, m::same is red
brace_case() {
  new_repo
  printf 'mod inner {\n    %s\n    #[test]\n    fn same() {}\n}\n\n#[test]\nfn same() {}\n' "$2" >"$repo/$M"
  red_line "m::same"
  expect_exit "a } in $1 does not close the module: exit 1" 1 check
  expect_out "a } in $1 does not close the module: the inner test keeps its path" "missing: $M:4 same"
}
brace_case "a string" 'const S: &str = "}";'
brace_case "a char" "const C: char = '}';"
brace_case "a comment" 'const N: u8 = 1; // }'

# --- name collisions do not hide new tests
new_repo
printf '#[cfg(test)]\nmod tests {\n    #[test]\n    fn old_one() {}\n}\n' >"$repo/crates/oh3-core/src/other.rs"
expect_exit "a new file whose test has the name of a test elsewhere in the crate: exit 1" 1 check
expect_out_has "new file collision: reported" "crates/oh3-core/src/other.rs:4 old_one"
red_line "other::tests::old_one"
expect_exit "new file collision, red: exit 0" 0 check

new_repo; add_tests "$W" '
mod third {
    #[test]
    fn works() {}
}'
expect_exit "a new module whose test has the name of another module's test in the same file: exit 1" 1 check
expect_out_has "new module collision: reported" "$W:9 works"
red_line "w::third::works"
expect_exit "new module collision, red: exit 0" 0 check

new_repo
git -C "$repo" mv "$AB" crates/oh3-core/src/moved.rs
printf '\n#[test]\nfn fresh() {}\n' >>"$repo/crates/oh3-core/src/moved.rs"
expect_exit "a renamed file with an edit: only the new test counts, exit 1" 1 check
expect_out_has "renamed file: the new test is found" "moved.rs:15 fresh"
expect_out_lacks "renamed file: old tests are not new" "old_one"
expect_last "renamed file: one missing" "check-red: FAILED (1 missing)"

new_repo
awk '/#\[test\]/ && !done { getline; done = 1; next } { print }' "$repo/$AB" >"$WORK/ab.rs" && mv "$WORK/ab.rs" "$repo/$AB"
printf '\n#[test]\nfn old_one() {}\n' >>"$repo/$W"
expect_exit "a test moved between two existing files counts as new: exit 1" 1 check
expect_out_has "moved between existing files: new at its destination" "$W:"

# --- examples: crates/<c>/examples/<name>.rs or <name>/…; the root (<name>.rs, <name>/main.rs) has no module path
new_repo
mkdir -p "$repo/crates/oh3-core/examples/dx"
printf '#[cfg(test)]\nmod tests {\n    #[test]\n    fn single() {}\n}\n' >"$repo/crates/oh3-core/examples/ex.rs"
printf '#[test]\nfn rooted() {}\n' >"$repo/crates/oh3-core/examples/dx/main.rs"
printf '#[test]\nfn sub_test() {}\n' >"$repo/crates/oh3-core/examples/dx/sub.rs"
red_bin "tests::single" "oh3-core::example/ex"; red_bin "rooted" "oh3-core::example/dx"; red_bin "sub::sub_test" "oh3-core::example/dx"
expect_exit "examples with lines by module path and example id: exit 0" 0 check
expect_last "examples with lines: all red" "check-red: OK (3 new tests, all red)"
: >"$red"; red_bin "tests::single" "oh3-core::example/other"; red_bin "rooted" "oh3-core::example/dx"; red_bin "sub::sub_test" "oh3-core::example/dx"
expect_exit "an example's line with another example's id does not count: exit 1" 1 check
expect_out "an example's line with another example's id: the test is missing" "missing: crates/oh3-core/examples/ex.rs:4 single"
: >"$red"; red_bin "tests::single" "oh3-core"; red_bin "rooted" "oh3-core::example/dx"; red_bin "sub::sub_test" "oh3-core::example/dx"
expect_exit "an example's line with the bare package id does not count: exit 1" 1 check
: >"$red"; red_bin "tests::single" "oh3-core::example/ex"; red_bin "rooted" "oh3-core::example/dx"; red_bin "sub::sub_test" "oh3-core::example/ex"
expect_exit "a directory example's line with a single-file example's id does not count: exit 1" 1 check
expect_out "a directory example's line with another id: the test is missing" "missing: crates/oh3-core/examples/dx/sub.rs:2 sub_test"
: >"$red"; red_bin "tests::single" "oh3-core::example/ex"; red_bin "rooted" "oh3-core::bin/dx"; red_bin "sub::sub_test" "oh3-core::example/dx"
expect_exit "a bin id for an example's test does not count: exit 1" 1 check

# --- the checked checkout is named, and a red log is not checked against a checkout without its tests
new_repo; add_tests "$AB" "$NEW_ONE"; red_line "a::b::more::new_one"
check >"$WORK/o1" 2>&1
if [ "$(head -n 1 "$WORK/o1")" = "checkout=$(cd "$repo" && pwd)" ]; then pass "the first output line names the checkout"; else fail "the first output line names the checkout" "first line: $(head -n 1 "$WORK/o1")"; fi

new_repo; add_tests "$AB" "$NEW_ONE"; red_line "a::b::more::new_one"; red_line "a::b::more::renamed_since"
expect_exit "a red line matching no new test: exit 0" 0 check
expect_out "a red line matching no new test is listed" "unmatched red: a::b::more::renamed_since"
expect_out_lacks "a red line matching a new test is not listed" "unmatched red: a::b::more::new_one"
expect_last "a red line matching no new test: last line" "check-red: OK (1 new tests, all red)"

# a worktree holds the new test and its red log; the check run from the main checkout sees no new test
new_repo
git -C "$repo" worktree add -q -b feat "$WORK/wt" "$base"
printf '%s\n' "$NEW_ONE" >>"$WORK/wt/$AB"
git -C "$WORK/wt" add -A; git -C "$WORK/wt" commit -q -m "add a test"
red_line "a::b::more::new_one"; red_line "a::b::more::second"
expect_exit "red lines but no new test in the checkout (the main one): exit 1" 1 check
expect_out_has "wrong checkout: the message names the red line count, the checkout, the base" "the red log has 2 lines but $(cd "$repo" && pwd) has no new tests against $base"
expect_out_has "wrong checkout: the message points at the worktree's copy" "run the copy in the worktree that holds the tests"
expect_last "wrong checkout: last line" "check-red: FAILED (0 new tests, 2 red lines)"
expect_out_has "wrong checkout without any .rs change: the message names the bash-only case" "no .rs change here: a bash-only package skips check-red; else run the copy in the worktree that holds the tests"
expect_exit "the same red log checked by the worktree's copy: exit 0" 0 bash "$WORK/wt/.claude/scripts/check-red.sh" "$base" --red "$red"
# the main checkout has an unrelated uncommitted .rs change: still no fn of the red lines there
sed -i 's|^pub fn prod() {}|pub fn prod() { let _y = 2; }|' "$repo/$AB"
expect_exit "red lines but no new test, an unrelated uncommitted .rs change in the main checkout: exit 1" 1 check
expect_out_has "unrelated .rs change: the message names the lines whose fn no changed .rs file has" "has no new tests against $base, and no changed .rs file there has the fn of 2 of them (new_one, second)"
expect_last "unrelated .rs change: last line" "check-red: FAILED (0 new tests, 2 red lines)"
expect_out_lacks "unrelated .rs change: no bash-only advice (the checkout has a .rs change)" "no .rs change here"

# a fix extends an existing test: no new test fn, one red line for the old one; the checkout has the .rs change
new_repo
printf '%s\n' '    // extended' >>"$repo/$W"
sed -i 's|^    fn works() {}|    fn works() { let _x = 1; }|' "$repo/$W"
red_line "w::tests::works"
expect_exit "an existing test extended, its red line, no new test: OK, listed as unmatched: exit 0" 0 check
expect_out "an existing test extended: its line is listed as unmatched" "unmatched red: w::tests::works"
expect_last "an existing test extended: last line" "check-red: OK (0 new tests, all red)"
# the same, plus a line of another checkout's test: each line needs its fn in a changed .rs file
red_line "a::b::more::elsewhere"
expect_exit "an existing test extended plus a line whose fn no changed .rs file has: exit 1" 1 check
expect_out_has "extended plus a foreign line: the message names only the foreign line" "no changed .rs file there has the fn of 1 of them (elsewhere)"
# a red line whose test path has no name in it ("::"; a leading tab is dropped by read, so the path is never empty), no
# new test: another checkout's line, named "(empty)"
new_repo
printf '%s\n' '    // extended' >>"$repo/$W"
printf '::\tbefore-code\tx\toh3-core\n' >"$red"
expect_exit "a red line with an empty fn name, no new test: exit 1" 1 check
expect_out_has "a red line with an empty fn name: named (empty)" "no changed .rs file there has the fn of 1 of them ((empty))"
expect_out_lacks "a red line with an empty fn name: no shell error" "bad array subscript"
# a "::" red line beside a new test and its line: listed as unmatched, no shell error
new_repo; add_tests "$AB" "$NEW_ONE"; red_line "a::b::more::new_one"; printf '::\tbefore-code\tx\toh3-core\n' >>"$red"
check >"$WORK/out" 2>&1
expect_out_lacks "a red line with an empty fn name beside a new test: no shell error" "bad array subscript"
# an existing rstest extended (no new case): its case lines name the fn before case_<n>, a run under #[values] too
new_repo
sed -i 's|^    fn old_cases(#\[case\] n: u32) {}|    fn old_cases(#[case] n: u32) { let _z = n; }|' "$repo/$AB"
red_line "a::b::tests::old_cases::case_2"; red_line "a::b::tests::old_cases::case_1_named::v_1_1"
expect_exit "an existing rstest extended, case lines, no new test: exit 0" 0 check
# an existing #[values] rstest extended: its run line names the fn before the run
new_repo
printf '\n#[rstest]\nfn vals(#[values(1, 2)] v: u32) {}\n' >>"$repo/$W"
git -C "$repo" commit -q -am "values rstest"; base="$(git -C "$repo" rev-parse HEAD)"
sed -i 's|^fn vals(#\[values(1, 2)\] v: u32) {}|fn vals(#[values(1, 2)] v: u32) { let _z = v; }|' "$repo/$W"
red_line "w::vals::v_1_1"
expect_exit "an existing values rstest extended, a run line, no new test: exit 0" 0 check

new_repo; printf '\n\n   \n' >"$red"
expect_exit "a red log of blank lines only counts as empty: exit 0" 0 check
expect_last "a red log of blank lines only: last line" "check-red: OK (0 new tests, all red)"

# --- paths and options
new_repo
printf '#[test]\nfn umlaut() {}\n' >"$repo/crates/oh3-core/src/über.rs"
expect_exit "a non-ASCII file name: exit 1" 1 check
expect_out_has "a non-ASCII file name: the test is found" " umlaut"

new_repo; add_tests "$AB" "$NEW_ONE"
printf 'a::b::more::new_one\tbefore-code\tx\toh3-core\n' >"$WORK/rel.txt"
expect_exit "a relative --red path is relative to the caller's directory: exit 0" 0 bash -c "cd '$WORK' && bash '$repo/.claude/scripts/check-red.sh' '$base' --red rel.txt"
finish
