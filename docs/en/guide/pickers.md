# Date and Color Pickers

Two optional crates add pickers. Both follow the parts, skin and look pattern of the other components (see [Custom looks](custom-looks.md)), and get Vitral's own look with the default `vitral-look` feature:

```toml
vitral = { version = "0.0.6", features = ["date-picker", "color-picker"] }
```

| Feature | Crate | Re-exported as |
| --- | --- | --- |
| `date-picker` | `vitral-date-picker` | `vitral::date_picker` |
| `color-picker` | `vitral-color-picker` | `vitral::color_picker` |

## Dates

`Date` is a calendar day, with no time or time zone, and its own arithmetic: `add_days`, `add_months`, `add_years`, `weekday`, `days_until`, `first_of_month` and more. It prints and parses as ISO 8601 (`2024-02-09`). `Date::today_utc()` gives today's date in UTC; an application that knows the user's time zone passes its own today.

### Labels

Vitral ships no words, so `DateLabels` carries the month names, the short weekday names (Monday first) and the button names, in the application's language. It can also change how dates are written and read in the field, how a day is spoken and the month title:

```rust
use vitral::date_picker::{Date, DateLabels};

let labels = DateLabels::new(MONTHS, ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"])
    .previous_month("Previous month")
    .next_month("Next month")
    .open_calendar("Choose a date")
    .format(|date| format!("{:02}/{:02}/{}", date.day(), date.month(), date.year()))
    .parse(parse_day_month_year)
    .spoken(|date| format!("{} {}", date.day(), MONTHS[usize::from(date.month()) - 1]));
```

### Calendar

`calendar(selected, labels)` shows a month as a grid of six weeks:

```rust
use vitral::date_picker::{Weekday, calendar};

let day = signal(None::<Date>);
calendar(day, labels)
    .min(Date::new(2024, 1, 1))
    .max(Date::new(2024, 12, 31))
    .disable(|date| date.weekday() == Weekday::Sunday)
    .first_weekday(Weekday::Sunday)
    .today(Date::today_utc())
    .accessible_label("Arrival")
```

The keyboard follows the APG date grid pattern:

| Keys | Move |
| --- | --- |
| Arrows | A day or a week |
| Home / End | Start or end of the week |
| Page Up / Page Down | A month |
| Shift+Page Up / Shift+Page Down | A year |
| Enter / Space | Choose the day |

Moves skip disabled days and stop at the limits. The grid has `Grid` and `GridCell` semantics: each day is spoken in full and marked when selected, disabled or today.

### Date field

`date_field(value, labels)` is a text field for a date, with a button that opens the calendar in a popover. Typed text is read with the labels' `parse` when the user presses Enter or leaves the field. Text it cannot read, or a date outside the limits, marks the field invalid and leaves the value unchanged. It takes the same `min`, `max`, `disable`, `first_weekday` and `today` options as the calendar, plus `placeholder`.

## Colors

`color_picker(value, labels)` edits a `Color` with:

- an area of saturation and brightness;
- strips of hue and, optionally, of opacity;
- a hexadecimal field and red, green and blue fields;
- the application's swatches.

`color_button(value, labels)` shows the color and its hex code, and opens the picker in a popover.

```rust
use vitral::color_picker::{ColorLabels, Swatch, color_button};

let tag = signal(Color::from_hex("#2463d9").unwrap());
color_button(tag, ColorLabels {
    area: "Saturation and brightness".into(),
    hue: "Hue".into(),
    alpha: "Opacity".into(),
    hex: "Hex".into(),
    red: "Red".into(),
    green: "Green".into(),
    blue: "Blue".into(),
    ..ColorLabels::default()
})
.alpha(false)
.swatches(vec![Swatch::new(teal, "Teal"), Swatch::new(orange, "Orange")])
.accessible_label("Tag color")
```

- **Keyboard:** in the area, the arrows change saturation and brightness by 1%, or 10% with Shift, and Page Up and Page Down change brightness by 10%. The strips are sliders. Every part has a name from the labels, and the area announces its values through `ColorLabels::area_value`.
- **Hue:** the picker keeps its hue while the color is gray or black, so the area does not jump while dragging through them.
- **Conversions:** `Hsv`, `Hsl`, `to_hex`, `parse_hex`, `to_rgba8` and `same_rgba8` are public, for applications that show colors their own way.

## Example

```sh
cargo run -p vitral --example booking_form --features date-picker,color-picker
```

A room booking form: an availability calendar with booked days disabled, check-in and check-out fields that can be typed or picked, and a color button to tag the booking.
