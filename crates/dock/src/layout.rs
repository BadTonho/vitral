//! Where the panels are, as plain data: groups of tabs in a tree of splits, and groups
//! floating in windows of their own. The application keeps it in a signal, and may save
//! and restore it, with the `serde` feature.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitral_core::{Point, Rect, Size};

/// Names a group of tabs. Ids stay the same while the group exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct GroupId(u64);

/// The direction a split divides its space in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Axis {
    /// Side by side: first on the left.
    Horizontal,
    /// One above the other: first on top.
    Vertical,
}

/// Where a panel goes when it is dropped on a group: among its tabs, or into a new group
/// beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Zone {
    Center,
    Left,
    Right,
    Top,
    Bottom,
}

/// How close to an edge, as a part of the group's size, a drop makes a new group there.
const EDGE: f32 = 0.25;

impl Zone {
    /// The zone of a group of `size` that `point`, relative to its corner, is in: the
    /// nearest edge in the outer quarter, else the center.
    pub fn at(point: Point, size: Size) -> Self {
        if size.width <= 0.0 || size.height <= 0.0 {
            return Self::Center;
        }
        let x = (point.x / size.width).clamp(0.0, 1.0);
        let y = (point.y / size.height).clamp(0.0, 1.0);
        let edges = [
            (x, Self::Left),
            (1.0 - x, Self::Right),
            (y, Self::Top),
            (1.0 - y, Self::Bottom),
        ];
        let (distance, zone) = edges
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((1.0, Self::Center));
        if distance < EDGE { zone } else { Self::Center }
    }

    /// The part of a group of `size` a panel dropped in this zone takes.
    pub fn area(self, size: Size) -> Rect {
        let (width, height) = (size.width, size.height);
        match self {
            Self::Center => Rect::new(0.0, 0.0, width, height),
            Self::Left => Rect::new(0.0, 0.0, width / 2.0, height),
            Self::Right => Rect::new(width / 2.0, 0.0, width / 2.0, height),
            Self::Top => Rect::new(0.0, 0.0, width, height / 2.0),
            Self::Bottom => Rect::new(0.0, height / 2.0, width, height / 2.0),
        }
    }
}

/// Panels shown as tabs, one of them at a time.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Group {
    id: GroupId,
    panels: Vec<String>,
    active: usize,
}

impl Group {
    pub fn id(&self) -> GroupId {
        self.id
    }

    /// The ids of its panels, in tab order.
    pub fn panels(&self) -> &[String] {
        &self.panels
    }

    /// The index of the tab shown.
    pub fn active(&self) -> usize {
        self.active.min(self.panels.len().saturating_sub(1))
    }

    /// The id of the panel shown.
    pub fn active_panel(&self) -> Option<&str> {
        self.panels.get(self.active()).map(String::as_str)
    }

    fn remove(&mut self, index: usize) {
        self.panels.remove(index);
        if index < self.active || self.active >= self.panels.len() {
            self.active = self.active.saturating_sub(1);
        }
    }
}

/// A part of the docked area: a group, or two parts divided by a split.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum DockNode {
    Group(Group),
    Split(Split),
}

/// Two parts sharing space along `axis`; `ratio` is the first one's part of it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Split {
    pub axis: Axis,
    pub ratio: f32,
    pub first: Box<DockNode>,
    pub second: Box<DockNode>,
}

/// A group shown in a window of its own, and the size that window opens with.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FloatingGroup {
    pub group: Group,
    pub width: f32,
    pub height: f32,
}

/// Which side of each split, from the root, leads to a part: `false` for the first.
pub(crate) type Path = Vec<bool>;

/// The panels of a dock and where they are. Panels are named by ids the application
/// chooses; each id appears once.
///
/// ```
/// use vitral_dock::{DockLayout, Zone};
///
/// let mut layout = DockLayout::new();
/// let files = layout.add("files", None);
/// let editor = layout.split(files, Zone::Right, ["main.rs", "lib.rs"]).unwrap();
/// layout.split(editor, Zone::Bottom, ["terminal"]);
/// layout.resize(files, 0.25);
/// assert_eq!(layout.find("lib.rs"), Some(editor));
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct DockLayout {
    root: Option<DockNode>,
    floating: Vec<FloatingGroup>,
}

