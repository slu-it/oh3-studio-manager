use super::*;
use crate::test_support::MemoryStorage;
use eframe::Storage as _;
use rstest::rstest;

const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFHGkJ9JKmdcfsOk+DGhlSTOIXsG21IEuWsLaYixWrnA";

fn key() -> HostKey {
    HostKey::parse(KEY).unwrap()
}

/// A storage holding `pairs` as stored text.
fn stored(pairs: &[(&str, &str)]) -> MemoryStorage {
    let mut storage = MemoryStorage::default();
    for (key, value) in pairs {
        storage.set_string(key, (*value).to_owned());
    }
    storage
}

/// A storage with the upload on to `sftp.example.de:2222` as `oh3` into `kalender`, the key trusted for that server.
fn complete() -> MemoryStorage {
    stored(&[
        (ENABLED_KEY, "on"),
        (HOST_KEY, "sftp.example.de"),
        (PORT_KEY, "2222"),
        (USER_KEY, "oh3"),
        (FOLDER_KEY, "kalender"),
        (HOST_KEY_KEY, KEY),
        (HOST_KEY_FOR_KEY, "sftp.example.de:2222"),
    ])
}

#[test]
fn no_storage_gives_off_port_22_and_nothing_else() {
    assert_eq!(UploadSettings::load(None), UploadSettings::default());
    assert_eq!(
        (UploadSettings::default().enabled, UploadSettings::default().port),
        (false, 22)
    );
}

#[test]
fn stored_values_are_loaded() {
    let settings = UploadSettings::load(Some(&complete()));

    assert!(settings.enabled);
    assert_eq!(
        settings.target(),
        Target {
            host: "sftp.example.de".to_owned(),
            port: 2222,
            user: "oh3".to_owned(),
            folder: "kalender".to_owned(),
        }
    );
    assert_eq!(settings.trusted(), Some(&key()));
}

#[rstest]
#[case::off("off", false)]
#[case::damaged("yes", false)]
#[case::empty("", false)]
#[case::on("on", true)]
fn the_switch_is_on_only_when_stored_on(#[case] text: &str, #[case] enabled: bool) {
    let settings = UploadSettings::load(Some(&stored(&[(ENABLED_KEY, text)])));

    assert_eq!(settings.enabled, enabled);
}

#[rstest]
#[case::zero("0", 22)]
#[case::too_big("65536", 22)]
#[case::negative("-1", 22)]
#[case::not_a_number("ssh", 22)]
#[case::empty("", 22)]
#[case::lowest("1", 1)]
#[case::highest("65535", 65535)]
fn a_port_outside_1_to_65535_is_22(#[case] text: &str, #[case] port: u16) {
    let settings = UploadSettings::load(Some(&stored(&[(PORT_KEY, text)])));

    assert_eq!(settings.port, port);
}

#[rstest]
#[case::damaged_key(&[(HOST_KEY_KEY, "ssh-ed25519 kaputt")])]
#[case::empty_key(&[(HOST_KEY_KEY, "")])]
#[case::for_another_host(&[(HOST_KEY_FOR_KEY, "other.example.de:2222")])]
#[case::for_another_port(&[(HOST_KEY_FOR_KEY, "sftp.example.de:22")])]
#[case::for_nothing(&[(HOST_KEY_FOR_KEY, "")])]
fn a_damaged_key_or_one_for_another_server_is_none_and_leaves_the_rest(#[case] changes: &[(&str, &str)]) {
    let mut storage = complete();
    for (key, value) in changes {
        storage.set_string(key, (*value).to_owned());
    }

    let settings = UploadSettings::load(Some(&storage));

    assert_eq!(settings.trusted(), None);
    assert_eq!(settings.target(), UploadSettings::load(Some(&complete())).target());
}

#[test]
fn saved_settings_load_again_with_their_key() {
    let mut settings = UploadSettings {
        enabled: true,
        host: "sftp.example.de".to_owned(),
        port: 2222,
        user: "oh3".to_owned(),
        folder: "/html/kalender".to_owned(),
        ..UploadSettings::default()
    };
    settings.trust(key());
    let mut storage = MemoryStorage::default();

    settings.save(&mut storage);

    assert_eq!(storage.get_string(ENABLED_KEY).as_deref(), Some("on"));
    assert_eq!(storage.get_string(PORT_KEY).as_deref(), Some("2222"));
    assert_eq!(storage.get_string(HOST_KEY_KEY).as_deref(), Some(KEY));
    assert_eq!(
        storage.get_string(HOST_KEY_FOR_KEY).as_deref(),
        Some("sftp.example.de:2222")
    );
    assert_eq!(UploadSettings::load(Some(&storage)), settings);
}

