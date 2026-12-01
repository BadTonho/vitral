# Animation

Nothing in Vitral moves on a thread of its own. Everything that changes over time advances when a frame is drawn, from the tree's `Clock`, which tests move by hand.

## `vitral-animation`

The pure part, with no clock or window:

- `Interpolate` mixes numbers, points, colors, corners, borders, shadows and outlines. Colors are mixed premultiplied by alpha, so fading to transparent keeps the hue, and stay in range when a spring overshoots. A missing shadow or outline fades in from, or out to, a transparent copy of the other.
- `Transition` is how a change moves: a duration along an `Easing` curve, or a `Spring`. Springs are solved exactly rather than integrated step by step, so the result does not depend on the frame rate. Their duration is the time until they stay within a thousandth of the target, never more than ten seconds.
- `Tween<T>` is one value on its way. Retargeting starts from the current value, so nothing jumps. It does not carry the speed over.

## In the tree

Three things move:

- **Element properties.** With `Element::transition`, a new background, border, corner radius, shadow, outline, text color, opacity or offset becomes a track from the value shown to the new one. The first value is set at once. A text color that is inherited has nothing to move from and changes at once.
- **Values.** `animated(source, transition)` is a signal that follows `source`. It stops with the scope that made it.
- **Timers.** `use_timers().after(delay, callback)` runs once when a frame finds it due. Toasts expire this way.

`ViewTree::layout` and `ViewTree::frame` first advance all three. Timers and animated values run application code, so they run with the tree released. `needs_frame` is true while something moves or a timer is due, and `next_deadline` covers the next timer and, while something moves, the next frame, so the event loop sleeps otherwise. A window with nothing to show, such as a minimized one, is not woken.

With reduced motion (a theme whose normal duration is zero, which `Theme::from_preferences` gives when the system asks), changes happen at once and tracks already running finish. Timers still run.

## Overlays leaving

An overlay with `Overlay::motion` fades and slides as it opens and closes. When it closes, it leaves the list of open overlays at once: it takes no input or focus, is not described to assistive technologies, and focus has already gone back. It stays drawn until its tracks finish, then its elements and their effects are removed. Opening it again, or removing its owner, removes it immediately.

## Opacity and offset

`Element::opacity` multiplies the opacity of each primitive drawn inside the element. It is not group compositing: where shapes overlap, what is below shows through what is above. `Element::offset` moves only the drawing; layout and input stay where the element is.
