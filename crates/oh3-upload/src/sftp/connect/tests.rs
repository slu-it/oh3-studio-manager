use super::*;

#[test]
fn the_inactivity_limit_is_30_seconds() {
    assert_eq!(config().inactivity_timeout, Some(Duration::from_secs(30)));
}
