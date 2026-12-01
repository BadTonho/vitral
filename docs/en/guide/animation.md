# Animation

## Transitions

`.transition(...)` makes an element move to new values instead of jumping: background, border, corner radius, shadow, outline, text color, opacity and offset.

```rust
let theme = use_theme();
let hovered = Interaction::new();
card()
    .interaction(hovered)
    .transition(move || {
        let motion = theme.get().motion;
        Some(Transition::eased(motion.fast, motion.standard))
    })
    .offset(move || Point::new(0.0, if hovered.is_hovered() { -4.0 } else { 0.0 }))
```

Take durations and curves from the theme's `motion`, which is zero when the user asks for less motion. A fixed `.transition(Transition::spring(Spring::BOUNCY))` also works, and is skipped with reduced motion too.

`.opacity(...)` fades an element and everything in it; each shape fades on its own. `.offset(...)` moves only what is drawn, not where the element is for layout or input.

## Animated values

For anything else, such as a number counting up or a chart growing:

```rust
let shown = animated(
    move || total.get(),
    || Transition::eased(Duration::from_millis(300), Easing::LINEAR),
);
text(move || format!("{:.0}", shown.get()))
```

Numbers, points, colors, corners, borders and shadows can be animated; implement `Interpolate` for your own types. An animated value with a fixed duration is also skipped with reduced motion.

## Timers

`use_timers().after(delay, callback)` runs code later on the interface's thread. It returns a handle to cancel it. The callback must check that what it uses still exists, or be cancelled with `on_cleanup`.

## Layers

Vitral's popovers, menus, dialogs and toasts fade in and out. Change that with `Look::with_layer_motion`; the unstyled look shows them at once. Overlays of your own take `Overlay::motion`.

## Testing

`TestHarness::advance_time` moves the clock; the next layout or `scene()` advances what moves. Set `reduce_motion` in the harness preferences to test behavior without waiting for animations.
