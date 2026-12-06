//! The dock on screen: groups of tabs in resizable splits, drop zones and floating
//! windows.

use crate::layout::{DockLayout, DockNode, GroupId, Path, Zone};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
use vitral_core::{Border, Corners, Size};
use vitral_layout::Inset;
use vitral_reactive::{Signal, effect, memo, on_cleanup, signal, untrack};
use vitral_view::{
    DragPayload, DragStart, DropEffect, Element, FocusHandle, Key, KeyEvent, NamedKey, Orientation,
    Propagation, View, WindowHandle, WindowOptions, column, container, dynamic, empty, use_theme,
    use_window, use_windows,
};
use vitral_widgets::{Binding, Menu, MenuItem, Tab, context_menu, split_pane, tabs};

/// The size of a window a panel floats into.
const FLOAT_SIZE: Size = Size {
    width: 480.0,
    height: 360.0,
};
/// The least a part of a split may shrink to, in logical pixels.
const MINIMUM: f32 = 48.0;

/// What a panel shows: its tab's title and its content.
pub struct Panel {
    title: String,
    content: Rc<dyn Fn() -> Element>,
    closable: bool,
}

impl Panel {
    /// A panel titled `title` showing what `content` builds. The content is built when its
    /// tab is shown, and again after the panel moves.
    pub fn new<V: View>(title: impl Into<String>, content: impl Fn() -> V + 'static) -> Self {
        Self {
            title: title.into(),
            content: Rc::new(move || content().into_element()),
            closable: false,
        }
    }

    /// Gives the panel's tab a button that removes it from the layout. Delete on the tab
    /// does the same.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }
}

/// The words a dock shows or says, which the application provides in its language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockLabels {
    /// The name of each group's list of tabs, such as "Panels".
    pub panels: String,
    /// The name of a tab's close button, such as "Close".
    pub close: String,
    /// The name of the dividers between groups, such as "Resize".
    pub resize: String,
    /// The menu item that moves a panel into a window of its own, such as "Float".
    pub float: String,
    /// The menu item that puts a floating group back, such as "Dock".
    pub dock: String,
}

/// Panels in groups of tabs that people arrange: dragging a tab onto a group's edge
/// splits it, onto its middle or its tabs adds it there, and outside the window moves the
/// panel into a window of its own, which puts its panels back when it closes. F6 and
/// Shift+F6 move focus from group to group.
///
/// `layout` says where each panel is, and changes as people move them; `panel` gives what
/// a panel id shows.
///
/// ```
/// use vitral_dock::{DockLabels, DockLayout, Panel, Zone, dock};
/// use vitral_reactive::signal;
/// use vitral_view::text;
///
/// let mut start = DockLayout::new();
/// let files = start.add("files", None);
/// start.split(files, Zone::Right, ["notes"]);
/// let layout = signal(start);
/// let labels = DockLabels {
///     panels: "Panels".into(),
///     close: "Close".into(),
///     resize: "Resize".into(),
///     float: "Float".into(),
///     dock: "Dock".into(),
/// };
/// let view = dock(layout, labels, |id| {
///     let id = id.to_owned();
///     Panel::new(id.clone(), move || text(id.clone())).closable(true)
/// });
/// ```
pub fn dock(
    layout: Signal<DockLayout>,
    labels: DockLabels,
    panel: impl Fn(&str) -> Panel + 'static,
) -> Dock {
    Dock {
        layout,
        labels,
        panel: Rc::new(panel),
        windows: true,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Dock {
    layout: Signal<DockLayout>,
    labels: DockLabels,
    panel: Rc<dyn Fn(&str) -> Panel>,
    windows: bool,
}

impl Dock {
    /// Whether floating groups open windows, which they do by default. Without, panels
    /// dragged outside the window stay where they were.
    pub fn floating_windows(mut self, open: bool) -> Self {
        self.windows = open;
        self
    }
}

/// What a dragged tab carries.
#[derive(Clone)]
struct Dragged {
    dock: u64,
    panel: String,
}

/// Where a drop would go: the group, its zone and its size.
type Hover = Option<(GroupId, Zone, Size)>;

struct Shared {
    id: u64,
    layout: Signal<DockLayout>,
    labels: DockLabels,
    panel: Rc<dyn Fn(&str) -> Panel>,
    windows: bool,
    /// The focus handle of each panel's tab.
    focus: RefCell<HashMap<String, FocusHandle>>,
    hover: Signal<Hover>,
}

impl Shared {
    fn dragged<'a>(&self, payload: &'a DragPayload) -> Option<&'a Dragged> {
        payload
            .downcast_ref::<Dragged>()
            .filter(|dragged| dragged.dock == self.id)
    }

    fn update(&self, change: impl FnOnce(&mut DockLayout)) {
        self.layout.update(change);
    }
}

