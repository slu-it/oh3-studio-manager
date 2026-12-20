//! Each case pins one answer of OpenSSH 10's `internal-sftp` as the spike measured it (spike-sftp/out/sftp-ops.txt).

use rstest::rstest;

use super::*;

fn kind_of<T: std::fmt::Debug>(result: Result<T, RemoteError>) -> RemoteErrorKind {
    result.unwrap_err().kind
}

fn entry(name: &str, kind: EntryKind) -> RemoteEntry {
    RemoteEntry {
        name: name.to_string(),
        kind,
    }
}

#[test]
fn posix_rename_over_an_existing_file_replaces_it_and_the_temp_file_is_gone() {
    let mut fake = FakeRemote::new().file("x/t.html", b"old").file("x/.t.html.tmp", b"new");
    assert_eq!(fake.posix_rename("x/.t.html.tmp", "x/t.html"), Ok(true));
    assert_eq!(fake.bytes("x/t.html"), Some(&b"new"[..]));
    assert_eq!(fake.kind("x/.t.html.tmp"), None);
}

#[test]
fn posix_rename_onto_a_new_name_moves_the_file() {
    let mut fake = FakeRemote::new().file("x/.t.html.tmp", b"new");
    assert_eq!(fake.posix_rename("x/.t.html.tmp", "x/t.html"), Ok(true));
    assert_eq!(fake.bytes("x/t.html"), Some(&b"new"[..]));
    assert_eq!(fake.kind("x/.t.html.tmp"), None);
}

#[test]
fn posix_rename_without_the_extension_gives_false_and_changes_nothing() {
    let mut fake = FakeRemote::new()
        .without_posix_rename()
        .file("t.html", b"old")
        .file(".t.html.tmp", b"new");
    assert_eq!(fake.posix_rename(".t.html.tmp", "t.html"), Ok(false));
    assert_eq!(fake.bytes("t.html"), Some(&b"old"[..]));
    assert_eq!(fake.bytes(".t.html.tmp"), Some(&b"new"[..]));
}

#[rstest]
#[case::a_missing_source("missing.tmp", "t.html", RemoteErrorKind::NoSuchFile)]
#[case::a_missing_target_folder(".t.html.tmp", "nowhere/t.html", RemoteErrorKind::NoSuchFile)]
#[case::onto_a_folder(".t.html.tmp", "sub", RemoteErrorKind::Failure)]
#[case::in_a_read_only_folder("ro/.t.html.tmp", "ro/t.html", RemoteErrorKind::PermissionDenied)]
#[case::out_of_a_read_only_folder("ro/.t.html.tmp", "t.html", RemoteErrorKind::PermissionDenied)]
fn posix_rename_refuses(#[case] from: &str, #[case] to: &str, #[case] expected: RemoteErrorKind) {
    let mut fake = FakeRemote::new()
        .file(".t.html.tmp", b"new")
        .dir("sub")
        .file("ro/.t.html.tmp", b"new")
        .read_only("ro");
    let before = fake.nodes.clone();
    assert_eq!(kind_of(fake.posix_rename(from, to)), expected);
    assert_eq!(fake.nodes, before);
}

#[test]
fn a_plain_rename_onto_a_new_name_moves_the_file() {
    let mut fake = FakeRemote::new().file(".t.html.tmp", b"new");
    assert_eq!(fake.rename(".t.html.tmp", "t.html"), Ok(()));
    assert_eq!(fake.bytes("t.html"), Some(&b"new"[..]));
    assert_eq!(fake.kind(".t.html.tmp"), None);
}

#[rstest]
#[case::onto_an_existing_file(".t.html.tmp", "t.html", RemoteErrorKind::Failure)]
#[case::a_missing_source("missing.tmp", "new.html", RemoteErrorKind::NoSuchFile)]
#[case::a_missing_target_folder(".t.html.tmp", "nowhere/t.html", RemoteErrorKind::NoSuchFile)]
#[case::a_folder("sub", "moved", RemoteErrorKind::Failure)]
#[case::in_a_read_only_folder("ro/.t.html.tmp", "ro/new.html", RemoteErrorKind::PermissionDenied)]
#[case::into_a_read_only_folder(".t.html.tmp", "ro/new.html", RemoteErrorKind::PermissionDenied)]
fn a_plain_rename_refuses(#[case] from: &str, #[case] to: &str, #[case] expected: RemoteErrorKind) {
    let mut fake = FakeRemote::new()
        .file("t.html", b"old")
        .file(".t.html.tmp", b"new")
        .dir("sub")
        .file("ro/.t.html.tmp", b"new")
        .read_only("ro");
    let before = fake.nodes.clone();
    assert_eq!(kind_of(fake.rename(from, to)), expected);
    assert_eq!(fake.nodes, before);
}