impl DockLayout {
    /// A layout with no panels.
    pub fn new() -> Self {
        Self::default()
    }

    /// The docked area, if it has any panel.
    pub fn root(&self) -> Option<&DockNode> {
        self.root.as_ref()
    }

    /// The groups in windows of their own.
    pub fn floating(&self) -> &[FloatingGroup] {
        &self.floating
    }

    /// Every group: the docked ones, from the top left, then the floating ones.
    pub fn groups(&self) -> Vec<GroupId> {
        let mut found = Vec::new();
        if let Some(root) = &self.root {
            each_group(root, &mut |group| found.push(group.id));
        }
        found.extend(self.floating.iter().map(|floating| floating.group.id));
        found
    }

    /// Every panel, group by group.
    pub fn panels(&self) -> Vec<&str> {
        let mut found = Vec::new();
        if let Some(root) = &self.root {
            each_group(root, &mut |group| {
                found.extend(group.panels.iter().map(String::as_str))
            });
        }
        for floating in &self.floating {
            found.extend(floating.group.panels.iter().map(String::as_str));
        }
        found
    }

    pub fn group(&self, id: GroupId) -> Option<&Group> {
        let docked = self.root.as_ref().and_then(|root| find_group(root, id));
        docked.or_else(|| {
            self.floating
                .iter()
                .map(|floating| &floating.group)
                .find(|group| group.id == id)
        })
    }

    fn group_mut(&mut self, id: GroupId) -> Option<&mut Group> {
        if let Some(group) = self.root.as_mut().and_then(|root| find_group_mut(root, id)) {
            return Some(group);
        }
        self.floating
            .iter_mut()
            .map(|floating| &mut floating.group)
            .find(|group| group.id == id)
    }

    /// Whether group `id` is in a window of its own.
    pub fn is_floating(&self, id: GroupId) -> bool {
        self.floating.iter().any(|floating| floating.group.id == id)
    }

    /// The group panel `panel` is in.
    pub fn find(&self, panel: &str) -> Option<GroupId> {
        self.groups().into_iter().find(|id| {
            self.group(*id)
                .is_some_and(|group| group.panels.iter().any(|name| name == panel))
        })
    }

    pub fn contains(&self, panel: &str) -> bool {
        self.find(panel).is_some()
    }

    fn fresh_id(&self) -> GroupId {
        GroupId(self.groups().iter().map(|id| id.0 + 1).max().unwrap_or(0))
    }

    fn new_group(&self, panels: Vec<String>) -> Group {
        Group {
            id: self.fresh_id(),
            panels,
            active: 0,
        }
    }

    /// Adds panel `panel` as the shown tab of group `to`, or of the first group when `to`
    /// is `None` or gone, or of a new group when there is none. A panel already in the
    /// layout moves. Returns its group.
    pub fn add(&mut self, panel: impl Into<String>, to: Option<GroupId>) -> GroupId {
        let panel = panel.into();
        self.take(&panel);
        let target = to
            .filter(|id| self.group(*id).is_some())
            .or_else(|| self.groups().first().copied());
        match target.and_then(|id| self.group_mut(id)) {
            Some(group) => {
                group.panels.push(panel);
                group.active = group.panels.len() - 1;
                group.id
            }
            None => {
                let group = self.new_group(vec![panel]);
                let id = group.id;
                self.root = Some(DockNode::Group(group));
                id
            }
        }
    }

