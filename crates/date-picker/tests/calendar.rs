//! Calendars and date fields as people use them: with the mouse, the keyboard and screen
//! readers.

use vitral_date_picker::{Date, DateLabels, Weekday, calendar, date_field};
use vitral_reactive::signal;
use vitral_testing::TestHarness;
use vitral_view::{Role, column};

fn labels() -> DateLabels {
    DateLabels::new(
        [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
    )
    .previous_month("Previous month")
    .next_month("Next month")
    .open_calendar("Choose a date")
}

fn date(year: i32, month: u8, day: u8) -> Date {
    Date::new(year, month, day).unwrap()
}

fn focused_name(ui: &mut TestHarness) -> String {
    ui.semantics()
        .focused()
        .map(|node| node.name.clone())
        .unwrap_or_default()
}

#[test]
fn shows_the_month_of_the_chosen_date_as_a_grid() {
    let chosen = signal(Some(date(2024, 2, 9)));
    let mut ui = TestHarness::new(400.0, 400.0, move || calendar(chosen, labels()));
    assert!(ui.has_text("February 2024"));
    let grid = ui.get_by_role(Role::Grid, "February 2024");
    assert!(!grid.disabled);
    let days = ui.all_by_role(Role::GridCell);
    assert_eq!(days.len(), 42);
    // February 2024 starts on a Thursday: the grid starts on Monday 29 January.
    assert_eq!(days[0].name, "29 January 2024");
    assert_eq!(days[3].name, "1 February 2024");
    let ninth = ui.get_by_role(Role::GridCell, "9 February 2024");
    assert!(ninth.data.selected.unwrap_or(false));
    ui.assert_accessible();
}

#[test]
fn clicking_a_day_chooses_it() {
    let chosen = signal(None::<Date>);
    let changes = signal(0);
    let mut ui = TestHarness::new(400.0, 400.0, move || {
        calendar(chosen, labels())
            .today(date(2024, 2, 9))
            .on_change(move |_| changes.update(|count| *count += 1))
    });
    ui.click_role(Role::GridCell, "14 February 2024");
    assert_eq!(chosen.get(), Some(date(2024, 2, 14)));
    assert_eq!(changes.get(), 1);
}

#[test]
fn the_keyboard_moves_through_days_months_and_years() {
    let chosen = signal(Some(date(2024, 1, 31)));
    let mut ui = TestHarness::new(400.0, 400.0, move || calendar(chosen, labels()));
    ui.tab();
    // Tab lands on the chosen day, past the month buttons.
    while focused_name(&mut ui) != "31 January 2024" {
        ui.tab();
    }
    ui.press("ArrowRight");
    assert_eq!(focused_name(&mut ui), "1 February 2024");
    assert!(ui.has_text("February 2024"));
    ui.press("ArrowDown");
    assert_eq!(focused_name(&mut ui), "8 February 2024");
    ui.press("Home");
    assert_eq!(focused_name(&mut ui), "5 February 2024");
    ui.press("End");
    assert_eq!(focused_name(&mut ui), "11 February 2024");
    ui.press("PageDown");
    assert_eq!(focused_name(&mut ui), "11 March 2024");
    ui.press("Shift+PageUp");
    assert_eq!(focused_name(&mut ui), "11 March 2023");
    // Moving does not choose; Enter does.
    assert_eq!(chosen.get(), Some(date(2024, 1, 31)));
    ui.press("Enter");
    assert_eq!(chosen.get(), Some(date(2023, 3, 11)));
}

#[test]
fn limits_and_disabled_days_cannot_be_chosen() {
    let chosen = signal(Some(date(2024, 2, 9)));
    let mut ui = TestHarness::new(400.0, 400.0, move || {
        calendar(chosen, labels())
            .min(date(2024, 2, 5))
            .max(date(2024, 2, 20))
            .disable(|date| date.weekday() == Weekday::Saturday)
    });
    let saturday = ui.get_by_role(Role::GridCell, "10 February 2024");
    assert!(saturday.disabled);
    assert!(ui.get_by_role(Role::GridCell, "4 February 2024").disabled);
    assert!(ui.get_by_role(Role::Button, "Previous month").disabled);
    assert!(ui.get_by_role(Role::Button, "Next month").disabled);
    ui.focus_role(Role::GridCell, "9 February 2024");
    ui.press("ArrowRight");
    assert_eq!(focused_name(&mut ui), "11 February 2024", "skips Saturday");
    ui.press("PageDown");
    assert_eq!(
        focused_name(&mut ui),
        "20 February 2024",
        "stops at the maximum"
    );
    ui.press("Shift+PageUp");
    assert_eq!(
        focused_name(&mut ui),
        "5 February 2024",
        "stops at the minimum"
    );
}

#[test]
fn month_buttons_and_the_first_weekday() {
    let chosen = signal(Some(date(2024, 2, 9)));
    let mut ui = TestHarness::new(400.0, 400.0, move || {
        calendar(chosen, labels()).first_weekday(Weekday::Sunday)
    });
    let days = ui.all_by_role(Role::GridCell);
    assert_eq!(days[0].name, "28 January 2024");
    let headers: Vec<String> = ui.texts().into_iter().map(|info| info.text).collect();
    let sunday = headers.iter().position(|text| text == "Su").unwrap();
    let monday = headers.iter().position(|text| text == "Mo").unwrap();
    assert!(sunday < monday);
    ui.click_role(Role::Button, "Next month");
    assert!(ui.has_text("March 2024"));
    ui.click_role(Role::Button, "Previous month");
    ui.click_role(Role::Button, "Previous month");
    assert!(ui.has_text("January 2024"));
    // Browsing months does not choose.
    assert_eq!(chosen.get(), Some(date(2024, 2, 9)));
}

#[test]
fn a_date_field_reads_typed_dates_and_opens_a_calendar() {
    let due = signal(None::<Date>);
    let mut ui = TestHarness::new(500.0, 500.0, move || {
        column((date_field(due, labels())
            .accessible_label("Due date")
            .today(date(2024, 2, 9)),))
    });
    ui.focus_role(Role::TextInput, "Due date");
    ui.type_text("2024-3-5");
    ui.press("Enter");
    assert_eq!(due.get(), Some(date(2024, 3, 5)));
    assert_eq!(ui.focused_text(), "2024-03-05");

    // Text that is not a date marks the field invalid and keeps the value.
    ui.press("Mod+A");
    ui.type_text("soon");
    ui.press("Enter");
    assert_eq!(due.get(), Some(date(2024, 3, 5)));
    assert!(ui.get_by_role(Role::TextInput, "Due date").data.invalid);

    // The calendar opens on the value, with focus on its day.
    ui.click_role(Role::Button, "Choose a date");
    assert!(ui.has_text("March 2024"));
    assert_eq!(focused_name(&mut ui), "5 March 2024");
    ui.press("ArrowRight");
    ui.press("Enter");
    assert_eq!(due.get(), Some(date(2024, 3, 6)));
    assert!(!ui.has_text("March 2024"), "choosing closes the calendar");
    assert!(ui.has_text("2024-03-06"));
    assert_eq!(
        focused_name(&mut ui),
        "Choose a date",
        "focus goes back to the button"
    );
}

#[test]
fn the_value_follows_the_application() {
    let due = signal(Some(date(2024, 2, 9)));
    let mut ui = TestHarness::new(500.0, 500.0, move || {
        date_field(due, labels()).accessible_label("Due date")
    });
    ui.focus_role(Role::TextInput, "Due date");
    assert_eq!(ui.focused_text(), "2024-02-09");
    due.set(None);
    assert_eq!(ui.focused_text(), "");
    due.set(Some(date(2025, 12, 25)));
    assert_eq!(ui.focused_text(), "2025-12-25");
    // Emptying the field clears the value when the user leaves it.
    ui.press("Mod+A");
    ui.press("Backspace");
    ui.tab();
    assert_eq!(due.get(), None);
}