fn next_id() -> u64 {
    thread_local! {
        static NEXT: Cell<u64> = const { Cell::new(0) };
    }
    NEXT.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

impl View for Dock {
    fn into_element(self) -> Element {
        let shared = Rc::new(Shared {
            id: next_id(),
            layout: self.layout,
            labels: self.labels,
            panel: self.panel,
            windows: self.windows,
            focus: RefCell::new(HashMap::new()),
            hover: signal(None),
        });
        let layout = shared.layout;
        if shared.windows {
            float_windows(&shared);
        }
        // Rebuilt when panels move, not when a divider or a tab changes.
        let shape = memo(move || layout.with(DockLayout::shape));
        dynamic(move || {
            shape.with(|shape| match shape {
                Some(node) => node_view(&shared, node, &mut Path::new()),
                None => empty(),
            })
        })
        .grow(1.0)
        .min_width(0.0)
        .min_height(0.0)
    }
}

fn node_view(shared: &Rc<Shared>, node: &DockNode, path: &mut Path) -> Element {
    match node {
        DockNode::Group(group) => group_view(shared, group.id(), group.panels(), false),
        DockNode::Split(split) => {
            let layout = shared.layout;
            let (read, write) = (path.clone(), path.clone());
            let ratio = Binding::new(
                move || layout.with(|layout| layout.ratio(&read)),
                move |ratio| layout.update(|layout| layout.set_ratio(&write, ratio)),
            );
            path.push(false);
            let first = node_view(shared, &split.first, path);
            path.pop();
            path.push(true);
            let second = node_view(shared, &split.second, path);
            path.pop();
            let direction = match split.axis {
                crate::Axis::Horizontal => Orientation::Horizontal,
                crate::Axis::Vertical => Orientation::Vertical,
            };
            split_pane(
                shared.labels.resize.clone(),
                direction,
                ratio,
                first,
                second,
            )
            .minimums(MINIMUM, MINIMUM)
            .into_element()
            .grow(1.0)
            .min_width(0.0)
            .min_height(0.0)
        }
    }
}

/// A group of tabs, a drop target for tabs.
fn group_view(shared: &Rc<Shared>, id: GroupId, panels: &[String], floating: bool) -> Element {
    let layout = shared.layout;
    let active = Binding::new(
        move || layout.with(|layout| layout.group(id).map_or(0, |group| group.active())),
        move |index| layout.update(|layout| layout.set_active(id, index)),
    );
    let list = panels
        .iter()
        .enumerate()
        .map(|(index, name)| tab(shared, id, index, name, floating))
        .collect();
    let hover = shared.hover;
    let here = move || hover.get().filter(|hover| hover.0 == id);
    let theme = use_theme();
    let indicator = container(empty())
        .absolute(move || match here() {
            Some((_, zone, size)) => {
                let area = zone.area(size);
                Inset {
                    top: Some(area.origin.y),
                    left: Some(area.origin.x),
                    right: Some(size.width - area.origin.x - area.size.width),
                    bottom: Some(size.height - area.origin.y - area.size.height),
                }
            }
            None => Inset::default(),
        })
        .hidden(move || here().is_none())
        .background(move || theme.get().colors.accent.with_alpha(0.2))
        .border(move || Border::new(2.0, theme.get().colors.accent))
        .corner_radius(Corners::all(4.0));
    let zone_of = move |local, size| {
        if floating {
            Zone::Center
        } else {
            Zone::at(local, size)
        }
    };
    let (over, dropped, keys) = (shared.clone(), shared.clone(), shared.clone());
    column((
        tabs(shared.labels.panels.clone(), active, list)
            .into_element()
            .grow(1.0)
            .min_height(0.0),
        indicator,
    ))
    .grow(1.0)
    .min_width(0.0)
    .min_height(0.0)
    .on_drag_over(move |event| {
        if over.dragged(&event.payload).is_none() {
            return DropEffect::None;
        }
        let next = Some((id, zone_of(event.local, event.size), event.size));
        if hover.get_untracked() != next {
            hover.set(next);
        }
        DropEffect::Move
    })
    .on_drag_leave(move || {
        if hover.get_untracked().is_some_and(|hover| hover.0 == id) {
            hover.set(None);
        }
    })
    .on_drop(move |event| {
        hover.set(None);
        let Some(dragged) = dropped.dragged(&event.payload) else {
            return DropEffect::None;
        };
        let panel = dragged.panel.clone();
        let zone = zone_of(event.local, event.size);
        dropped.update(|layout| {
            layout.dock(&panel, id, zone);
        });
        DropEffect::Move
    })
    .on_key_down(move |event| focus_next_group(&keys, id, event))
}

/// F6 and Shift+F6 move focus to the shown tab of the next or previous docked group.
fn focus_next_group(shared: &Shared, id: GroupId, event: &KeyEvent) -> Propagation {
    if event.key != Key::Named(NamedKey::F(6))
        || event.modifiers.control
        || event.modifiers.alt
        || event.modifiers.meta
    {
        return Propagation::Continue;
    }
    let (groups, actives) = shared.layout.with_untracked(|layout| {
        let groups: Vec<GroupId> = layout
            .groups()
            .into_iter()
            .filter(|group| !layout.is_floating(*group))
            .collect();
        let actives: Vec<Option<String>> = groups
            .iter()
            .map(|group| {
                layout
                    .group(*group)
                    .and_then(|group| group.active_panel().map(str::to_owned))
            })
            .collect();
        (groups, actives)
    });
    let Some(at) = groups.iter().position(|group| *group == id) else {
        return Propagation::Continue;
    };
    let count = groups.len();
    let next = if event.modifiers.shift {
        (at + count - 1) % count
    } else {
        (at + 1) % count
    };
    let handle = actives[next]
        .as_ref()
        .and_then(|panel| shared.focus.borrow().get(panel).copied());
    if let Some(handle) = handle {
        handle.focus();
    }
    Propagation::Stop
}

fn tab(shared: &Rc<Shared>, group: GroupId, index: usize, name: &str, floating: bool) -> Tab {
    let panel = (shared.panel)(name);
    let focus = FocusHandle::new();
    shared.focus.borrow_mut().insert(name.to_owned(), focus);
    let content = panel.content.clone();
    let mut tab = Tab::new(panel.title.clone(), move || content()).focus(focus);
    if panel.closable {
        let (closing, name) = (shared.clone(), name.to_owned());
        tab = tab.closable(shared.labels.close.clone(), move || {
            closing.update(|layout| {
                layout.close(&name);
            })
        });
    }
    let shared = shared.clone();
    let name = name.to_owned();
    let title = panel.title;
    tab.header(move |header| {
        let dragged = Dragged {
            dock: shared.id,
            panel: name.clone(),
        };
        let (ended, over, dropped, menu) = (
            shared.clone(),
            shared.clone(),
            shared.clone(),
            shared.clone(),
        );
        let ended_name = name.clone();
        let header = header
            .on_drag_start(move |_| {
                Some(DragStart::new(DragPayload::new(dragged.clone())).label(title.clone()))
            })
            .on_drag_end(move |end| {
                ended.hover.set(None);
                if end.outside && !end.cancelled && end.effect == DropEffect::None && ended.windows
                {
                    ended.update(|layout| {
                        layout.float(&ended_name, FLOAT_SIZE.width, FLOAT_SIZE.height);
                    });
                }
            })
            .on_drag_over(move |event| {
                if over.dragged(&event.payload).is_some() {
                    DropEffect::Move
                } else {
                    DropEffect::None
                }
            })
            .on_drop(move |event| {
                let Some(dragged) = dropped.dragged(&event.payload) else {
                    return DropEffect::None;
                };
                let panel = dragged.panel.clone();
                dropped.update(|layout| {
                    layout.move_to(&panel, group, index);
                });
                DropEffect::Move
            });
        context_menu(header, move || {
            let layout = menu.layout;
            if floating {
                Menu::new().item(MenuItem::new(menu.labels.dock.clone()).on_select(move || {
                    layout.update(|layout| {
                        layout.dock_floating(group);
                    })
                }))
            } else {
                let name = name.clone();
                let windows = menu.windows;
                let item = MenuItem::new(menu.labels.float.clone()).on_select(move || {
                    if windows {
                        layout.update(|layout| {
                            layout.float(&name, FLOAT_SIZE.width, FLOAT_SIZE.height);
                        })
                    }
                });
                Menu::new().item(item)
            }
        })
    })
}

/// Opens a window for each floating group, and closes it when the group goes. Closing
/// the window puts its panels back in the docked area.
fn float_windows(shared: &Rc<Shared>) {
    let windows = use_windows();
    let layout = shared.layout;
    let open: Rc<RefCell<HashMap<GroupId, WindowHandle>>> = Rc::default();
    let floating = memo(move || {
        layout.with(|layout| {
            layout
                .floating()
                .iter()
                .map(|floating| (floating.group.id(), floating.width, floating.height))
                .collect::<Vec<_>>()
        })
    });
    let (shared, windows_open) = (shared.clone(), open.clone());
    effect(move || {
        let floating = floating.get();
        untrack(|| {
            let mut opened = Vec::new();
            {
                let mut windows_open = windows_open.borrow_mut();
                windows_open.retain(|id, window| {
                    let keep = floating.iter().any(|(floating, ..)| floating == id);
                    if !keep {
                        window.close();
                    }
                    keep
                });
                for (id, width, height) in &floating {
                    if !windows_open.contains_key(id) {
                        opened.push((*id, *width, *height));
                    }
                }
            }
            for (id, width, height) in opened {
                let title = layout
                    .with_untracked(|layout| {
                        layout
                            .group(id)
                            .and_then(|group| group.active_panel().map(str::to_owned))
                    })
                    .map(|panel| (shared.panel)(&panel).title)
                    .unwrap_or_default();
                let (inside, open) = (shared.clone(), windows_open.clone());
                let window = windows
                    .open(WindowOptions::new(title).size(width, height), move || {
                        floating_view(inside, id, open)
                    });
                windows_open.borrow_mut().insert(id, window);
            }
        })
    });
    on_cleanup(move || {
        for (_, window) in open.borrow_mut().drain() {
            window.close();
        }
    });
}

/// The content of a floating group's window.
fn floating_view(
    shared: Rc<Shared>,
    id: GroupId,
    open: Rc<RefCell<HashMap<GroupId, WindowHandle>>>,
) -> Element {
    let window = use_window();
    let layout = shared.layout;
    window.on_close_requested(move || {
        open.borrow_mut().remove(&id);
        layout.update(|layout| {
            layout.dock_floating(id);
        });
        true
    });
    let titled = shared.clone();
    effect(move || {
        let active = layout.with(|layout| {
            layout
                .group(id)
                .and_then(|group| group.active_panel().map(str::to_owned))
        });
        if let Some(panel) = active {
            window.set_title((titled.panel)(&panel).title);
        }
    });
    let panels =
        memo(move || layout.with(|layout| layout.group(id).map(|group| group.panels().to_vec())));
    dynamic(move || {
        panels.with(|panels| match panels {
            Some(panels) => group_view(&shared, id, panels, true),
            None => empty(),
        })
    })
    .grow(1.0)
}
