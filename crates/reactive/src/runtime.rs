//! The per-thread runtime that connects signals to the effects reading them.
//!
//! The runtime is never borrowed while user code runs: effect bodies, cleanups and hooks
//! are taken out first and called after the borrow ends, so they may freely use signals.

use slotmap::{SlotMap, new_key_type};
use std::{
    any::{Any, TypeId},
    cell::RefCell,
    collections::VecDeque,
    fmt,
    rc::Rc,
};

new_key_type! {
    pub(crate) struct SignalId;
    pub(crate) struct EffectId;
    pub(crate) struct ScopeId;
}

/// How many effect runs one change may cause before the runtime decides effects are
/// triggering each other in a loop.
const MAX_RUNS_PER_FLUSH: usize = 10_000;

pub(crate) type Value = Rc<RefCell<Box<dyn Any>>>;

struct SignalSlot {
    value: Value,
    subscribers: Vec<EffectId>,
}

struct EffectSlot {
    body: Option<Box<dyn FnMut()>>,
    sources: Vec<SignalId>,
    /// Holds everything the effect creates while running; emptied before each new run.
    scope: ScopeId,
}

#[derive(Default)]
struct ScopeSlot {
    parent: Option<ScopeId>,
    signals: Vec<SignalId>,
    effects: Vec<EffectId>,
    children: Vec<ScopeId>,
    cleanups: Vec<Box<dyn FnOnce()>>,
    /// Values provided to this scope and everything created inside it.
    contexts: Vec<(TypeId, Rc<dyn Any>)>,
}

#[derive(Default)]
struct Runtime {
    signals: SlotMap<SignalId, SignalSlot>,
    effects: SlotMap<EffectId, EffectSlot>,
    scopes: SlotMap<ScopeId, ScopeSlot>,
    observer: Option<EffectId>,
    owner: Option<ScopeId>,
    batch_depth: u32,
    /// How many effect bodies are on the call stack. Pending effects only run when this is
    /// zero, so an effect is never started again while its previous run is unfinished.
    running_effects: u32,
    pending: VecDeque<EffectId>,
    flushing: bool,
    changed: bool,
    change_hook: Option<Rc<dyn Fn()>>,
    error_hook: Option<Rc<dyn Fn(ReactiveError)>>,
}

thread_local! {
    static RUNTIME: RefCell<Runtime> = RefCell::new(Runtime::default());
}

fn with_runtime<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RUNTIME.with(|runtime| f(&mut runtime.borrow_mut()))
}

/// A problem the reactive runtime detected in the application's code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReactiveError {
    /// Effects kept changing signals that other effects read, without settling. The pending
    /// runs were dropped.
    EffectLoop,
}

impl fmt::Display for ReactiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReactiveError::EffectLoop => {
                f.write_str("effects kept triggering each other and were stopped")
            }
        }
    }
}

impl std::error::Error for ReactiveError {}

/// Calls `hook` after every change to a signal, once the effects it caused have run. The
/// platform layer uses this to schedule a redraw. Replaces any earlier hook on this thread.
pub fn set_change_hook(hook: impl Fn() + 'static) {
    with_runtime(|runtime| runtime.change_hook = Some(Rc::new(hook)));
}

/// Receives the problems the runtime detects. Without a hook, they panic, since they are
/// bugs in the application. Replaces any earlier hook on this thread.
pub fn set_error_hook(hook: impl Fn(ReactiveError) + 'static) {
    with_runtime(|runtime| runtime.error_hook = Some(Rc::new(hook)));
}

// ---- signals --------------------------------------------------------------------------------

pub(crate) fn create_signal(value: Box<dyn Any>) -> SignalId {
    with_runtime(|runtime| {
        let id = runtime.signals.insert(SignalSlot {
            value: Rc::new(RefCell::new(value)),
            subscribers: Vec::new(),
        });
        if let Some(owner) = runtime.owner
            && let Some(scope) = runtime.scopes.get_mut(owner)
        {
            scope.signals.push(id);
        }
        id
    })
}

/// The value cell of a signal, after recording that the running effect reads it.
pub(crate) fn read_signal(id: SignalId, track: bool) -> Option<Value> {
    with_runtime(|runtime| {
        let value = runtime.signals.get(id)?.value.clone();
        if track && let Some(observer) = runtime.observer {
            let slot = &mut runtime.signals[id];
            if !slot.subscribers.contains(&observer) {
                slot.subscribers.push(observer);
            }
            if let Some(effect) = runtime.effects.get_mut(observer)
                && !effect.sources.contains(&id)
            {
                effect.sources.push(id);
            }
        }
        Some(value)
    })
}

