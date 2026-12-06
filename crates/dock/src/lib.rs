//! Docking panels for Vitral: panels in groups of tabs, arranged in resizable splits,
//! that people drag to other groups, to a group's edge to split it, or out of the window
//! into one of their own.
//!
//! The arrangement is a [`DockLayout`], plain data the application keeps in a signal and
//! can save and restore with the `serde` feature. [`dock`] shows it.

mod layout;
mod view;

pub use layout::{Axis, DockLayout, DockNode, FloatingGroup, Group, GroupId, Split, Zone};
pub use view::{Dock, DockLabels, Panel, dock};