    /// Puts `panels` in a new group beside docked group `target`, on the side `zone`
    /// names, taking half of its space; or among its tabs for [`Zone::Center`]. Panels
    /// already in the layout move. Returns the group they are in, or `None` when `target`
    /// is not docked or no panel is left to place.
    pub fn split<S: Into<String>>(
        &mut self,
        target: GroupId,
        zone: Zone,
        panels: impl IntoIterator<Item = S>,
    ) -> Option<GroupId> {
        let panels: Vec<String> = panels.into_iter().map(Into::into).collect();
        if self.is_floating(target) || self.group(target).is_none() {
            return None;
        }
        for panel in &panels {
            // Taking the last panel of `target` itself leaves nothing to split.
            if self.group(target).is_some_and(|group| {
                group.panels.len() == 1 && group.panels[0] == *panel && zone != Zone::Center
            }) {
                return None;
            }
            self.take(panel);
        }
        if panels.is_empty() || self.group(target).is_none() {
            return None;
        }
        if zone == Zone::Center {
            let group = self.group_mut(target)?;
            group.panels.extend(panels);
            group.active = group.panels.len() - 1;
            return Some(target);
        }
        let group = self.new_group(panels);
        let id = group.id;
        let node = self
            .root
            .as_mut()
            .and_then(|root| find_node_mut(root, target))?;
        let old = std::mem::replace(node, DockNode::Group(group.clone()));
        let (axis, new_first) = match zone {
            Zone::Left => (Axis::Horizontal, true),
            Zone::Right => (Axis::Horizontal, false),
            Zone::Top => (Axis::Vertical, true),
            _ => (Axis::Vertical, false),
        };
        let (first, second) = if new_first {
            (DockNode::Group(group), old)
        } else {
            (old, DockNode::Group(group))
        };
        *node = DockNode::Split(Split {
            axis,
            ratio: 0.5,
            first: Box::new(first),
            second: Box::new(second),
        });
        Some(id)
    }

    /// Moves `panel` to group `target`: among its tabs, or beside it as
    /// [`DockLayout::split`] does. A floating group only takes tabs. Returns whether it
    /// moved.
    pub fn dock(&mut self, panel: &str, target: GroupId, zone: Zone) -> bool {
        let Some(from) = self.find(panel) else {
            return false;
        };
        if self.group(target).is_none() {
            return false;
        }
        if zone == Zone::Center || self.is_floating(target) {
            if from == target {
                return self.activate(panel);
            }
            let index = self.group(target).map_or(0, |group| group.panels.len());
            return self.move_to(panel, target, index);
        }
        self.split(target, zone, [panel]).is_some()
    }

    /// Moves `panel` to group `target` as tab `index`, which reorders it within its own
    /// group. Returns whether `target` exists.
    pub fn move_to(&mut self, panel: &str, target: GroupId, index: usize) -> bool {
        let Some(from) = self.find(panel) else {
            return false;
        };
        let Some(group) = self.group(target) else {
            return false;
        };
        let mut index = index.min(group.panels.len());
        if from == target {
            let old = group.panels.iter().position(|name| name == panel);
            if old.is_some_and(|old| old < index) {
                index -= 1;
            }
        }
        self.take(panel);
        // Taking the panel may have removed its own group, but never `target`, which keeps
        // other panels or is the same group with the panel put back below.
        let Some(group) = self.group_mut(target) else {
            return false;
        };
        let index = index.min(group.panels.len());
        group.panels.insert(index, panel.to_owned());
        group.active = index;
        true
    }

    /// Shows `panel` in its group. Returns whether it is in the layout.
    pub fn activate(&mut self, panel: &str) -> bool {
        let Some(id) = self.find(panel) else {
            return false;
        };
        let Some(group) = self.group_mut(id) else {
            return false;
        };
        if let Some(index) = group.panels.iter().position(|name| name == panel) {
            group.active = index;
        }
        true
    }

    /// Shows tab `index` of group `id`.
    pub fn set_active(&mut self, id: GroupId, index: usize) {
        if let Some(group) = self.group_mut(id)
            && index < group.panels.len()
        {
            group.active = index;
        }
    }

    /// Removes `panel`. A group left without panels goes too, and its split gives the
    /// space to the other side. Returns whether the panel was there.
    pub fn close(&mut self, panel: &str) -> bool {
        self.take(panel).is_some()
    }

    /// Removes `panel` from its group, and the group if it is left empty.
    fn take(&mut self, panel: &str) -> Option<GroupId> {
        let id = self.find(panel)?;
        let group = self.group_mut(id)?;
        let index = group.panels.iter().position(|name| name == panel)?;
        group.remove(index);
        if group.panels.is_empty() {
            self.remove_group(id);
        }
        Some(id)
    }

