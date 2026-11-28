use std::{cell::RefCell, rc::Rc};
use vitral_reactive::{
    ReactiveError, Scope, batch, effect, memo, on_cleanup, set_change_hook, set_error_hook, signal,
    untrack,
};

type Log<T> = Rc<RefCell<Vec<T>>>;

/// A shared log that effects push into, so tests can see when and how often they ran. Returns
/// two handles: one to read in the test, one to move into the effect.
fn log<T: 'static>() -> (Log<T>, Log<T>) {
    let log = Rc::new(RefCell::new(Vec::new()));
    (log.clone(), log)
}

#[test]
fn signals_read_write_and_update() {
    let name = signal(String::from("Ada"));
    assert_eq!(name.get(), "Ada");
    name.set(String::from("Grace"));
    name.update(|value| value.push('!'));
    assert_eq!(name.with(|value| value.len()), 6);
    assert_eq!(name.get_untracked(), "Grace!");
    assert_eq!(name, name);
}

#[test]
fn effects_run_on_change_and_ignore_unrelated_signals() {
    let watched = signal(1);
    let other = signal(10);
    let (seen, writer) = log();
    effect(move || writer.borrow_mut().push(watched.get()));
    watched.set(2);
    other.set(11);
    watched.update(|value| *value += 1);
    assert_eq!(*seen.borrow(), [1, 2, 3]);
}

#[test]
fn effects_track_only_what_the_last_run_read() {
    let use_first = signal(true);
    let first = signal("a");
    let second = signal("b");
    let (seen, writer) = log();
    effect(move || {
        let value = if use_first.get() {
            first.get()
        } else {
            second.get()
        };
        writer.borrow_mut().push(value);
    });
    use_first.set(false);
    // `first` is no longer read, so changing it does not run the effect.
    first.set("x");
    second.set("c");
    assert_eq!(*seen.borrow(), ["a", "b", "c"]);
}

#[test]
fn untracked_reads_do_not_subscribe() {
    let tracked = signal(0);
    let quiet = signal(0);
    let (seen, writer) = log();
    effect(move || {
        let value = tracked.get() + untrack(|| quiet.get()) + quiet.get_untracked();
        writer.borrow_mut().push(value);
    });
    quiet.set(5);
    tracked.set(1);
    assert_eq!(*seen.borrow(), [0, 11]);
}

#[test]
fn memos_only_notify_when_the_value_changes() {
    let count = signal(1);
    let parity = memo(move || count.get() % 2);
    let (seen, writer) = log();
    effect(move || writer.borrow_mut().push(parity.get()));
    count.set(3); // still odd
    count.set(4);
    count.set(6); // still even
    assert_eq!(*seen.borrow(), [1, 0]);
    assert_eq!(parity.with(|value| *value), 0);
}

#[test]
fn batch_runs_each_effect_once_at_the_end() {
    let first = signal(0);
    let second = signal(0);
    let (seen, writer) = log();
    effect(move || writer.borrow_mut().push(first.get() + second.get()));
    let result = batch(|| {
        first.set(1);
        second.set(2);
        first.set(3);
        "done"
    });
    assert_eq!(result, "done");
    assert_eq!(*seen.borrow(), [0, 5]);
}

#[test]
fn disposing_a_scope_stops_its_effects_and_runs_cleanups() {
    let count = signal(0);
    let (seen, writer) = log();
    let (cleaned, cleaner) = log();
    let scope = Scope::new();
    let owned = scope.run(|| {
        effect(move || writer.borrow_mut().push(count.get()));
        on_cleanup(move || cleaner.borrow_mut().push("cleaned"));
        signal("owned by the scope")
    });
    count.set(1);
    assert!(owned.is_alive());
    scope.dispose();
    count.set(2);
    assert_eq!(*seen.borrow(), [0, 1]);
    assert_eq!(*cleaned.borrow(), ["cleaned"]);
    assert!(!owned.is_alive());
    assert!(!scope.is_alive());
}

#[test]
fn nested_effects_are_recreated_on_each_outer_run() {
    let outer = signal(0);
    let inner = signal(0);
    let (seen, writer) = log();
    effect(move || {
        let round = outer.get();
        let writer = writer.clone();
        effect(move || writer.borrow_mut().push((round, inner.get())));
    });
    outer.set(1);
    inner.set(5);
    // Only the inner effect from the latest outer run is still alive.
    assert_eq!(*seen.borrow(), [(0, 0), (1, 0), (1, 5)]);
}

