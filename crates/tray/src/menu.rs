//! The tray menu, as plain data.

/// One entry of a [`TrayMenu`].
#[derive(Clone, Debug, PartialEq)]
pub enum TrayItem {
    /// An entry that does something when chosen.
    Action {
        id: String,
        label: String,
        enabled: bool,
    },
    /// An entry with a check mark. Choosing it reports the opposite of `checked`; the
    /// application decides whether to change it.
    Check {
        id: String,
        label: String,
        checked: bool,
        enabled: bool,
    },
    /// A line between groups of entries.
    Separator,
    /// An entry that opens more entries.
    Submenu {
        label: String,
        menu: TrayMenu,
        enabled: bool,
    },
}

impl TrayItem {
    /// An enabled entry that reports `id` when chosen.
    pub fn action(id: impl Into<String>, label: impl Into<String>) -> Self {
        TrayItem::Action {
            id: id.into(),
            label: label.into(),
            enabled: true,
        }
    }

    /// An enabled entry with a check mark.
    pub fn check(id: impl Into<String>, label: impl Into<String>, checked: bool) -> Self {
        TrayItem::Check {
            id: id.into(),
            label: label.into(),
            checked,
            enabled: true,
        }
    }

    /// An enabled entry that opens `menu`.
    pub fn submenu(label: impl Into<String>, menu: TrayMenu) -> Self {
        TrayItem::Submenu {
            label: label.into(),
            menu,
            enabled: true,
        }
    }

    /// Whether the entry can be chosen. Separators cannot.
    pub fn is_enabled(&self) -> bool {
        match self {
            TrayItem::Action { enabled, .. }
            | TrayItem::Check { enabled, .. }
            | TrayItem::Submenu { enabled, .. } => *enabled,
            TrayItem::Separator => false,
        }
    }

    /// Makes the entry enabled or not. Separators are left as they are.
    #[must_use]
    pub fn enabled(mut self, value: bool) -> Self {
        match &mut self {
            TrayItem::Action { enabled, .. }
            | TrayItem::Check { enabled, .. }
            | TrayItem::Submenu { enabled, .. } => *enabled = value,
            TrayItem::Separator => {}
        }
        self
    }

    /// The id the entry reports, for actions and check entries.
    pub fn id(&self) -> Option<&str> {
        match self {
            TrayItem::Action { id, .. } | TrayItem::Check { id, .. } => Some(id),
            _ => None,
        }
    }
}

/// The menu of a tray icon. All labels come from the application, already translated.
///
/// ```
/// use vitral_tray::TrayMenu;
///
/// let menu = TrayMenu::new()
///     .item("open", "Open")
///     .check("pause", "Pause syncing", false)
///     .separator()
///     .item("quit", "Quit");
/// assert_eq!(menu.items().len(), 4);
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrayMenu {
    items: Vec<TrayItem>,
}

