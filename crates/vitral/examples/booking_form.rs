//! A room booking form: an availability calendar with booked days disabled, check-in and
//! check-out fields that can be typed or picked, and a color to tag the booking in the
//! schedule. The application supplies every word, including the month and day names.
//!
//! Run with `cargo run -p vitral --example booking_form --features date-picker,color-picker`.

use vitral::{
    color_picker::{ColorLabels, Swatch, color_button},
    date_picker::{Date, DateLabels, Weekday, calendar, date_field},
    prelude::*,
    view::{Live, Role, Semantics},
};

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Book a room").size(820.0, 760.0),
            booking_form,
        )
        .run()
}

const MONTHS: [&str; 12] = [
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
];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn date_labels() -> DateLabels {
    DateLabels::new(MONTHS, ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"])
        .previous_month("Previous month")
        .next_month("Next month")
        .open_calendar("Choose a date")
        .spoken(|date| {
            format!(
                "{}, {} {}",
                DAYS[date.weekday().index()],
                date.day(),
                MONTHS[usize::from(date.month()) - 1]
            )
        })
}

fn color_labels() -> ColorLabels {
    ColorLabels {
        area: "Saturation and brightness".into(),
        hue: "Hue".into(),
        alpha: "Opacity".into(),
        hex: "Hex".into(),
        red: "Red".into(),
        green: "Green".into(),
        blue: "Blue".into(),
        ..ColorLabels::default()
    }
}

/// Days already booked: made up from the day of the month.
fn booked(date: Date) -> bool {
    matches!(date.day() % 9, 3 | 4) || date.weekday() == Weekday::Monday && date.day() < 8
}

pub fn booking_form() -> impl View {
    let today = Date::today_utc();
    let check_in = signal(None::<Date>);
    let check_out = signal(None::<Date>);
    let tag = signal(Color::from_hex("#2463d9").unwrap());
    let theme = use_theme();

    // Picking on the big calendar sets the check-in, and the check-out a night later.
    let picked = signal(None::<Date>);
    effect(move || {
        if let Some(day) = picked.get() {
            check_in.set(Some(day));
            if check_out.get_untracked().is_none_or(|out| out <= day) {
                check_out.set(day.add_days(1));
            }
        }
    });

    let summary = move || match (check_in.get(), check_out.get()) {
        (Some(arrive), Some(leave)) if leave > arrive => {
            let nights = arrive.days_until(leave);
            format!(
                "{nights} night{} from {arrive} to {leave}",
                if nights == 1 { "" } else { "s" }
            )
        }
        (Some(_), Some(_)) => "Check-out must come after check-in".to_owned(),
        _ => "Choose your dates".to_owned(),
    };

    row((
        column((
            text("Availability").bold(),
            calendar(picked, date_labels())
                .today(today)
                .min(today)
                .max(today.add_months(6).unwrap_or(today))
                .disable(booked)
                .accessible_label("Availability"),
            text("Booked days cannot be chosen.")
                .font_size(12.0)
                .color(move || theme.get().colors.muted_text),
        ))
        .gap(12.0)
        .width(320.0),
        column((
            text("Your stay").font_size(20.0).bold(),
            text("Check-in"),
            date_field(check_in, date_labels())
                .accessible_label("Check-in")
                .placeholder("YYYY-MM-DD")
                .today(today)
                .min(today)
                .disable(booked),
            text("Check-out"),
            date_field(check_out, date_labels())
                .accessible_label("Check-out")
                .placeholder("YYYY-MM-DD")
                .today(today)
                .min(today.add_days(1).unwrap_or(today)),
            text("Tag color in the schedule"),
            color_button(tag, color_labels())
                .alpha(false)
                .accessible_label("Tag color")
                .swatches(vec![
                    Swatch::new(Color::from_hex("#2463d9").unwrap(), "Blue"),
                    Swatch::new(Color::from_hex("#0f7f7a").unwrap(), "Teal"),
                    Swatch::new(Color::from_hex("#c4530d").unwrap(), "Orange"),
                    Swatch::new(Color::from_hex("#c2306b").unwrap(), "Pink"),
                ]),
            text(summary).semantics(Semantics::new(Role::Status).live(Live::Polite)),
            button("Book").on_click(move || {
                if let (Some(arrive), Some(leave)) = (check_in.get(), check_out.get()) {
                    println!("Booked {arrive} to {leave}, tagged {:?}", tag.get());
                }
            }),
        ))
        .gap(8.0)
        .grow(1.0),
    ))
    .gap(32.0)
    .padding(24.0)
    .grow(1.0)
}
