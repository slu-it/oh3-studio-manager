use rstest::rstest;
use russh_sftp::protocol::FileMode;

use super::*;

// The modes as OpenSSH reported them in a listing (spike-sftp/out/sftp-ops.txt: 33188, 16877, 41471); a FIFO is other.
#[rstest]
#[case::file(0o100_644, EntryKind::File)]
#[case::folder(0o040_755, EntryKind::Dir)]
#[case::symlink(0o120_777, EntryKind::Symlink)]
#[case::fifo(0o010_644, EntryKind::Other)]
fn a_listed_entry_has_the_kind_of_its_mode(#[case] mode: u32, #[case] expected: EntryKind) {
    assert_eq!(entry_kind(FileType::from(FileMode::from_bits_truncate(mode))), expected);
}