#[test]
fn mkdir_makes_one_level() {
    let mut fake = FakeRemote::new();
    assert_eq!(fake.mkdir("x"), Ok(()));
    assert_eq!(fake.mkdir("/home/oh3/x/y"), Ok(()));
    assert_eq!(fake.kind("x/y"), Some(EntryKind::Dir));
}

#[rstest]
#[case::with_a_missing_parent("x/y/z", RemoteErrorKind::NoSuchFile)]
#[case::on_an_existing_folder("sub", RemoteErrorKind::Failure)]
#[case::on_an_existing_file("t.html", RemoteErrorKind::Failure)]
#[case::in_a_read_only_folder("ro/d", RemoteErrorKind::PermissionDenied)]
#[case::under_a_file("t.html/d", RemoteErrorKind::NoSuchFile)]
fn mkdir_refuses(#[case] path: &str, #[case] expected: RemoteErrorKind) {
    let mut fake = FakeRemote::new()
        .dir("sub")
        .file("t.html", b"old")
        .dir("ro")
        .read_only("ro");
    let before = fake.nodes.clone();
    assert_eq!(kind_of(fake.mkdir(path)), expected);
    assert_eq!(fake.nodes, before);
}

#[test]
fn remove_deletes_a_file_or_a_symlink() {
    let mut fake = FakeRemote::new().file("t.html", b"old").symlink("link.html", "t.html");
    assert_eq!(fake.remove("t.html"), Ok(()));
    assert_eq!(fake.remove("link.html"), Ok(()));
    assert_eq!(fake.kind("t.html"), None);
    assert_eq!(fake.kind("link.html"), None);
}

#[rstest]
#[case::a_missing_file("missing.html", RemoteErrorKind::NoSuchFile)]
#[case::a_folder("sub", RemoteErrorKind::Failure)]
#[case::in_a_read_only_folder("ro/t.html", RemoteErrorKind::PermissionDenied)]
fn remove_refuses(#[case] path: &str, #[case] expected: RemoteErrorKind) {
    let mut fake = FakeRemote::new().dir("sub").file("ro/t.html", b"old").read_only("ro");
    let before = fake.nodes.clone();
    assert_eq!(kind_of(fake.remove(path)), expected);
    assert_eq!(fake.nodes, before);
}

#[test]
fn write_creates_or_truncates_a_file() {
    let mut fake = FakeRemote::new().file("t.html", b"old and long");
    assert_eq!(fake.write("t.html", b"new"), Ok(()));
    assert_eq!(fake.write("u.html", b"fresh"), Ok(()));
    assert_eq!(fake.bytes("t.html"), Some(&b"new"[..]));
    assert_eq!(fake.bytes("u.html"), Some(&b"fresh"[..]));
}

#[rstest]
#[case::in_a_read_only_folder("ro/f", RemoteErrorKind::PermissionDenied)]
#[case::over_a_file_in_a_read_only_folder("ro/t.html", RemoteErrorKind::PermissionDenied)]
#[case::in_a_missing_folder("nowhere/f", RemoteErrorKind::NoSuchFile)]
#[case::onto_a_folder("sub", RemoteErrorKind::Failure)]
#[case::through_a_symlink_to_a_folder("dirlink", RemoteErrorKind::Failure)]
fn write_refuses(#[case] path: &str, #[case] expected: RemoteErrorKind) {
    let mut fake = FakeRemote::new()
        .dir("sub")
        .symlink("dirlink", "sub")
        .file("ro/t.html", b"old")
        .read_only("ro");
    let before = fake.nodes.clone();
    assert_eq!(kind_of(fake.write(path, b"new")), expected);
    assert_eq!(fake.nodes, before);
}

