//! The tray icon on Linux, through the StatusNotifierItem protocol and its
//! `com.canonical.dbusmenu` menus, on the session bus. KDE, Xfce, Cinnamon, Budgie, LXQt and
//! GNOME with the AppIndicator extension show such icons. Calls from the desktop arrive on
//! zbus's own thread; what they need is shared behind a lock.

use super::{Backend, Sink, square_rgba};
use crate::{Tray, TrayError, TrayEvent, TrayItem, TrayMenu};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};
use zbus::{
    blocking::{Connection, Proxy, connection},
    fdo, interface,
    object_server::SignalEmitter,
    zvariant::{OwnedObjectPath, StructureBuilder, Type, Value},
};

const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
/// The sizes the icon is offered in; hosts pick the closest to what they draw.
const ICON_SIZES: [u32; 3] = [22, 32, 48];

/// An icon in the protocol's format: width, height and ARGB pixels in network byte order.
type Pixmap = (i32, i32, Vec<u8>);

/// What the desktop reads, copied from the tray on every change.
#[derive(Default)]
struct Snapshot {
    tray: Option<Tray>,
    pixmaps: Vec<Pixmap>,
}

type Shared = Arc<Mutex<Snapshot>>;

pub(crate) struct LinuxTray {
    connection: Connection,
    shared: Shared,
    revision: Arc<AtomicU32>,
}

impl LinuxTray {
    pub fn new(sink: Sink) -> Result<Self, TrayError> {
        let unavailable = |error: zbus::Error| TrayError::Unavailable(error.to_string());
        let shared = Shared::default();
        let revision = Arc::new(AtomicU32::new(1));
        static COUNT: AtomicU32 = AtomicU32::new(1);
        let name = format!(
            "org.kde.StatusNotifierItem-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let connection = connection::Builder::session()
            .map_err(unavailable)?
            .name(name.as_str())
            .map_err(unavailable)?
            .serve_at(
                ITEM_PATH,
                Item {
                    shared: shared.clone(),
                    sink: sink.clone(),
                    id: format!("vitral-{}", std::process::id()),
                },
            )
            .map_err(unavailable)?
            .serve_at(
                MENU_PATH,
                Menu {
                    shared: shared.clone(),
                    sink,
                    revision: revision.clone(),
                },
            )
            .map_err(unavailable)?
            .build()
            .map_err(unavailable)?;
        let watcher =
            Proxy::new(&connection, WATCHER, WATCHER_PATH, WATCHER).map_err(unavailable)?;
        watcher
            .call_method("RegisterStatusNotifierItem", &(name.as_str(),))
            .map_err(|error| {
                TrayError::Unavailable(format!("no StatusNotifierItem host is running ({error})"))
            })?;
        Ok(Self {
            connection,
            shared,
            revision,
        })
    }

    fn emit(&self, emit: impl FnOnce(&SignalEmitter<'static>, &SignalEmitter<'static>)) {
        let server = self.connection.object_server();
        let (Ok(item), Ok(menu)) = (
            server.interface::<_, Item>(ITEM_PATH),
            server.interface::<_, Menu>(MENU_PATH),
        ) else {
            return;
        };
        emit(item.signal_emitter(), menu.signal_emitter());
    }
}

impl Backend for LinuxTray {
    fn apply(&mut self, tray: &Tray) -> Result<(), TrayError> {
        let (icon, tooltip, status, menu) = {
            let mut snapshot = self
                .shared
                .lock()
                .map_err(|_| TrayError::Failed("the tray state is poisoned".into()))?;
            let old = snapshot.tray.take();
            let icon = old.as_ref().is_none_or(|old| old.icon != tray.icon);
            if icon {
                snapshot.pixmaps = ICON_SIZES
                    .iter()
                    .map(|&size| pixmap(&tray.icon, size))
                    .collect();
            }
            let changed = (
                icon,
                old.as_ref().is_none_or(|old| old.tooltip != tray.tooltip),
                old.as_ref().is_none_or(|old| old.visible != tray.visible),
                old.as_ref().is_none_or(|old| old.menu != tray.menu),
            );
            snapshot.tray = Some(tray.clone());
            changed
        };
        let revision = if menu {
            self.revision.fetch_add(1, Ordering::Relaxed) + 1
        } else {
            0
        };
        let status_text = status_of(tray);
        self.emit(|item, menu_emitter| {
            // A host that went away is not an error worth reporting for every change.
            if icon {
                let _ = zbus::block_on(Item::new_icon(item));
            }
            if tooltip {
                let _ = zbus::block_on(Item::new_tool_tip(item));
                let _ = zbus::block_on(Item::new_title(item));
            }
            if status {
                let _ = zbus::block_on(Item::new_status(item, status_text));
            }
            if menu {
                let _ = zbus::block_on(Menu::layout_updated(menu_emitter, revision, 0));
            }
        });
        Ok(())
    }
}

fn status_of(tray: &Tray) -> &'static str {
    if tray.visible { "Active" } else { "Passive" }
}