    fn remove_group(&mut self, id: GroupId) {
        self.floating.retain(|floating| floating.group.id != id);
        if let Some(root) = self.root.take() {
            self.root = without_group(root, id);
        }
    }

    /// Moves `panel` into a new group in a window of its own, `width` by `height`. Returns
    /// that group. A panel alone in a floating group stays where it is.
    pub fn float(&mut self, panel: &str, width: f32, height: f32) -> Option<GroupId> {
        let from = self.find(panel)?;
        if self.is_floating(from)
            && self
                .group(from)
                .is_some_and(|group| group.panels.len() == 1)
        {
            return Some(from);
        }
        self.take(panel);
        let group = self.new_group(vec![panel.to_owned()]);
        let id = group.id;
        self.floating.push(FloatingGroup {
            group,
            width: width.max(1.0),
            height: height.max(1.0),
        });
        Some(id)
    }

    /// Puts the panels of floating group `id` back in the docked area, as tabs of its
    /// first group. Returns the group they went to.
    pub fn dock_floating(&mut self, id: GroupId) -> Option<GroupId> {
        let index = self
            .floating
            .iter()
            .position(|floating| floating.group.id == id)?;
        let floating = self.floating.remove(index);
        let active = floating.group.active_panel().map(str::to_owned);
        let mut target = None;
        if let Some(root) = &self.root {
            each_group(root, &mut |group| {
                target.get_or_insert(group.id);
            });
        }
        let target = match target {
            Some(target) => {
                let group = self.group_mut(target)?;
                group.panels.extend(floating.group.panels);
                target
            }
            None => {
                let group = floating.group;
                let id = group.id;
                self.root = Some(DockNode::Group(group));
                id
            }
        };
        if let Some(active) = active {
            self.activate(&active);
        }
        Some(target)
    }

    /// Makes docked group `id` take `fraction` of the split it is directly in.
    pub fn resize(&mut self, id: GroupId, fraction: f32) {
        let Some(root) = &self.root else {
            return;
        };
        let mut path = Path::new();
        if !path_to(root, id, &mut path) {
            return;
        }
        let Some(second) = path.pop() else {
            return;
        };
        let fraction = if second { 1.0 - fraction } else { fraction };
        self.set_ratio(&path, fraction);
    }

    /// The ratio of the split at `path`.
    pub(crate) fn ratio(&self, path: &[bool]) -> f32 {
        match self.root.as_ref().and_then(|root| node_at(root, path)) {
            Some(DockNode::Split(split)) => split.ratio,
            _ => 0.5,
        }
    }

    pub(crate) fn set_ratio(&mut self, path: &[bool], ratio: f32) {
        let ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.5
        };
        if let Some(DockNode::Split(split)) =
            self.root.as_mut().and_then(|root| node_at_mut(root, path))
        {
            split.ratio = ratio;
        }
    }

    /// The docked tree with every ratio and shown tab set aside, which changes only when
    /// panels move.
    pub(crate) fn shape(&self) -> Option<DockNode> {
        fn strip(node: &DockNode) -> DockNode {
            match node {
                DockNode::Group(group) => DockNode::Group(Group {
                    active: 0,
                    ..group.clone()
                }),
                DockNode::Split(split) => DockNode::Split(Split {
                    axis: split.axis,
                    ratio: 0.0,
                    first: Box::new(strip(&split.first)),
                    second: Box::new(strip(&split.second)),
                }),
            }
        }
        self.root.as_ref().map(strip)
    }
}

fn each_group<'a>(node: &'a DockNode, visit: &mut impl FnMut(&'a Group)) {
    match node {
        DockNode::Group(group) => visit(group),
        DockNode::Split(split) => {
            each_group(&split.first, visit);
            each_group(&split.second, visit);
        }
    }
}

fn find_group(node: &DockNode, id: GroupId) -> Option<&Group> {
    match node {
        DockNode::Group(group) => (group.id == id).then_some(group),
        DockNode::Split(split) => {
            find_group(&split.first, id).or_else(|| find_group(&split.second, id))
        }
    }
}

