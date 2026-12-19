//! Plants a scenario into a data folder, for real-app checks (`run-app.sh --seed <scenario>`).
//!
//! `cargo run -q -p oh3-storage --example seed -- --data <dir> --scenario everyday|colours|staffing|long
//! [--today YYYY-MM-DD]`. Only the public storage API and values made by the core's own checks: what the app could not
//! store, the seed cannot either. Every entry is placed relative to "today" (the Berlin date now, or `--today`).
//!
//! Exit codes: 0 seeded, 1 storage error, 2 the database already has a studio, 3 usage error.

use std::path::PathBuf;
use std::process::ExitCode;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use oh3_storage::Database;

mod colours;
mod everyday;
mod kit;
mod long;
mod staffing;

use kit::{Kit, storage};

const USAGE: &str = "usage: seed --data <dir> --scenario everyday|colours|staffing|long [--today YYYY-MM-DD]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scenario {
    Everyday,
    Colours,
    Staffing,
    Long,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Args {
    data: PathBuf,
    scenario: Scenario,
    today: Option<Date>,
}

/// Why the seed did not run to the end; each has its exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Failure {
    Usage(String),
    /// The database has a studio already: a seed would mix with real data.
    Refused,
    Storage(String),
}

impl Failure {
    fn exit_code(&self) -> u8 {
        match self {
            Failure::Storage(_) => 1,
            Failure::Refused => 2,
            Failure::Usage(_) => 3,
        }
    }
}

fn parse_args(args: &[String]) -> Result<Args, Failure> {
    let mut data = None;
    let mut scenario = None;
    let mut today = None;
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let mut value = || {
            rest.next()
                .ok_or_else(|| Failure::Usage(format!("{flag} needs a value")))
        };
        match flag.as_str() {
            "--data" => data = Some(PathBuf::from(value()?)),
            "--scenario" => {
                let name = value()?;
                scenario = Some(match name.as_str() {
                    "everyday" => Scenario::Everyday,
                    "colours" => Scenario::Colours,
                    "staffing" => Scenario::Staffing,
                    "long" => Scenario::Long,
                    other => return Err(Failure::Usage(format!("unknown scenario {other}"))),
                });
            }
            "--today" => {
                let text = value()?;
                today = Some(
                    text.parse::<Date>()
                        .map_err(|err| Failure::Usage(format!("--today {text}: {err}")))?,
                );
            }
            other => return Err(Failure::Usage(format!("unknown argument {other}"))),
        }
    }
    match (data, scenario) {
        (Some(data), Some(scenario)) => Ok(Args { data, scenario, today }),
        (None, _) => Err(Failure::Usage("--data is missing".to_owned())),
        (_, None) => Err(Failure::Usage("--scenario is missing".to_owned())),
    }
}

/// The Berlin date of `now` (the bundled time zone data, ADR 0013).
fn berlin_date(now: Timestamp) -> Result<Date, Failure> {
    let berlin =
        TimeZone::get("Europe/Berlin").map_err(|err| Failure::Storage(format!("no Berlin time zone: {err}")))?;
    Ok(berlin.to_datetime(now).date())
}

/// Opens (creating and migrating) the database in `args.data`, refuses one that has a studio, plants the scenario.
fn execute(args: &Args, today: Date) -> Result<(), Failure> {
    let db = Database::open_in(&args.data).map_err(storage)?;
    if !db.studios().map_err(storage)?.is_empty() {
        return Err(Failure::Refused);
    }
    plant(&db, args.scenario, today)
}

fn plant(db: &Database, scenario: Scenario, today: Date) -> Result<(), Failure> {
    let kit = Kit { db, today };
    match scenario {
        Scenario::Everyday => everyday::everyday(&kit),
        Scenario::Colours => colours::colours(&kit),
        Scenario::Staffing => staffing::staffing(&kit),
        Scenario::Long => long::long(&kit),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = parse_args(&args).and_then(|parsed| {
        let today = match parsed.today {
            Some(day) => day,
            None => berlin_date(Timestamp::now())?,
        };
        execute(&parsed, today)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            match &failure {
                Failure::Usage(message) => eprintln!("seed: {message}\n{USAGE}"),
                Failure::Refused => eprintln!("seed: the database already has a studio; seed a fresh data folder"),
                Failure::Storage(message) => eprintln!("seed: {message}"),
            }
            ExitCode::from(failure.exit_code())
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use oh3_core::{StudioColor, StudioName};
    use rstest::rstest;

    use super::*;

    const TODAY: Date = date(2026, 12, 18);

    fn strings(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn args_name_data_scenario_and_optional_today() {
        let parsed = parse_args(&strings(&[
            "--data",
            "/tmp/d",
            "--scenario",
            "colours",
            "--today",
            "2026-12-18",
        ]));
        assert_eq!(
            parsed,
            Ok(Args {
                data: PathBuf::from("/tmp/d"),
                scenario: Scenario::Colours,
                today: Some(TODAY),
            })
        );
        let parsed = parse_args(&strings(&["--scenario", "long", "--data", "x"])).unwrap();
        assert_eq!((parsed.scenario, parsed.today), (Scenario::Long, None));
    }

    #[rstest]
    #[case::nothing(&[])]
    #[case::no_scenario(&["--data", "x"])]
    #[case::no_data(&["--scenario", "long"])]
    #[case::unknown_scenario(&["--data", "x", "--scenario", "huge"])]
    #[case::bad_day(&["--data", "x", "--scenario", "long", "--today", "tomorrow"])]
    #[case::unknown_flag(&["--data", "x", "--scenario", "long", "--fast"])]
    #[case::flag_without_value(&["--data", "x", "--scenario"])]
    fn bad_args_are_usage_errors(#[case] parts: &[&str]) {
        let failure = parse_args(&strings(parts)).unwrap_err();
        assert!(matches!(failure, Failure::Usage(_)), "{failure:?}");
        assert_eq!(failure.exit_code(), 3);
    }

    #[test]
    fn exit_codes_tell_the_failures_apart() {
        assert_eq!(Failure::Storage("x".into()).exit_code(), 1);
        assert_eq!(Failure::Refused.exit_code(), 2);
    }

    #[test]
    fn berlin_date_is_the_date_on_the_berlin_clock() {
        // 23:30 UTC on 18 December is 00:30 on the 19th in Berlin (CET, UTC+1).
        let now: Timestamp = "2026-12-18T23:30:00Z".parse().unwrap();
        assert_eq!(berlin_date(now), Ok(date(2026, 12, 19)));
    }

    #[test]
    fn a_database_with_a_studio_is_refused_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in(dir.path()).unwrap();
        db.add_studio(&StudioName::parse("Mine").unwrap(), StudioColor::Red)
            .unwrap();
        drop(db);
        let args = Args {
            data: dir.path().to_path_buf(),
            scenario: Scenario::Everyday,
            today: None,
        };
        assert_eq!(execute(&args, TODAY), Err(Failure::Refused));
        let db = Database::open_in(dir.path()).unwrap();
        assert_eq!(db.studios().unwrap().len(), 1);
    }
}