/// `bitmap` at `size` pixels in the protocol's ARGB format.
fn pixmap(bitmap: &vitral_core::Bitmap, size: u32) -> Pixmap {
    let rgba = square_rgba(bitmap, size);
    let mut argb = Vec::with_capacity(rgba.len());
    for pixel in rgba.as_chunks::<4>().0 {
        argb.extend_from_slice(&[pixel[3], pixel[0], pixel[1], pixel[2]]);
    }
    (size as i32, size as i32, argb)
}

struct Item {
    shared: Shared,
    sink: Sink,
    id: String,
}

impl Item {
    fn read<T>(&self, read: impl FnOnce(&Snapshot) -> T) -> fdo::Result<T> {
        self.shared
            .lock()
            .map(|snapshot| read(&snapshot))
            .map_err(|_| fdo::Error::Failed("the tray state is poisoned".into()))
    }
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> String {
        self.id.clone()
    }

    #[zbus(property)]
    fn title(&self) -> fdo::Result<String> {
        self.read(|snapshot| {
            snapshot
                .tray
                .as_ref()
                .map(|tray| tray.tooltip.clone())
                .unwrap_or_default()
        })
    }

    #[zbus(property)]
    fn status(&self) -> fdo::Result<String> {
        self.read(|snapshot| {
            snapshot
                .tray
                .as_ref()
                .map_or("Passive", status_of)
                .to_owned()
        })
    }

    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> fdo::Result<Vec<Pixmap>> {
        self.read(|snapshot| snapshot.pixmaps.clone())
    }

    #[zbus(property)]
    fn tool_tip(&self) -> fdo::Result<(String, Vec<Pixmap>, String, String)> {
        self.read(|snapshot| {
            let title = snapshot
                .tray
                .as_ref()
                .map(|tray| tray.tooltip.clone())
                .unwrap_or_default();
            (String::new(), Vec::new(), title, String::new())
        })
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(MENU_PATH).expect("a valid object path")
    }