#[test]
fn off_is_saved_as_off_and_over_on() {
    let mut storage = complete();

    UploadSettings::default().save(&mut storage);

    assert_eq!(storage.get_string(ENABLED_KEY).as_deref(), Some("off"));
    assert!(!UploadSettings::load(Some(&storage)).enabled);
}

#[test]
fn host_user_and_folder_are_saved_trimmed() {
    let settings = UploadSettings {
        host: "  sftp.example.de ".to_owned(),
        user: " oh3\t".to_owned(),
        folder: " kalender ".to_owned(),
        ..UploadSettings::default()
    };
    let mut storage = MemoryStorage::default();

    settings.save(&mut storage);

    assert_eq!(storage.get_string(HOST_KEY).as_deref(), Some("sftp.example.de"));
    assert_eq!(storage.get_string(USER_KEY).as_deref(), Some("oh3"));
    assert_eq!(storage.get_string(FOLDER_KEY).as_deref(), Some("kalender"));
}

#[rstest]
#[case::another_host("other.example.de", 2222)]
#[case::another_port("sftp.example.de", 22)]
fn a_key_is_dropped_when_saved_with_another_host_or_port(#[case] host: &str, #[case] port: u16) {
    let mut settings = UploadSettings::load(Some(&complete()));
    settings.host = host.to_owned();
    settings.port = port;
    let mut storage = complete();

    settings.save(&mut storage);

    assert_eq!(settings.trusted(), None);
    assert_eq!(storage.get_string(HOST_KEY_KEY).as_deref(), Some(""));
    assert_eq!(UploadSettings::load(Some(&storage)).trusted(), None);
}

#[test]
fn a_key_trusted_for_a_host_with_spaces_stays_for_the_trimmed_host() {
    let mut settings = UploadSettings {
        host: " sftp.example.de ".to_owned(),
        ..UploadSettings::default()
    };
    settings.trust(key());
    let mut storage = MemoryStorage::default();

    settings.save(&mut storage);

    assert_eq!(UploadSettings::load(Some(&storage)).trusted(), Some(&key()));
}

#[test]
fn the_target_is_trimmed() {
    let settings = UploadSettings {
        host: " sftp.example.de ".to_owned(),
        user: " oh3 ".to_owned(),
        folder: " kalender ".to_owned(),
        ..UploadSettings::default()
    };

    assert_eq!(
        settings.target(),
        Target {
            host: "sftp.example.de".to_owned(),
            port: 22,
            user: "oh3".to_owned(),
            folder: "kalender".to_owned(),
        }
    );
}

#[rstest]
#[case::complete("sftp.example.de", 22, "oh3", true)]
#[case::no_host(" ", 22, "oh3", false)]
#[case::no_user("sftp.example.de", 22, "", false)]
#[case::port_zero("sftp.example.de", 0, "oh3", false)]
fn complete_means_host_user_and_a_valid_port(
    #[case] host: &str,
    #[case] port: u16,
    #[case] user: &str,
    #[case] complete: bool,
) {
    let settings = UploadSettings {
        host: host.to_owned(),
        port,
        user: user.to_owned(),
        ..UploadSettings::default()
    };

    assert_eq!(settings.is_complete(), complete);
}

#[rstest]
#[case::host(|settings: &mut UploadSettings| settings.host = "other.example.de".to_owned())]
#[case::port(|settings: &mut UploadSettings| settings.port = 22)]
fn a_key_of_another_server_is_forgotten_for_good(#[case] away: fn(&mut UploadSettings)) {
    let mut settings = UploadSettings::load(Some(&complete()));
    let home = settings.clone();
    away(&mut settings);
    settings.forget_foreign_key();
    settings.host.clone_from(&home.host);
    settings.port = home.port;
    assert_eq!(settings.trusted(), None);
}

#[test]
fn the_key_of_the_current_server_is_kept() {
    let mut settings = UploadSettings::load(Some(&complete()));
    settings.forget_foreign_key();
    assert_eq!(settings.trusted(), Some(&key()));
}
