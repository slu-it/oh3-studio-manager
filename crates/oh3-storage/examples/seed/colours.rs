//! The `colours` scenario: every studio colour with every entry type's pattern, today.

use oh3_core::StudioColor;

use crate::Failure;
use crate::kit::{Kit, Slot};

const NAMES: [&str; 8] = [
    "Studio Rot",
    "Studio Orange",
    "Studio Gelb",
    "Studio Grün",
    "Studio Petrol",
    "Studio Blau",
    "Studio Lila",
    "Studio Rosa",
];

/// Eight studios, one per colour; today each has one hour-long entry per entry type, one after the other from 08:00.
pub(crate) fn colours(kit: &Kit<'_>) -> Result<(), Failure> {
    let types = kit.types()?;
    for (color, name) in StudioColor::ALL.into_iter().zip(NAMES) {
        let studio = kit.studio(name, color)?;
        for (n, kind) in types.iter().enumerate() {
            let hour = u8::try_from(8 + n).map_err(|_| Failure::Storage("too many entry types".to_owned()))?;
            let mut slot = Slot::new(studio, kit.today, (hour, 0), (hour + 1, 0));
            slot.kind = Some(kind.id);
            slot.title = kind.name.as_str();
            kit.entry(&slot)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use oh3_core::{StudioColor, day_range};

    use crate::Scenario;
    use crate::kit::planted;

    const TODAY: jiff::civil::Date = date(2026, 12, 18);

    #[test]
    fn one_studio_per_colour() {
        let (_dir, db) = planted(Scenario::Colours, TODAY);
        let colours: Vec<_> = db.studios().unwrap().iter().map(|studio| studio.color).collect();
        assert_eq!(colours, StudioColor::ALL);
    }

    #[test]
    fn today_every_studio_has_one_entry_of_every_type() {
        let (_dir, db) = planted(Scenario::Colours, TODAY);
        let types: Vec<_> = db.entry_types().unwrap().iter().map(|kind| kind.id).collect();
        let today = db.entries_in(&day_range(TODAY)).unwrap();
        assert_eq!(today.len(), 8 * types.len());
        for studio in db.studios().unwrap() {
            let mut kinds: Vec<_> = today
                .iter()
                .filter(|entry| entry.studio == studio.id)
                .map(|entry| entry.kind.unwrap())
                .collect();
            let mut want = types.clone();
            kinds.sort();
            want.sort();
            assert_eq!(kinds, want, "studio {}", studio.name.as_str());
        }
    }
}