#[test]
fn write_through_a_symlink_writes_its_target_and_keeps_the_link() {
    let mut fake = FakeRemote::new()
        .file("t.html", b"old")
        .symlink("link.html", "t.html")
        .symlink("dangling.html", "/home/oh3/made.html");
    assert_eq!(fake.write("link.html", b"new"), Ok(()));
    assert_eq!(fake.write("dangling.html", b"made"), Ok(()));
    assert_eq!(fake.bytes("t.html"), Some(&b"new"[..]));
    assert_eq!(fake.bytes("made.html"), Some(&b"made"[..]));
    assert_eq!(fake.kind("link.html"), Some(EntryKind::Symlink));
    assert_eq!(fake.kind("dangling.html"), Some(EntryKind::Symlink));
}

#[rstest]
#[case::an_absolute_target("/var/www/htdocs")]
#[case::a_relative_target("../../var/www/htdocs")]
fn a_symlinked_folder_on_the_way_is_followed(#[case] target: &str) {
    let mut fake = FakeRemote::new().dir("/var/www/htdocs").symlink("/html", target);
    assert_eq!(fake.exists_dir("/html"), Ok(true));
    assert_eq!(fake.mkdir("/html/kalender"), Ok(()));
    assert_eq!(fake.write("/html/kalender/f", b"x"), Ok(()));
    assert_eq!(fake.list("/html").unwrap(), [entry("kalender", EntryKind::Dir)]);
    assert_eq!(fake.bytes("/var/www/htdocs/kalender/f"), Some(&b"x"[..]));
    assert_eq!(fake.kind("/html"), Some(EntryKind::Symlink));
}

#[test]
fn renaming_onto_a_symlink_replaces_the_link_not_its_target() {
    let mut fake = FakeRemote::new()
        .file("t.html", b"old")
        .symlink("link.html", "t.html")
        .file(".link.html.tmp", b"new");
    assert_eq!(fake.posix_rename(".link.html.tmp", "link.html"), Ok(true));
    assert_eq!(fake.kind("link.html"), Some(EntryKind::File));
    assert_eq!(fake.bytes("link.html"), Some(&b"new"[..]));
    assert_eq!(fake.bytes("t.html"), Some(&b"old"[..]));
}

#[test]
fn removing_a_symlink_keeps_its_target() {
    let mut fake = FakeRemote::new().dir("sub").symlink("dirlink", "sub");
    assert_eq!(fake.remove("dirlink"), Ok(()));
    assert_eq!(fake.kind("dirlink"), None);
    assert_eq!(fake.kind("sub"), Some(EntryKind::Dir));
}

#[test]
fn a_chrooted_login_lands_in_a_root_that_is_not_writable() {
    let mut fake = FakeRemote::chrooted().dir("/htdocs");
    assert_eq!(kind_of(fake.write("f", b"x")), RemoteErrorKind::PermissionDenied);
    assert_eq!(kind_of(fake.write("/f", b"x")), RemoteErrorKind::PermissionDenied);
    assert_eq!(kind_of(fake.mkdir("d")), RemoteErrorKind::PermissionDenied);
    assert_eq!(fake.write("htdocs/f", b"x"), Ok(()));
    assert_eq!(fake.bytes("/htdocs/f"), Some(&b"x"[..]));
}

#[test]
fn list_gives_bare_names_with_their_kind_and_no_deeper_entries() {
    let mut fake = FakeRemote::new()
        .file("x/t.html", b"old")
        .dir("x/y")
        .file("x/y/deep.html", b"deep")
        .symlink("x/link.html", "t.html");
    let mut listing = fake.list("x").unwrap();
    listing.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(
        listing,
        [
            entry("link.html", EntryKind::Symlink),
            entry("t.html", EntryKind::File),
            entry("y", EntryKind::Dir),
        ]
    );
}

#[test]
fn list_of_a_symlink_to_a_folder_lists_the_folder() {
    let mut fake = FakeRemote::new().file("sub/t.html", b"old").symlink("dirlink", "sub");
    assert_eq!(fake.list("dirlink").unwrap(), [entry("t.html", EntryKind::File)]);
}

#[test]
fn list_of_the_login_folder_and_the_root() {
    let mut fake = FakeRemote::new().file("t.html", b"old");
    assert_eq!(fake.list(".").unwrap(), [entry("t.html", EntryKind::File)]);
    assert_eq!(fake.list("/").unwrap(), [entry("home", EntryKind::Dir)]);
}

