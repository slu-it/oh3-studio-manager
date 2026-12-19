//! The `staffing` scenario: two people working and the three kinds of staffing mark on yesterday, today, tomorrow.

use oh3_core::{PeopleWorking, StaffingRole, StudioColor};

use crate::Failure;
use crate::kit::{Kit, Slot, storage};

/// Two people work. Yesterday, today and tomorrow each have:
/// - three entries needing a person, 09:00 to 11:00 in three studios (an overlap: three run, two work),
/// - an entry of a type needing nobody, 09:30 to 10:30 in the fourth studio (it overlaps and must not count),
/// - two entries 13:00 to 14:00 in two studios and one at 14:00 to 15:00 in a third, without the break between them
///   (two alone would be no conflict with two people: the start of the third cuts both breaks, three are busy),
/// - an entry of a type that only marks time ("Blockiert"), 13:00 to 14:00 in the fourth studio: never counted, never
///   warned (ADR 0023).
///
/// The entry needing nobody is one that needs somebody free: with the three bound, nobody is (ADR 0023).
pub(crate) fn staffing(kit: &Kit<'_>) -> Result<(), Failure> {
    let two = PeopleWorking::new(2).ok_or_else(|| Failure::Storage("two people cannot work".to_owned()))?;
    kit.db.set_people_working(two).map_err(storage)?;
    let types = kit.types()?;
    let needing = types.iter().find(|kind| kind.staffing == StaffingRole::Binds);
    let needing = needing.ok_or_else(|| Failure::Storage("no entry type binds a person".to_owned()))?;
    let alone = types.iter().find(|kind| kind.staffing == StaffingRole::NeedsFree);
    let alone = alone.ok_or_else(|| Failure::Storage("no entry type needs somebody free".to_owned()))?;
    let marker = types.iter().find(|kind| kind.staffing == StaffingRole::Marker);
    let marker = marker.ok_or_else(|| Failure::Storage("no entry type only marks time".to_owned()))?;
    let studios = [
        kit.studio("Studio Nord", StudioColor::Blue)?,
        kit.studio("Studio Süd", StudioColor::Orange)?,
        kit.studio("Loft", StudioColor::Green)?,
        kit.studio("Zyklorama", StudioColor::Purple)?,
    ];
    for offset in -1..=1 {
        let day = kit.day(offset)?;
        let put = |studio, kind: &oh3_core::EntryType, from, to, title| {
            let mut slot = Slot::new(studio, day, from, to);
            slot.kind = Some(kind.id);
            slot.title = title;
            kit.entry(&slot)
        };
        put(studios[0], needing, (9, 0), (11, 0), "Überlappung 1")?;
        put(studios[1], needing, (9, 0), (11, 0), "Überlappung 2")?;
        put(studios[2], needing, (9, 0), (11, 0), "Überlappung 3")?;
        put(studios[3], alone, (9, 30), (10, 30), "Ohne Person")?;
        put(studios[0], needing, (13, 0), (14, 0), "Nahtlos 1")?;
        put(studios[1], needing, (13, 0), (14, 0), "Nahtlos 2")?;
        put(studios[2], needing, (14, 0), (15, 0), "Nahtlos danach")?;
        put(studios[3], marker, (13, 0), (14, 0), "Blockiert")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use oh3_core::{CalendarEntry, EntryConflicts, PeopleWorking, StaffingRole, conflicts, day_range, staffed_entries};
    use oh3_storage::Database;

    use crate::Scenario;
    use crate::kit::planted;

    const TODAY: jiff::civil::Date = date(2026, 12, 18);

    fn entry_titled<'a>(entries: &'a [CalendarEntry], title: &str) -> &'a CalendarEntry {
        let found: Vec<_> = entries.iter().filter(|e| e.details.title() == title).collect();
        assert_eq!(found.len(), 1, "entries titled {title}");
        found[0]
    }

    /// The conflicts of every entry on `day`, with two people working, and the entries of the day.
    fn on_day(db: &Database, offset: i32) -> (oh3_core::Conflicts, Vec<CalendarEntry>) {
        let day = TODAY.checked_add(jiff::Span::new().days(offset)).unwrap();
        let entries = db.entries_in(&day_range(day)).unwrap();
        let staffed = staffed_entries(&entries, &db.entry_types().unwrap());
        (conflicts(&staffed, db.planning().unwrap()), entries)
    }

    #[test]
    fn two_people_work() {
        let (_dir, db) = planted(Scenario::Staffing, TODAY);
        assert_eq!(db.planning().unwrap().people, PeopleWorking::new(2).unwrap());
    }

    #[test]
    fn three_overlapping_entries_conflict_on_each_of_the_three_days() {
        let (_dir, db) = planted(Scenario::Staffing, TODAY);
        for offset in -1..=1 {
            let (found, entries) = on_day(&db, offset);
            for title in ["Überlappung 1", "Überlappung 2", "Überlappung 3"] {
                let id = entry_titled(&entries, title).id;
                let marks = found
                    .of(id)
                    .unwrap_or_else(|| panic!("{title} on day {offset:+} has no conflict"));
                assert!(!marks.overlaps.is_empty(), "{title} on day {offset:+}");
                assert_eq!(marks.overlap_partners.len(), 2, "{title} on day {offset:+}");
            }
        }
    }

    #[test]
    fn back_to_back_entries_in_different_studios_conflict_on_each_of_the_three_days() {
        let (_dir, db) = planted(Scenario::Staffing, TODAY);
        for offset in -1..=1 {
            let (found, entries) = on_day(&db, offset);
            let first = entry_titled(&entries, "Nahtlos 1");
            let second = entry_titled(&entries, "Nahtlos 2");
            let next = entry_titled(&entries, "Nahtlos danach");
            assert_ne!(first.studio, next.studio);
            assert_eq!(first.time.end(), next.time.start());
            assert_eq!(second.time.end(), next.time.start());
            assert_eq!(found.of(first.id).unwrap().ends_too_close, vec![next.id]);
            assert_eq!(found.of(second.id).unwrap().ends_too_close, vec![next.id]);
            let mut starts_too_close = found.of(next.id).unwrap().starts_too_close.clone();
            starts_too_close.sort();
            let mut want = vec![first.id, second.id];
            want.sort();
            assert_eq!(starts_too_close, want);
        }
    }

    #[test]
    fn the_entry_of_a_type_without_a_person_overlaps_but_does_not_count() {
        let (_dir, db) = planted(Scenario::Staffing, TODAY);
        let types = db.entry_types().unwrap();
        for offset in -1..=1 {
            let (found, entries) = on_day(&db, offset);
            let free = entry_titled(&entries, "Ohne Person");
            let kind = types.iter().find(|kind| Some(kind.id) == free.kind).unwrap();
            assert_eq!(kind.staffing, StaffingRole::NeedsFree);
            let overlapped = entry_titled(&entries, "Überlappung 1");
            assert!(free.time.overlaps(&overlapped.time), "it must overlap the three");
            for entry in &entries {
                let partners = found.of(entry.id).map(|marks| {
                    [&marks.overlap_partners, &marks.ends_too_close, &marks.starts_too_close]
                        .iter()
                        .any(|ids| ids.contains(&free.id))
                });
                assert_ne!(
                    partners,
                    Some(true),
                    "{} lists the entry without a person",
                    entry.details.title()
                );
            }
        }
    }

    #[test]
    fn the_entry_needing_somebody_free_is_warned_while_the_three_are_bound_on_each_of_the_three_days() {
        let (_dir, db) = planted(Scenario::Staffing, TODAY);
        for offset in -1..=1 {
            let (found, entries) = on_day(&db, offset);
            let free = entry_titled(&entries, "Ohne Person");
            let three =
                ["Überlappung 1", "Überlappung 2", "Überlappung 3"].map(|title| entry_titled(&entries, title).id);
            let mut partners = three.to_vec();
            partners.sort_by_key(|&id| (entries.iter().find(|e| e.id == id).unwrap().time.start(), id));
            assert_eq!(
                found.of(free.id),
                Some(&EntryConflicts {
                    no_one_free: vec![free.time],
                    no_one_free_partners: partners,
                    ..EntryConflicts::default()
                }),
                "day {offset:+}"
            );
        }
    }

    #[test]
    fn the_blocked_entry_is_neither_bound_nor_watched_on_each_of_the_three_days() {
        let (_dir, db) = planted(Scenario::Staffing, TODAY);
        let types = db.entry_types().unwrap();
        for offset in -1..=1 {
            let (found, entries) = on_day(&db, offset);
            let blocked = entry_titled(&entries, "Blockiert");
            let kind = types.iter().find(|kind| Some(kind.id) == blocked.kind).unwrap();
            assert_eq!(kind.staffing, StaffingRole::Marker);
            let staffed = staffed_entries(&entries, &types);
            let listed: Vec<_> = staffed
                .bound
                .iter()
                .chain(&staffed.watched)
                .map(|busy| busy.id)
                .collect();
            assert!(!listed.contains(&blocked.id), "day {offset:+}");
            assert!(found.of(blocked.id).is_none(), "day {offset:+}");
        }
    }
}