#[test]
fn effect_cleanups_run_before_the_next_run_and_on_dispose() {
    let count = signal(0);
    let (seen, writer) = log();
    let handle = effect(move || {
        let value = count.get();
        let writer = writer.clone();
        on_cleanup(move || writer.borrow_mut().push(value));
    });
    count.set(1);
    assert_eq!(*seen.borrow(), [0]);
    handle.dispose();
    assert_eq!(*seen.borrow(), [0, 1]);
    assert!(!handle.is_alive());
    count.set(2);
    assert_eq!(*seen.borrow(), [0, 1]);
}

#[test]
fn an_effect_changing_its_own_signal_does_not_loop() {
    let count = signal(0);
    let runs = Rc::new(RefCell::new(0));
    let counter = runs.clone();
    effect(move || {
        *counter.borrow_mut() += 1;
        if count.get() < 3 {
            count.update(|value| *value += 1);
        }
    });
    assert_eq!(count.get_untracked(), 1);
    assert_eq!(*runs.borrow(), 1);
}

#[test]
fn effects_feeding_each_other_are_stopped_and_reported() {
    let errors = Rc::new(RefCell::new(Vec::new()));
    let sink = errors.clone();
    set_error_hook(move |error| sink.borrow_mut().push(error));
    let a = signal(0);
    let b = signal(0);
    effect(move || b.set(a.get() + 1));
    effect(move || a.set(b.get() + 1));
    assert_eq!(*errors.borrow(), [ReactiveError::EffectLoop]);
    assert!(!ReactiveError::EffectLoop.to_string().is_empty());
}

#[test]
fn the_change_hook_runs_once_per_change_after_effects() {
    let calls = Rc::new(RefCell::new(0));
    let counter = calls.clone();
    set_change_hook(move || *counter.borrow_mut() += 1);
    let count = signal(0);
    let doubled = signal(0);
    effect(move || doubled.set(count.get() * 2));
    *calls.borrow_mut() = 0;
    count.set(4);
    assert_eq!(*calls.borrow(), 1);
    assert_eq!(doubled.get_untracked(), 8);
    batch(|| {
        count.set(5);
        count.set(6);
    });
    assert_eq!(*calls.borrow(), 2);
}

#[test]
fn a_panicking_effect_leaves_the_runtime_usable() {
    let count = signal(0);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        effect(move || {
            if count.get() == 0 {
                panic!("first run fails");
            }
        });
    }));
    assert!(result.is_err());
    let (seen, writer) = log();
    effect(move || writer.borrow_mut().push(count.get()));
    count.set(1);
    assert_eq!(*seen.borrow(), [0, 1]);
}

#[test]
#[should_panic(expected = "disposed")]
fn reading_a_disposed_signal_panics_with_a_clear_message() {
    let scope = Scope::new();
    let value = scope.run(|| signal(1));
    scope.dispose();
    value.get();
}

#[test]
fn context_is_found_in_nested_scopes_and_effects() {
    use vitral_reactive::{provide_context, use_context};
    let outer = Scope::new();
    let (seen, writer) = log();
    outer.run(|| {
        provide_context(String::from("outer"));
        provide_context(7_u32);
        let inner = Scope::new();
        inner.run(|| {
            provide_context(String::from("inner"));
            effect(move || {
                let text: Option<String> = use_context();
                let number: Option<u32> = use_context();
                writer.borrow_mut().push((text, number));
            });
        });
        assert_eq!(use_context::<String>().as_deref(), Some("outer"));
    });
    assert_eq!(*seen.borrow(), [(Some(String::from("inner")), Some(7))]);
    assert_eq!(use_context::<String>(), None);
    outer.dispose();
}

#[test]
fn context_is_replaced_in_the_same_scope_and_gone_after_dispose() {
    use vitral_reactive::{current_scope, provide_context, use_context};
    let scope = Scope::new();
    scope.run(|| {
        provide_context(1_i32);
        provide_context(2_i32);
        assert_eq!(use_context::<i32>(), Some(2));
        assert_eq!(current_scope(), Some(scope));
    });
    // Outside any scope nothing is provided and nothing is found.
    provide_context(3_i32);
    assert_eq!(use_context::<i32>(), None);
    assert_eq!(current_scope(), None);
    scope.dispose();
    assert_eq!(scope.run(use_context::<i32>), None);
}