impl TrayMenu {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an entry.
    #[must_use]
    pub fn push(mut self, item: TrayItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds an enabled action.
    #[must_use]
    pub fn item(self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.push(TrayItem::action(id, label))
    }

    /// Adds an enabled entry with a check mark.
    #[must_use]
    pub fn check(self, id: impl Into<String>, label: impl Into<String>, checked: bool) -> Self {
        self.push(TrayItem::check(id, label, checked))
    }

    /// Adds a separator line.
    #[must_use]
    pub fn separator(self) -> Self {
        self.push(TrayItem::Separator)
    }

    /// Adds an entry that opens `menu`.
    #[must_use]
    pub fn submenu(self, label: impl Into<String>, menu: TrayMenu) -> Self {
        self.push(TrayItem::submenu(label, menu))
    }

    pub fn items(&self) -> &[TrayItem] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Changes the entry `id` wherever it is, including inside submenus. Returns whether it
    /// was found.
    pub fn update(&mut self, id: &str, mut change: impl FnMut(&mut TrayItem)) -> bool {
        fn walk(items: &mut [TrayItem], id: &str, change: &mut dyn FnMut(&mut TrayItem)) -> bool {
            for item in items {
                if item.id() == Some(id) {
                    change(item);
                    return true;
                }
                if let TrayItem::Submenu { menu, .. } = item
                    && walk(&mut menu.items, id, change)
                {
                    return true;
                }
            }
            false
        }
        walk(&mut self.items, id, &mut change)
    }

    /// The entry `id` wherever it is, including inside submenus.
    pub fn find(&self, id: &str) -> Option<&TrayItem> {
        self.items.iter().find_map(|item| {
            if item.id() == Some(id) {
                return Some(item);
            }
            match item {
                TrayItem::Submenu { menu, .. } => menu.find(id),
                _ => None,
            }
        })
    }

    /// Every entry with a number from 1 in menu order, depth first, and the number of its
    /// parent (0 for the top level), as native menus identify them.
    pub(crate) fn flatten(&self) -> Vec<FlatItem<'_>> {
        fn walk<'a>(menu: &'a TrayMenu, parent: i32, out: &mut Vec<FlatItem<'a>>) {
            for item in &menu.items {
                let number = out.len() as i32 + 1;
                out.push(FlatItem {
                    number,
                    parent,
                    item,
                });
                if let TrayItem::Submenu { menu, .. } = item {
                    walk(menu, number, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(self, 0, &mut out);
        out
    }

    /// The event choosing the entry numbered `number` by [`TrayMenu::flatten`] reports.
    pub(crate) fn event_for(&self, number: i32) -> Option<crate::TrayEvent> {
        let flat = self.flatten();
        let entry = flat.iter().find(|entry| entry.number == number)?;
        if !entry.item.is_enabled() {
            return None;
        }
        match entry.item {
            TrayItem::Action { id, .. } => Some(crate::TrayEvent::Item {
                id: id.clone(),
                checked: None,
            }),
            TrayItem::Check { id, checked, .. } => Some(crate::TrayEvent::Item {
                id: id.clone(),
                checked: Some(!checked),
            }),
            _ => None,
        }
    }
}

/// An entry and where it is, for native menus that number their entries.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FlatItem<'a> {
    pub number: i32,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub parent: i32,
    pub item: &'a TrayItem,
}

/// Removes the mnemonic markers some menus give `&` and `_`: native menus on Windows read `&`
/// as one, so a literal `&` is doubled there; this returns the label for systems with none.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn windows_label(label: &str) -> String {
    label.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TrayEvent;

    fn sample() -> TrayMenu {
        TrayMenu::new()
            .item("open", "Open")
            .submenu(
                "More",
                TrayMenu::new()
                    .check("pause", "Pause", false)
                    .push(TrayItem::action("off", "Off").enabled(false)),
            )
            .separator()
            .item("quit", "Quit")
    }

    #[test]
    fn flattening_numbers_entries_depth_first() {
        let menu = sample();
        let flat: Vec<_> = menu
            .flatten()
            .iter()
            .map(|entry| {
                (
                    entry.number,
                    entry.parent,
                    entry.item.id().map(str::to_owned),
                )
            })
            .collect();
        assert_eq!(
            flat,
            vec![
                (1, 0, Some("open".into())),
                (2, 0, None),
                (3, 2, Some("pause".into())),
                (4, 2, Some("off".into())),
                (5, 0, None),
                (6, 0, Some("quit".into())),
            ]
        );
    }

    #[test]
    fn choosing_entries_reports_their_ids() {
        let menu = sample();
        assert_eq!(
            menu.event_for(1),
            Some(TrayEvent::Item {
                id: "open".into(),
                checked: None
            })
        );
        assert_eq!(
            menu.event_for(3),
            Some(TrayEvent::Item {
                id: "pause".into(),
                checked: Some(true)
            })
        );
        assert_eq!(menu.event_for(4), None, "disabled");
        assert_eq!(menu.event_for(5), None, "separator");
        assert_eq!(menu.event_for(99), None);
    }

    #[test]
    fn entries_are_found_and_changed_inside_submenus() {
        let mut menu = sample();
        assert!(menu.update("pause", |item| {
            if let TrayItem::Check { checked, .. } = item {
                *checked = true;
            }
        }));
        assert_eq!(
            menu.find("pause"),
            Some(&TrayItem::check("pause", "Pause", true))
        );
        assert!(!menu.update("missing", |_| {}));
        assert_eq!(windows_label("Save & quit"), "Save && quit");
    }
}
