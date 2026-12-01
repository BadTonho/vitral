# Components

`vitral-widgets` has the basic components, re-exported by `vitral` and its prelude. Each has full keyboard and screen reader support, and Vitral's own look in the Neutral, Balanced and Glass variants, following the window's theme. [Their looks can be replaced](custom-looks.md) without changing how they behave.

```rust
use vitral::prelude::*;

let news = signal(false);
let name = signal(String::new());
column((
    text_field(name).accessible_label("Name"),
    checkbox(news, "Send me news"),
    button("Save").emphasis(Emphasis::Primary).on_click(move || save()),
))
```

## What they share

- **Values** are bound with a `Signal`, or with `Binding::new(get, set)` for a part of a larger value, such as a field of a settings struct.
- **`on_change`** runs only for changes the user makes, with pointer, keyboard or assistive technology, never for the application's own writes. Callbacks run last, so they may remove the component.
- **Names:** a component with text content is named by it. Otherwise give `.accessible_label(...)`, or `.labelled_by(element_ref)` pointing at a visible label. `.accessible_description(...)` adds more, such as why a field is invalid. The framework has no words of its own: names are the application's, in the user's language.
- **Settings:** `.disabled(prop)`, `.hidden(prop)`, `.focus(handle)`, `.width`, `.height`, `.min_width`, `.max_width`, `.grow`, `.shrink`, `.margin`, `.align_self`, and `.map(...)` to change the built element.

## Button

`button(content)` with `.on_click(...)` and `.emphasis(Emphasis::{Normal, Primary, Danger, Subtle})`. Space activates it on release, which can be cancelled with Escape or by moving focus away; Enter activates it at once.

## Check box, switch and radio buttons

```rust
checkbox(accepted, "I accept").mixed(move || some_selected.get())
switch(wifi, "Wi-Fi")
radio_group(column((
    radio(plan, Plan::Free, "Free"),
    radio(plan, Plan::Pro, "Pro"),
)))
.accessible_label("Plan")
```

Space or a click toggles. Enter is left to what is around, such as a form that submits. A radio group is one Tab stop; the arrow keys move and select, skipping disabled buttons. Radio buttons share the value they are bound to, so they can also come from a `for_each`. Use an `Option` as the value when none may be selected.

## Slider

```rust
slider(volume)
    .range(0.0..=100.0)
    .step(5.0)
    .accessible_label("Volume")
    .value_text(|value| format!("{value} %"))
    .on_commit(|value| apply(value))
```

Drag the thumb or press the track; the pointer is followed even outside the window. Arrows step, PageUp and PageDown take larger steps (`.page_step`), Home and End go to the ends. `.orientation(Orientation::Vertical)` grows upward. `on_change` runs while dragging, `on_commit` when a change is finished.

## Progress bar

`progress_bar(move || done.get())` takes `Option<f64>`: `None` means the amount is unknown, shown as an even pattern along the whole bar, which does not move. `.range(...)` sets the scale, 0 to 1 by default.

## Text field

```rust
text_field(email)
    .accessible_label("Email")
    .placeholder("name@example.com")
    .max_length(254)
    .invalid(move || problem.get())
    .on_submit(|text| send(text))
```

`.filter(...)` changes what the user types or pastes, `.password(prop)` hides it, `.read_only(prop)` keeps it from changing, `.multiline()` takes several lines, and `.leading(view)` and `.trailing(view)` add content in the frame. Filters and limits apply to what the user enters, including input methods and assistive technology, never to what the application sets. See [text editing](text-editing.md).

## Number field

```rust
number_field(price)               // Signal<f64>, <i32>, <Option<u8>>, ...
    .range(0.0..=10_000.0)
    .step(0.5)
    .format(NumberFormat::new().decimal_separator(',').precision(2))
    .accessible_label("Price")
```

What is typed becomes the value on Enter or when leaving the field, limited to the range and rounded to the format's precision. Escape, or text that is not a number, gives the old value back. Up and Down step, PageUp and PageDown take larger steps, from what is typed. Empty is a value only for `Option` types. `NumberFormat` takes the separators of the user's language, or functions of your own with `.custom(write, read)`.

## Select

```rust
select(country, move || {
    countries.with(|list| list.iter().map(|c| SelectOption::new(Some(c.code), &c.name)).collect())
})
.placeholder("Choose a country")
.accessible_label("Country")
```

Space, Enter, the arrows or a click open the list over the interface, below the select or above it when there is more room there. In it, arrows, Home, End and typing move; Enter, Space or a click choose; Escape, Tab or a press outside close it without choosing. While closed, typing chooses. `SelectOption::disabled`, `.option_view(...)` and `.on_change(...)` customize it. The list is not virtualized yet, so very long lists are slow to open.

## Image

```rust
let bitmap = Bitmap::from_rgba8(width, height, pixels)?;
image(bitmap).fit(Fit::Cover).corner_radius(8.0).accessible_label("The cover")
```

The application decodes files with the library it chooses and passes RGBA pixels with straight alpha. `.pixel_density(2.0)` is for images made for scaled screens. Name an image after what it shows, or mark it `.decorative()`. Reading image files and SVG comes in stage 5.

## Popovers, menus, dialogs and toasts

See [their guide](menus-and-dialogs.md).

## Testing

`TestHarness` finds components as screen readers do:

```rust
ui.click_role(Role::Button, "Save");
ui.focus_role(Role::Slider, "Volume");
ui.press("End");
assert_eq!(ui.get_by_role(Role::CheckBox, "News").data.toggled, Some(Toggled::On));
ui.assert_accessible();   // every control and image has a name
```