pub(crate) fn signal_exists(id: SignalId) -> bool {
    with_runtime(|runtime| runtime.signals.contains_key(id))
}

/// Schedules the effects reading the signal, and runs them unless a batch is open or an
/// effect is running (it is then run when the outermost effect returns).
///
/// The effect that is changing the signal is not scheduled: an effect never triggers itself.
pub(crate) fn notify(id: SignalId) {
    let flush_now = with_runtime(|runtime| {
        let Some(slot) = runtime.signals.get(id) else {
            return false;
        };
        let subscribers = slot.subscribers.clone();
        for effect in subscribers {
            let schedule = Some(effect) != runtime.observer
                && runtime.effects.contains_key(effect)
                && !runtime.pending.contains(&effect);
            if schedule {
                runtime.pending.push_back(effect);
            }
        }
        runtime.changed = true;
        runtime.is_idle()
    });
    if flush_now {
        flush();
    }
}

/// Runs pending effects if nothing holds them back.
fn flush_if_idle() {
    if with_runtime(|runtime| runtime.is_idle()) {
        flush();
    }
}

// ---- effects --------------------------------------------------------------------------------

/// A handle to an effect, used to stop it early.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Effect(EffectId);

impl Effect {
    /// Stops the effect and disposes everything it created. Its cleanups run.
    pub fn dispose(self) {
        let cleanups = with_runtime(|runtime| runtime.remove_effect(self.0));
        run_all(cleanups);
    }

    /// Whether the effect still exists.
    pub fn is_alive(self) -> bool {
        with_runtime(|runtime| runtime.effects.contains_key(self.0))
    }
}

/// Runs `body` now and again whenever a signal it read changes.
///
/// The effect belongs to the scope that is running, if any. An effect never triggers itself:
/// changing a signal it reads, from inside it, does not schedule another run. Changes made by
/// other effects while it runs schedule it again, after the run ends.
pub fn effect(body: impl FnMut() + 'static) -> Effect {
    let id = with_runtime(|runtime| {
        let scope = runtime.scopes.insert(ScopeSlot {
            parent: runtime.owner,
            ..ScopeSlot::default()
        });
        if let Some(owner) = runtime.owner
            && let Some(parent) = runtime.scopes.get_mut(owner)
        {
            parent.children.push(scope);
        }
        let id = runtime.effects.insert(EffectSlot {
            body: Some(Box::new(body)),
            sources: Vec::new(),
            scope,
        });
        if let Some(owner) = runtime.owner
            && let Some(parent) = runtime.scopes.get_mut(owner)
        {
            parent.effects.push(id);
        }
        id
    });
    run_effect(id);
    flush_if_idle();
    Effect(id)
}

/// Restores the runtime's tracking state even if an effect body panics.
struct RunGuard {
    effect: EffectId,
    previous_observer: Option<EffectId>,
    previous_owner: Option<ScopeId>,
    body: Option<Box<dyn FnMut()>>,
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        let body = self.body.take();
        with_runtime(|runtime| {
            runtime.observer = self.previous_observer;
            runtime.owner = self.previous_owner;
            runtime.running_effects -= 1;
            if let Some(effect) = runtime.effects.get_mut(self.effect)
                && effect.body.is_none()
            {
                effect.body = body;
            }
        });
    }
}

fn run_effect(id: EffectId) {
    let prepared = with_runtime(|runtime| {
        let effect = runtime.effects.get_mut(id)?;
        let body = effect.body.take()?;
        let scope = effect.scope;
        let sources = std::mem::take(&mut effect.sources);
        for source in sources {
            if let Some(signal) = runtime.signals.get_mut(source) {
                signal.subscribers.retain(|subscriber| *subscriber != id);
            }
        }
        let cleanups = runtime.clear_scope(scope);
        let previous_observer = runtime.observer.replace(id);
        let previous_owner = runtime.owner.replace(scope);
        runtime.running_effects += 1;
        Some((body, cleanups, previous_observer, previous_owner))
    });
    let Some((body, cleanups, previous_observer, previous_owner)) = prepared else {
        return;
    };
    run_all(cleanups);
    let mut guard = RunGuard {
        effect: id,
        previous_observer,
        previous_owner,
        body: Some(body),
    };
    if let Some(body) = guard.body.as_mut() {
        body();
    }
}

