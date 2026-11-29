# Reactivity

`vitral-reactive` keeps the interface in sync with the application's state without re-running view functions or comparing trees.

## Signals, effects and memos

- `signal(value)` stores a value and returns a `Signal<T>`, a small `Copy` handle that closures can capture freely. `get` and `with` read it; `set` and `update` change it.
- `effect(body)` runs `body` now and again whenever a signal it read changes. Dependencies are recorded on every run, so an effect that stops reading a signal stops depending on it.
- `memo(f)` caches a computed value. Effects that read a memo only run again when the computed value actually changes, not on every change of its inputs.
- `batch(f)` holds back effects while `f` changes several signals, then runs each affected effect once.
- `untrack(f)` and `get_untracked` read without creating a dependency.

## Scopes

Every signal and effect belongs to the scope that was running when it was created. Disposing a scope stops its effects, runs its `on_cleanup` callbacks and removes its signals, including those of nested scopes. Each element gets its own scope, and a `ViewTree` disposes its root scope when dropped, so closing a window stops everything it created.

An effect also owns what it creates while running: before each new run, the effects and signals it created in the previous run are disposed. Nested effects therefore never pile up.

## Context

`provide_context(value)` makes a value available to everything created inside the running scope; `use_context::<T>()` finds the nearest one, looking through the scopes around the running one. A value provided again in the same scope replaces the earlier one, and one provided in a nested scope shadows it there. The tree provides the theme, the system preferences and the clipboard this way, which is what `use_theme`, `use_system_preferences` and `use_clipboard` read. Context is found while building, so read it in the view function and move what it returns into event handlers.

`current_scope()` returns the running scope, to run code later with the same owner and context.

## How the view uses it

```rust
text(move || format!("Clicks: {}", count.get()))
```

Layout, text style, cursor, outline and semantic properties are reactive too.

The view function runs once. A property given as a closure becomes an effect that computes the value and stores it in that one element. Changing `count` re-runs only that effect, which updates the text, marks the element for a new measurement and asks for one redraw. Nothing else is rebuilt.

`dynamic` and `for_each` are effects that change an element's children. Each child they build gets its own scope, owned by the element rather than by the effect, so it survives the effect running again: `for_each` keeps a row's scope while its key stays and disposes it, with everything the row created, when the row is removed.

## Rules that keep it predictable

- **Effects never trigger themselves.** Changing, inside an effect, a signal the same effect reads does not schedule another run.
- **Changes made by other effects are not lost.** If another effect changes a signal while an effect runs, that effect runs again right after the current run ends.
- **Loops are stopped and reported.** Effects that keep triggering each other are stopped after 10,000 runs in one change. The error goes to the hook set with `set_error_hook` (the platform forwards it to `App::on_error`); without a hook it panics, since it is a bug.
- **A panicking effect does not corrupt the runtime.** Tracking state is restored when an effect body unwinds.
- **One runtime per thread.** Handles are not `Send`: interface state lives on the thread that runs the event loop.