fn find_group_mut(node: &mut DockNode, id: GroupId) -> Option<&mut Group> {
    match find_node_mut(node, id)? {
        DockNode::Group(group) => Some(group),
        DockNode::Split(_) => None,
    }
}

fn find_node_mut(node: &mut DockNode, id: GroupId) -> Option<&mut DockNode> {
    if matches!(node, DockNode::Group(group) if group.id == id) {
        return Some(node);
    }
    match node {
        DockNode::Group(_) => None,
        DockNode::Split(split) => {
            if find_group(&split.first, id).is_some() {
                find_node_mut(&mut split.first, id)
            } else {
                find_node_mut(&mut split.second, id)
            }
        }
    }
}

fn without_group(node: DockNode, id: GroupId) -> Option<DockNode> {
    match node {
        DockNode::Group(group) if group.id == id => None,
        DockNode::Group(group) => Some(DockNode::Group(group)),
        DockNode::Split(split) => {
            let first = without_group(*split.first, id);
            let second = without_group(*split.second, id);
            match (first, second) {
                (Some(first), Some(second)) => Some(DockNode::Split(Split {
                    first: Box::new(first),
                    second: Box::new(second),
                    ..split
                })),
                (one, other) => one.or(other),
            }
        }
    }
}

fn path_to(node: &DockNode, id: GroupId, path: &mut Path) -> bool {
    match node {
        DockNode::Group(group) => group.id == id,
        DockNode::Split(split) => {
            for (second, part) in [(false, &split.first), (true, &split.second)] {
                path.push(second);
                if path_to(part, id, path) {
                    return true;
                }
                path.pop();
            }
            false
        }
    }
}

fn node_at<'a>(node: &'a DockNode, path: &[bool]) -> Option<&'a DockNode> {
    match (path.split_first(), node) {
        (None, _) => Some(node),
        (Some((second, rest)), DockNode::Split(split)) => {
            node_at(if *second { &split.second } else { &split.first }, rest)
        }
        _ => None,
    }
}

