use std::collections::BTreeMap;

use rstest::rstest;

use super::*;

const A: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-00000000000a";
const B: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-00000000000b";
const GONE: &str = "studio-0193f4a2-7b3c-7d4e-8f5a-0000000000ff";

/// The local files of studios `stems` plus the combined three, each with `<its name>` as bytes.
fn local(stems: &[&str]) -> BTreeMap<String, Vec<u8>> {
    stems
        .iter()
        .chain(&["studios"])
        .flat_map(|stem| ["html", "json", "ics"].map(|extension| format!("{stem}.{extension}")))
        .map(|name| (name.clone(), format!("<{name}>").into_bytes()))
        .collect()
}

fn map_of(local: &BTreeMap<String, Vec<u8>>) -> UploadMap {
    UploadMap(local.clone())
}

fn entry(name: &str, kind: EntryKind) -> RemoteEntry {
    RemoteEntry {
        name: name.to_string(),
        kind,
    }
}

fn files(names: &[&str]) -> Vec<RemoteEntry> {
    names.iter().map(|name| entry(name, EntryKind::File)).collect()
}

/// The listing of a remote folder that holds every local file.
fn listed(local: &BTreeMap<String, Vec<u8>>) -> Vec<RemoteEntry> {
    local.keys().map(|name| entry(name, EntryKind::File)).collect()
}

fn uploads<'a>(plan: &Plan<'a>) -> Vec<&'a str> {
    plan.uploads.iter().map(|(name, _)| *name).collect()
}

#[test]
fn an_empty_map_uploads_every_file_json_then_ics_then_html_each_by_name() {
    let local = local(&[B, A]);
    let plan = plan(&local, &[], &UploadMap::new());
    let expected: Vec<String> = ["json", "ics", "html"]
        .iter()
        .flat_map(|extension| [A, B, "studios"].map(|stem| format!("{stem}.{extension}")))
        .collect();
    assert_eq!(uploads(&plan), expected);
}

#[test]
fn an_upload_carries_the_files_bytes() {
    let local = local(&[A]);
    let plan = plan(&local, &[], &UploadMap::new());
    assert_eq!(plan.uploads.len(), local.len());
    for (name, bytes) in &plan.uploads {
        assert_eq!(*bytes, format!("<{name}>").as_bytes());
    }
}

#[test]
fn a_map_equal_to_the_local_files_uploads_nothing() {
    let local = local(&[A, B]);
    let listing = listed(&local);
    let plan = plan(&local, &listing, &map_of(&local));
    assert_eq!(uploads(&plan), Vec::<&str>::new());
}

#[test]
fn only_the_changed_file_goes_up() {
    let local = local(&[A, B]);
    let mut map = map_of(&local);
    map.0.insert(format!("{B}.ics"), b"older".to_vec());
    let listing = listed(&local);
    let plan = plan(&local, &listing, &map);
    assert_eq!(uploads(&plan), [format!("{B}.ics")]);
}

#[test]
fn a_file_missing_from_the_map_goes_up() {
    let local = local(&[A]);
    let mut map = map_of(&local);
    map.0.remove("studios.html");
    let listing = listed(&local);
    let plan = plan(&local, &listing, &map);
    assert_eq!(uploads(&plan), ["studios.html"]);
}

#[rstest]
#[case::missing_from_the_listing(None, true)]
#[case::listed_as_a_symlink(Some(EntryKind::Symlink), true)]
#[case::listed_as_a_file(Some(EntryKind::File), false)]
fn a_file_the_map_holds_goes_up_again_when_the_listing_lacks_it(
    #[case] kind: Option<EntryKind>,
    #[case] goes_up: bool,
) {
    let local = local(&[A]);
    let mut listing: Vec<RemoteEntry> = listed(&local)
        .into_iter()
        .filter(|entry| entry.name != "studios.json")
        .collect();
    listing.extend(kind.map(|kind| entry("studios.json", kind)));
    let plan = plan(&local, &listing, &map_of(&local));
    let expected: &[&str] = if goes_up { &["studios.json"] } else { &[] };
    assert_eq!(uploads(&plan), expected);
}

#[test]
fn the_files_of_a_studio_not_local_are_removed_by_name_and_the_local_ones_stay() {
    let local = local(&[A]);
    let listing = files(&[
        &format!("{GONE}.json"),
        &format!("{A}.html"),
        &format!("{GONE}.html"),
        &format!("{GONE}.ics"),
        "studios.json",
    ]);
    let plan = plan(&local, &listing, &map_of(&local));
    assert_eq!(
        plan.removals,
        [format!("{GONE}.html"), format!("{GONE}.ics"), format!("{GONE}.json")]
    );
}

#[test]
fn the_combined_files_are_never_removed_also_when_missing_locally() {
    let local: BTreeMap<String, Vec<u8>> = BTreeMap::from([(format!("{A}.json"), b"{}".to_vec())]);
    let listing = files(&["studios.html", "studios.json", "studios.ics"]);
    let plan = plan(&local, &listing, &map_of(&local));
    assert_eq!(plan.removals, Vec::<&str>::new());
}

#[test]
fn our_leftover_temp_files_are_removed() {
    let local = local(&[A]);
    let mut listing = listed(&local);
    listing.extend(files(&[
        &format!(".{GONE}.ics.tmp"),
        ".studios.json.tmp",
        &format!(".{A}.html.tmp"),
    ]));
    let plan = plan(&local, &listing, &map_of(&local));
    assert_eq!(
        plan.removals,
        [
            format!(".{A}.html.tmp"),
            format!(".{GONE}.ics.tmp"),
            ".studios.json.tmp".to_string()
        ]
    );
}

#[test]
fn the_temp_file_of_a_file_going_up_is_not_removed_as_the_upload_replaces_it() {
    let local = local(&[A]);
    let mut map = map_of(&local);
    map.0.remove("studios.json");
    let mut listing = listed(&local);
    listing.extend(files(&[".studios.json.tmp", ".studios.ics.tmp"]));
    let plan = plan(&local, &listing, &map);
    assert_eq!(plan.removals, [".studios.ics.tmp"]);
}

#[rstest]
#[case::a_foreign_page(entry("index.html", EntryKind::File))]
#[case::a_studio_name_without_a_uuid(entry("studio-notauuid.html", EntryKind::File))]
#[case::a_hidden_foreign_file(entry(".htaccess", EntryKind::File))]
#[case::a_foreign_temp_file(entry(".index.html.tmp", EntryKind::File))]
#[case::another_extension(entry(&format!("{GONE}.css"), EntryKind::File))]
#[case::a_folder_with_a_generated_name(entry(&format!("{GONE}.html"), EntryKind::Dir))]
#[case::a_symlink_with_a_generated_name(entry(&format!("{GONE}.html"), EntryKind::Symlink))]
#[case::something_else_with_a_generated_name(entry(&format!("{GONE}.html"), EntryKind::Other))]
#[case::a_folder_with_a_temp_name(entry(".studios.json.tmp", EntryKind::Dir))]
#[case::a_symlink_with_a_temp_name(entry(&format!(".{GONE}.ics.tmp"), EntryKind::Symlink))]
fn other_names_folders_and_symlinks_are_never_removed(#[case] entry: RemoteEntry) {
    let local = local(&[A]);
    let listing = [entry];
    let plan = plan(&local, &listing, &map_of(&local));
    assert_eq!(plan.removals, Vec::<&str>::new());
}
