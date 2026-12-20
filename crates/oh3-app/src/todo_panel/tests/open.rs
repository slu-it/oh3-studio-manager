//! A card opens its booking, and the ids of the cards and of the page stay with their records.

use super::*;

/// The commands sent but the watches, which every page sends.
fn sent(worker: &FakeWorker) -> Vec<StoreCommand> {
    worker
        .commands()
        .into_iter()
        .filter(|command| !matches!(command, StoreCommand::Watch(_)))
        .collect()
}

/// [`three_unpaid`] and [`in_editing`].
fn with_editing() -> Vec<BookingSummary> {
    let mut bookings = three_unpaid();
    bookings.push(in_editing());
    bookings
}

#[rstest]
#[case::unpaid(EARLIER, EARLIER_ID)]
#[case::in_editing(IN_EDITING, EDITING_ID)]
fn a_click_on_a_card_opens_its_booking_whose_way_back_is_the_overview(#[case] card: &str, #[case] id: u128) {
    let (mut harness, _worker) = app(with_editing());
    let centre = cards(&harness)
        .into_iter()
        .find(|(name, _)| name == card)
        .unwrap()
        .1
        .center();

    harness.hover_at(centre);
    harness.run();
    pointer_button(&mut harness, centre, true);
    pointer_button(&mut harness, centre, false);

    let navigation = harness.state().navigation();
    assert_eq!(navigation.page(), Page::Booking(booking_id(id)));
    assert_eq!(navigation.back(), Page::Overview);
}

#[test]
fn the_booking_a_card_opened_leads_back_to_the_overview_by_its_button() {
    let (mut harness, _worker) = app(three_unpaid());
    let centre = cards(&harness)[1].1.center();
    harness.hover_at(centre);
    harness.run();
    pointer_button(&mut harness, centre, true);
    pointer_button(&mut harness, centre, false);
    harness.run();
    assert_eq!(
        harness.state().navigation().page(),
        Page::Booking(booking_id(EARLIER_ID)),
        "setup"
    );

    harness
        .get_by_role_and_label(Role::Button, "Zurück zur Übersicht")
        .click();
    harness.run();

    assert_eq!(harness.state().navigation().page(), Page::Overview);
    assert!(has(&harness, "Zu erledigen"), "the panel is back");
}

#[rstest]
#[case::unpaid(EARLIER, EARLIER_ID)]
#[case::in_editing(IN_EDITING, EDITING_ID)]
fn enter_on_a_focused_card_opens_its_booking_and_held_presses_nothing_there(#[case] card: &str, #[case] id: u128) {
    let (mut harness, worker) = app(with_editing());
    harness.get_by_role_and_label(Role::Button, card).focus();
    harness.run();

    key_down(&mut harness, Key::Enter, false);

    let navigation = harness.state().navigation();
    assert_eq!(navigation.page(), Page::Booking(booking_id(id)));
    assert_eq!(navigation.back(), Page::Overview);
    for _ in 0..3 {
        key_down(&mut harness, Key::Enter, true);
    }
    assert_eq!(harness.state().navigation().page(), Page::Booking(booking_id(id)));
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
    assert_eq!(sent(&worker), []);
}

/// The buttons right of the sidebar with their ids, by name.
fn page_buttons(harness: &Harness<'static, OH3App>) -> Vec<(String, String)> {
    let mut found: Vec<_> = harness
        .query_all_by_role(Role::Button)
        .filter(|node| node.rect().center().x > SIDEBAR_WIDTH)
        .map(|node| {
            (
                node.accesskit_node().label().unwrap_or_default(),
                format!("{:?}", node.accesskit_node().id()),
            )
        })
        .collect();
    found.sort();
    found
}

#[test]
fn the_frame_a_card_opens_the_booking_in_shows_its_page_without_the_panel_as_the_next() {
    // 1200 × 800: beside the panel the booking's page would be narrower than 823 pt and put its actions into the row of
    // the way back.
    let (mut harness, _worker) = app(three_unpaid());
    harness.get_by_role_and_label(Role::Button, EARLIER).focus();
    harness.run();
    key_down(&mut harness, Key::Enter, false);
    assert_eq!(
        harness.state().navigation().page(),
        Page::Booking(booking_id(EARLIER_ID)),
        "setup"
    );
    let opened = page_buttons(&harness);

    harness.step();

    assert_eq!(opened.len(), 8, "{opened:?}");
    assert_eq!(page_buttons(&harness), opened);
}

#[test]
fn the_booking_page_keeps_its_widget_ids_from_a_frame_beside_the_panel_to_the_next() {
    let (mut harness, _worker) = app(three_unpaid());
    // Wide enough that the booking's page has its actions beside its title also beside the panel (823 pt and more).
    harness.set_size(vec2(1500.0, SIZE.y));
    // egui declines a discard when the frame has had its passes (another widget asked for one): the frame shows the
    // booking's page beside the panel.
    harness
        .ctx
        .options_mut(|options| options.max_passes = 1.try_into().unwrap());
    harness.get_by_role_and_label(Role::Button, EARLIER).focus();
    harness.run();
    key_down(&mut harness, Key::Enter, false);
    assert_eq!(
        harness.state().navigation().page(),
        Page::Booking(booking_id(EARLIER_ID)),
        "setup"
    );
    let opened = page_buttons(&harness);

    harness.step();

    let next = page_buttons(&harness);
    // The panel's buttons of the first frame are gone.
    let kept: Vec<_> = opened
        .into_iter()
        .filter(|(name, _)| next.iter().any(|(other, _)| other == name))
        .collect();
    assert_eq!(next.len(), 8, "{next:?}");
    assert_eq!(next, kept);
}

#[test]
fn the_focus_stays_with_its_booking_when_the_card_before_it_goes() {
    let (mut harness, worker) = app(three_unpaid());
    harness.get_by_role_and_label(Role::Button, EARLIER).focus();
    harness.run();

    let mut bookings = three_unpaid();
    bookings.retain(|summary| summary.booking.id != booking_id(3));
    worker.emit(StoreEvent::Bookings(bookings));
    harness.run();

    assert_eq!(card_names(&harness), [EARLIER, LATER]);
    assert_eq!(focused_name(&harness).as_deref(), Some(EARLIER));
}