fn flush() {
    let already = with_runtime(|runtime| std::mem::replace(&mut runtime.flushing, true));
    if already {
        return;
    }
    let mut runs = 0;
    let mut looped = false;
    loop {
        let next = with_runtime(|runtime| runtime.pending.pop_front());
        let Some(effect) = next else { break };
        runs += 1;
        if runs > MAX_RUNS_PER_FLUSH {
            with_runtime(|runtime| runtime.pending.clear());
            looped = true;
            break;
        }
        run_effect(effect);
    }
    let (change_hook, error_hook) = with_runtime(|runtime| {
        runtime.flushing = false;
        let changed = std::mem::take(&mut runtime.changed);
        (
            changed.then(|| runtime.change_hook.clone()).flatten(),
            runtime.error_hook.clone(),
        )
    });
    if looped {
        match error_hook {
            Some(hook) => hook(ReactiveError::EffectLoop),
            None => panic!("{}", ReactiveError::EffectLoop),
        }
    }
    if let Some(hook) = change_hook {
        hook();
    }
}

/// Runs `f` with signal changes held back; the effects they trigger run once, at the end.
pub fn batch<R>(f: impl FnOnce() -> R) -> R {
    struct BatchGuard;
    impl Drop for BatchGuard {
        fn drop(&mut self) {
            let flush_now = with_runtime(|runtime| {
                runtime.batch_depth -= 1;
                runtime.is_idle()
            });
            if flush_now && !std::thread::panicking() {
                flush();
            }
        }
    }
    with_runtime(|runtime| runtime.batch_depth += 1);
    let _guard = BatchGuard;
    f()
}

/// Runs `f` without recording the signals it reads, so they do not re-run the current effect.
pub fn untrack<R>(f: impl FnOnce() -> R) -> R {
    struct UntrackGuard(Option<EffectId>);
    impl Drop for UntrackGuard {
        fn drop(&mut self) {
            with_runtime(|runtime| runtime.observer = self.0);
        }
    }
    let _guard = UntrackGuard(with_runtime(|runtime| runtime.observer.take()));
    f()
}

// ---- scopes ---------------------------------------------------------------------------------

/// An owner for signals, effects and cleanups. Disposing it stops all of them, including
/// those created by nested scopes and effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scope(ScopeId);

impl Scope {
    /// Creates a scope inside the one that is running, if any, so it is disposed with it.
    pub fn new() -> Self {
        Scope(with_runtime(|runtime| {
            let id = runtime.scopes.insert(ScopeSlot {
                parent: runtime.owner,
                ..ScopeSlot::default()
            });
            if let Some(owner) = runtime.owner
                && let Some(parent) = runtime.scopes.get_mut(owner)
            {
                parent.children.push(id);
            }
            id
        }))
    }

    /// A scope outside any other, whatever is running, so only [`Scope::dispose`] ends it,
    /// such as for state shared by parts that come and go.
    pub fn detached() -> Self {
        Scope(with_runtime(|runtime| {
            runtime.scopes.insert(ScopeSlot::default())
        }))
    }

    /// Runs `f` with this scope as the owner of what it creates.
    pub fn run<R>(self, f: impl FnOnce() -> R) -> R {
        struct OwnerGuard(Option<ScopeId>);
        impl Drop for OwnerGuard {
            fn drop(&mut self) {
                with_runtime(|runtime| runtime.owner = self.0);
            }
        }
        let _guard = OwnerGuard(with_runtime(|runtime| runtime.owner.replace(self.0)));
        f()
    }

    /// Stops everything the scope owns and runs its cleanups. Signals it owns stop existing.
    pub fn dispose(self) {
        let cleanups = with_runtime(|runtime| runtime.remove_scope(self.0));
        run_all(cleanups);
    }

    /// Whether the scope has not been disposed.
    pub fn is_alive(self) -> bool {
        with_runtime(|runtime| runtime.scopes.contains_key(self.0))
    }
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs `cleanup` when the current scope or effect run ends. Outside any scope it never runs.
pub fn on_cleanup(cleanup: impl FnOnce() + 'static) {
    with_runtime(|runtime| {
        if let Some(owner) = runtime.owner
            && let Some(scope) = runtime.scopes.get_mut(owner)
        {
            scope.cleanups.push(Box::new(cleanup));
        }
    });
}

// ---- context --------------------------------------------------------------------------------

/// Makes `value` available to [`use_context`] in the running scope and everything created
/// inside it, such as child scopes and effects. A value of the same type provided again in
/// the same scope replaces the earlier one; one provided in a nested scope shadows it there.
///
/// Outside any scope the value is dropped, since nothing could read it.
pub fn provide_context<T: Clone + 'static>(value: T) {
    with_runtime(|runtime| {
        let Some(scope) = runtime
            .owner
            .and_then(|owner| runtime.scopes.get_mut(owner))
        else {
            return;
        };
        let id = TypeId::of::<T>();
        scope.contexts.retain(|(existing, _)| *existing != id);
        scope.contexts.push((id, Rc::new(value)));
    });
}