#[rstest]
#[case::a_missing_folder("nonexistent", RemoteErrorKind::NoSuchFile)]
#[case::a_file("t.html", RemoteErrorKind::NoSuchFile)]
#[case::a_symlink_to_a_file("link", RemoteErrorKind::NoSuchFile)]
#[case::a_dangling_symlink("dangling", RemoteErrorKind::NoSuchFile)]
fn list_refuses(#[case] path: &str, #[case] expected: RemoteErrorKind) {
    let mut fake = FakeRemote::new()
        .file("t.html", b"old")
        .symlink("link", "t.html")
        .symlink("dangling", "nowhere");
    assert_eq!(kind_of(fake.list(path)), expected);
}

#[rstest]
#[case::a_folder("sub", true)]
#[case::the_login_folder(".", true)]
#[case::the_root("/", true)]
#[case::up_and_back("../oh3/sub", true)]
#[case::a_missing_folder("missing", false)]
#[case::a_file("t.html", false)]
#[case::a_symlink_to_a_file("link", false)]
#[case::a_symlink_to_a_folder("dirlink", true)]
#[case::a_folder_behind_a_symlink("dirlink/inner", true)]
#[case::a_dangling_symlink("dangling", false)]
#[case::a_symlink_loop("loop", false)]
fn exists_dir_follows_symlinks_and_is_true_for_a_folder_only(#[case] path: &str, #[case] expected: bool) {
    let mut fake = FakeRemote::new()
        .dir("sub/inner")
        .file("t.html", b"old")
        .symlink("link", "t.html")
        .symlink("dirlink", "sub")
        .symlink("dangling", "nowhere")
        .symlink("loop", "loop");
    assert_eq!(fake.exists_dir(path), Ok(expected));
}

#[test]
fn every_call_is_logged_in_order_with_its_paths_as_given() {
    let mut fake = FakeRemote::new();
    let _ = fake.exists_dir("k");
    let _ = fake.mkdir("k");
    let _ = fake.list("k");
    let _ = fake.write("k/.a.tmp", b"a");
    let _ = fake.posix_rename("k/.a.tmp", "k/a");
    let _ = fake.rename("k/a", "k/b");
    let _ = fake.remove("missing");
    assert_eq!(
        fake.calls(),
        [
            Call::ExistsDir("k".to_string()),
            Call::Mkdir("k".to_string()),
            Call::List("k".to_string()),
            Call::Write("k/.a.tmp".to_string()),
            Call::PosixRename("k/.a.tmp".to_string(), "k/a".to_string()),
            Call::Rename("k/a".to_string(), "k/b".to_string()),
            Call::Remove("missing".to_string()),
        ]
    );
    fake.clear_calls();
    assert_eq!(fake.calls(), []);
}

#[test]
fn a_failure_at_an_index_fails_that_call_only_and_changes_nothing() {
    let mut fake = FakeRemote::new().fail_call(1, RemoteErrorKind::Timeout, "Timeout");
    assert_eq!(fake.write("a", b"a"), Ok(()));
    assert_eq!(
        fake.write("b", b"b"),
        Err(RemoteError::new(RemoteErrorKind::Timeout, "Timeout"))
    );
    assert_eq!(fake.write("c", b"c"), Ok(()));
    assert_eq!(fake.kind("b"), None);
    assert_eq!(fake.calls().len(), 3);
}

#[rstest]
#[case::as_the_path(Call::Write("k/x".to_string()))]
#[case::as_a_rename_source(Call::Rename("k/x".to_string(), "k/y".to_string()))]
#[case::as_a_rename_target(Call::PosixRename("k/y".to_string(), "k/x".to_string()))]
fn a_failure_on_a_path_fails_every_call_naming_it(#[case] call: Call) {
    let mut fake = FakeRemote::new()
        .file("k/y", b"y")
        .fail_path("k/x", RemoteErrorKind::Disconnected, "gone");
    let before = fake.nodes.clone();
    let result = match &call {
        Call::Write(path) => fake.write(path, b"x"),
        Call::Rename(from, to) => fake.rename(from, to),
        Call::PosixRename(from, to) => fake.posix_rename(from, to).map(|_| ()),
        _ => unreachable!(),
    };
    assert_eq!(result, Err(RemoteError::new(RemoteErrorKind::Disconnected, "gone")));
    assert_eq!(fake.nodes, before);
    assert_eq!(fake.calls(), [call]);
}

#[test]
fn a_failure_on_a_path_leaves_other_paths_alone() {
    let mut fake = FakeRemote::new().fail_path("k/x", RemoteErrorKind::Disconnected, "gone");
    assert_eq!(fake.mkdir("k"), Ok(()));
    assert_eq!(fake.write("k/xy", b"x"), Ok(()));
}