    fn activate(&self, _x: i32, _y: i32) {
        (self.sink)(TrayEvent::Activated);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {}

    fn context_menu(&self, _x: i32, _y: i32) {}

    fn scroll(&self, _delta: i32, _orientation: String) {}

    #[zbus(signal)]
    async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_title(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_status(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;
}

/// A menu entry and its children, as `GetLayout` returns them: `(ia{sv}av)`.
#[derive(Serialize, Type)]
#[zvariant(crate = "zbus::zvariant")]
struct Layout {
    id: i32,
    properties: HashMap<String, Value<'static>>,
    children: Vec<Value<'static>>,
}

struct Menu {
    shared: Shared,
    sink: Sink,
    revision: Arc<AtomicU32>,
}

/// The dbusmenu properties of `item`; `None` is the root, which only holds the entries.
fn properties(item: Option<&TrayItem>) -> HashMap<String, Value<'static>> {
    let mut properties = HashMap::new();
    let mut set = |name: &str, value: Value<'static>| {
        properties.insert(name.to_owned(), value);
    };
    // Underscores mark mnemonics; a literal one is doubled.
    let label = |label: &str| Value::from(label.replace('_', "__"));
    match item {
        None => set("children-display", Value::from("submenu")),
        Some(TrayItem::Action {
            label: text,
            enabled,
            ..
        }) => {
            set("label", label(text));
            set("enabled", Value::from(*enabled));
        }
        Some(TrayItem::Check {
            label: text,
            checked,
            enabled,
            ..
        }) => {
            set("label", label(text));
            set("enabled", Value::from(*enabled));
            set("toggle-type", Value::from("checkmark"));
            set("toggle-state", Value::from(i32::from(*checked)));
        }
        Some(TrayItem::Separator) => set("type", Value::from("separator")),
        Some(TrayItem::Submenu {
            label: text,
            enabled,
            ..
        }) => {
            set("label", label(text));
            set("enabled", Value::from(*enabled));
            set("children-display", Value::from("submenu"));
        }
    }
    properties
}

/// The layout of the entry numbered `parent` (0 for the root) and `depth` levels below it,
/// all of them when `depth` is negative.
fn layout(menu: &TrayMenu, parent: i32, depth: i32) -> Option<Layout> {
    let flat = menu.flatten();
    let item = if parent == 0 {
        None
    } else {
        Some(flat.iter().find(|entry| entry.number == parent)?.item)
    };
    Some(build_layout(&flat, parent, item, depth))
}

fn build_layout(
    flat: &[crate::menu::FlatItem<'_>],
    id: i32,
    item: Option<&TrayItem>,
    depth: i32,
) -> Layout {
    let children = if depth == 0 {
        Vec::new()
    } else {
        flat.iter()
            .filter(|entry| entry.parent == id)
            .filter_map(|entry| {
                let child = build_layout(flat, entry.number, Some(entry.item), depth - 1);
                StructureBuilder::new()
                    .add_field(child.id)
                    .add_field(child.properties)
                    .add_field(child.children)
                    .build()
                    .ok()
                    .map(Value::from)
            })
            .collect()
    };
    Layout {
        id,
        properties: properties(item),
        children,
    }
}

impl Menu {
    fn menu(&self) -> fdo::Result<TrayMenu> {
        self.shared
            .lock()
            .map(|snapshot| {
                snapshot
                    .tray
                    .as_ref()
                    .map(|tray| tray.menu.clone())
                    .unwrap_or_default()
            })
            .map_err(|_| fdo::Error::Failed("the tray state is poisoned".into()))
    }

    fn clicked(&self, id: i32, event: &str) {
        if event != "clicked" {
            return;
        }
        if let Ok(menu) = self.menu()
            && let Some(event) = menu.event_for(id)
        {
            (self.sink)(event);
        }
    }
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        _property_names: Vec<String>,
    ) -> fdo::Result<(u32, Layout)> {
        let menu = self.menu()?;
        let layout = layout(&menu, parent_id, recursion_depth)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("no menu entry {parent_id}")))?;
        Ok((self.revision.load(Ordering::Relaxed), layout))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _property_names: Vec<String>,
    ) -> fdo::Result<Vec<(i32, HashMap<String, Value<'static>>)>> {
        let menu = self.menu()?;
        let flat = menu.flatten();
        let all = ids.is_empty();
        let mut out: Vec<_> = flat
            .iter()
            .filter(|entry| all || ids.contains(&entry.number))
            .map(|entry| (entry.number, properties(Some(entry.item))))
            .collect();
        if all || ids.contains(&0) {
            out.insert(0, (0, properties(None)));
        }
        Ok(out)
    }

    fn get_property(&self, id: i32, name: String) -> fdo::Result<Value<'static>> {
        let menu = self.menu()?;
        let flat = menu.flatten();
        let item = if id == 0 {
            None
        } else {
            Some(
                flat.iter()
                    .find(|entry| entry.number == id)
                    .ok_or_else(|| fdo::Error::InvalidArgs(format!("no menu entry {id}")))?
                    .item,
            )
        };
        properties(item)
            .remove(&name)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("no property {name}")))
    }

    fn event(&self, id: i32, event_id: String, _data: Value<'_>, _timestamp: u32) {
        self.clicked(id, &event_id);
    }

    fn event_group(&self, events: Vec<(i32, String, Value<'_>, u32)>) -> Vec<i32> {
        for (id, event, _, _) in &events {
            self.clicked(*id, event);
        }
        Vec::new()
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> TrayMenu {
        TrayMenu::new()
            .item("open", "Open_file")
            .submenu("More", TrayMenu::new().check("pause", "Pause", true))
            .separator()
    }

    #[test]
    fn layouts_nest_submenus() {
        let menu = sample();
        let root = layout(&menu, 0, -1).unwrap();
        assert_eq!(root.id, 0);
        assert_eq!(root.children.len(), 3);
        let shallow = layout(&menu, 0, 0).unwrap();
        assert!(shallow.children.is_empty());
        let submenu = layout(&menu, 2, -1).unwrap();
        assert_eq!(submenu.children.len(), 1);
        assert!(layout(&menu, 42, -1).is_none());
    }

    #[test]
    fn properties_describe_each_kind_of_entry() {
        let menu = sample();
        let flat = menu.flatten();
        let open = properties(Some(flat[0].item));
        assert_eq!(open["label"], Value::from("Open__file"));
        assert_eq!(open["enabled"], Value::from(true));
        let check = properties(Some(flat[2].item));
        assert_eq!(check["toggle-type"], Value::from("checkmark"));
        assert_eq!(check["toggle-state"], Value::from(1));
        let separator = properties(Some(flat[3].item));
        assert_eq!(separator["type"], Value::from("separator"));
        assert_eq!(properties(None)["children-display"], Value::from("submenu"));
    }

    #[test]
    fn pixmaps_are_argb_in_network_order() {
        let icon = vitral_core::Bitmap::from_rgba8(1, 1, vec![10, 20, 30, 255]).unwrap();
        let (width, height, data) = pixmap(&icon, 1);
        assert_eq!((width, height), (1, 1));
        assert_eq!(data, vec![255, 10, 20, 30]);
    }
}