/// The value of type `T` provided by the running scope or the nearest scope around it.
pub fn use_context<T: Clone + 'static>() -> Option<T> {
    let found = with_runtime(|runtime| {
        let id = TypeId::of::<T>();
        let mut current = runtime.owner;
        while let Some(scope_id) = current {
            let scope = runtime.scopes.get(scope_id)?;
            if let Some((_, value)) = scope.contexts.iter().find(|(existing, _)| *existing == id) {
                return Some(value.clone());
            }
            current = scope.parent;
        }
        None
    })?;
    // The value is cloned after the runtime borrow ends, so `T::clone` may use signals.
    found.downcast_ref::<T>().cloned()
}

/// The scope that is running, if any. Useful to run code later, such as in an event handler,
/// with the same owner and context as the code that created it.
pub fn current_scope() -> Option<Scope> {
    with_runtime(|runtime| runtime.owner.map(Scope))
}

fn run_all(cleanups: Vec<Box<dyn FnOnce()>>) {
    for cleanup in cleanups {
        cleanup();
    }
}

impl Runtime {
    /// No batch is open, no flush is under way and no effect is running.
    fn is_idle(&self) -> bool {
        self.batch_depth == 0 && !self.flushing && self.running_effects == 0
    }

    /// Disposes what the scope owns but keeps the scope itself. Returns the cleanups to run.
    fn clear_scope(&mut self, id: ScopeId) -> Vec<Box<dyn FnOnce()>> {
        let Some(scope) = self.scopes.get_mut(id) else {
            return Vec::new();
        };
        let children = std::mem::take(&mut scope.children);
        let effects = std::mem::take(&mut scope.effects);
        let signals = std::mem::take(&mut scope.signals);
        let mut cleanups = std::mem::take(&mut scope.cleanups);
        let contexts = std::mem::take(&mut scope.contexts);
        if !contexts.is_empty() {
            // Dropped after the runtime borrow ends, in case a value's `Drop` uses signals.
            cleanups.push(Box::new(move || drop(contexts)));
        }
        for child in children {
            cleanups.extend(self.remove_scope_inner(child));
        }
        for effect in effects {
            cleanups.extend(self.remove_effect_inner(effect));
        }
        for signal in signals {
            self.signals.remove(signal);
        }
        cleanups
    }

    fn remove_scope(&mut self, id: ScopeId) -> Vec<Box<dyn FnOnce()>> {
        let parent = self.scopes.get(id).and_then(|scope| scope.parent);
        if let Some(parent) = parent.and_then(|parent| self.scopes.get_mut(parent)) {
            parent.children.retain(|child| *child != id);
        }
        self.remove_scope_inner(id)
    }

    fn remove_scope_inner(&mut self, id: ScopeId) -> Vec<Box<dyn FnOnce()>> {
        let cleanups = self.clear_scope(id);
        self.scopes.remove(id);
        cleanups
    }

    fn remove_effect(&mut self, id: EffectId) -> Vec<Box<dyn FnOnce()>> {
        let owner = self
            .effects
            .get(id)
            .and_then(|effect| self.scopes.get(effect.scope))
            .and_then(|scope| scope.parent);
        if let Some(owner) = owner.and_then(|owner| self.scopes.get_mut(owner)) {
            owner.effects.retain(|effect| *effect != id);
        }
        self.remove_effect_inner(id)
    }

    fn remove_effect_inner(&mut self, id: EffectId) -> Vec<Box<dyn FnOnce()>> {
        let Some(effect) = self.effects.remove(id) else {
            return Vec::new();
        };
        for source in effect.sources {
            if let Some(signal) = self.signals.get_mut(source) {
                signal.subscribers.retain(|subscriber| *subscriber != id);
            }
        }
        self.pending.retain(|pending| *pending != id);
        if let Some(owner) = self
            .scopes
            .get(effect.scope)
            .and_then(|scope| scope.parent)
            .and_then(|owner| self.scopes.get_mut(owner))
        {
            owner.children.retain(|child| *child != effect.scope);
        }
        self.remove_scope_inner(effect.scope)
    }
}