fn node_at_mut<'a>(node: &'a mut DockNode, path: &[bool]) -> Option<&'a mut DockNode> {
    match (path.split_first(), node) {
        (None, node) => Some(node),
        (Some((second, rest)), DockNode::Split(split)) => node_at_mut(
            if *second {
                &mut split.second
            } else {
                &mut split.first
            },
            rest,
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// files | (editor / terminal)
    fn workspace() -> (DockLayout, GroupId, GroupId, GroupId) {
        let mut layout = DockLayout::new();
        let files = layout.add("files", None);
        let editor = layout
            .split(files, Zone::Right, ["main.rs", "lib.rs"])
            .unwrap();
        let terminal = layout.split(editor, Zone::Bottom, ["terminal"]).unwrap();
        (layout, files, editor, terminal)
    }

    #[test]
    fn zones_follow_the_nearest_edge() {
        let size = Size::new(200.0, 100.0);
        assert_eq!(Zone::at(Point::new(100.0, 50.0), size), Zone::Center);
        assert_eq!(Zone::at(Point::new(10.0, 50.0), size), Zone::Left);
        assert_eq!(Zone::at(Point::new(190.0, 40.0), size), Zone::Right);
        assert_eq!(Zone::at(Point::new(100.0, 5.0), size), Zone::Top);
        assert_eq!(Zone::at(Point::new(100.0, 95.0), size), Zone::Bottom);
        assert_eq!(Zone::Bottom.area(size), Rect::new(0.0, 50.0, 200.0, 50.0));
        assert_eq!(
            Zone::at(Point::new(1.0, 1.0), Size::default()),
            Zone::Center
        );
    }

    #[test]
    fn splits_build_a_tree_in_reading_order() {
        let (layout, files, editor, terminal) = workspace();
        assert_eq!(layout.groups(), vec![files, editor, terminal]);
        assert_eq!(
            layout.panels(),
            vec!["files", "main.rs", "lib.rs", "terminal"]
        );
        assert_eq!(
            layout.group(editor).unwrap().active_panel(),
            Some("main.rs")
        );
        let Some(DockNode::Split(root)) = layout.root() else {
            panic!("a split");
        };
        assert_eq!(root.axis, Axis::Horizontal);
        assert!(matches!(&*root.second, DockNode::Split(split) if split.axis == Axis::Vertical));
    }

    #[test]
    fn docking_moves_panels_and_closing_collapses_splits() {
        let (mut layout, files, editor, terminal) = workspace();
        // To the left of the files: a new group, and the editor keeps main.rs.
        assert!(layout.dock("lib.rs", files, Zone::Left));
        let outline = layout.find("lib.rs").unwrap();
        assert_eq!(layout.groups(), vec![outline, files, editor, terminal]);
        // Among the terminal's tabs: the empty group goes, and its split with it.
        assert!(layout.dock("lib.rs", terminal, Zone::Center));
        assert_eq!(layout.groups(), vec![files, editor, terminal]);
        assert_eq!(
            layout.group(terminal).unwrap().active_panel(),
            Some("lib.rs")
        );
        assert!(layout.close("main.rs"));
        assert_eq!(layout.groups(), vec![files, terminal]);
        assert!(!layout.close("main.rs"));
        // A lone panel cannot split its own group.
        assert!(!layout.dock("files", files, Zone::Right));
        layout.close("files");
        layout.close("terminal");
        layout.close("lib.rs");
        assert_eq!(layout.root(), None);
        assert_eq!(layout.add("new", None), GroupId(0));
    }

    #[test]
    fn tabs_reorder_and_keep_the_shown_one() {
        let (mut layout, _, editor, _) = workspace();
        layout.add("mod.rs", Some(editor));
        let names = |layout: &DockLayout| layout.group(editor).unwrap().panels().to_vec();
        assert_eq!(names(&layout), ["main.rs", "lib.rs", "mod.rs"]);
        assert!(layout.move_to("main.rs", editor, 3));
        assert_eq!(names(&layout), ["lib.rs", "mod.rs", "main.rs"]);
        assert!(layout.move_to("main.rs", editor, 0));
        assert_eq!(names(&layout), ["main.rs", "lib.rs", "mod.rs"]);
        layout.set_active(editor, 2);
        layout.close("lib.rs");
        assert_eq!(layout.group(editor).unwrap().active_panel(), Some("mod.rs"));
        layout.close("mod.rs");
        assert_eq!(
            layout.group(editor).unwrap().active_panel(),
            Some("main.rs")
        );
    }

    #[test]
    fn panels_float_and_dock_back() {
        let (mut layout, files, editor, _) = workspace();
        let window = layout.float("lib.rs", 400.0, 300.0).unwrap();
        assert!(layout.is_floating(window));
        assert_eq!(layout.floating()[0].width, 400.0);
        assert_eq!(layout.float("lib.rs", 1.0, 1.0), Some(window));
        // Floating groups only take tabs.
        assert!(layout.dock("terminal", window, Zone::Left));
        assert_eq!(
            layout.group(window).unwrap().panels(),
            ["lib.rs", "terminal"]
        );
        assert_eq!(layout.split(window, Zone::Left, ["main.rs"]), None);
        assert_eq!(layout.dock_floating(window), Some(files));
        assert!(layout.floating().is_empty());
        assert_eq!(layout.find("terminal"), Some(files));
        assert_eq!(
            layout.group(files).unwrap().active_panel(),
            Some("terminal")
        );
        assert_eq!(layout.groups(), vec![files, editor]);
    }

    #[test]
    fn groups_resize_their_split() {
        let (mut layout, files, editor, terminal) = workspace();
        layout.resize(files, 0.25);
        assert_eq!(layout.ratio(&[]), 0.25);
        layout.resize(terminal, 0.3);
        assert!((layout.ratio(&[true]) - 0.7).abs() < 1e-6);
        // Resizing changes the ratios, never the shape.
        let shape = layout.shape();
        layout.resize(editor, 0.9);
        layout.set_active(editor, 1);
        assert_eq!(layout.shape(), shape);
    }
}
