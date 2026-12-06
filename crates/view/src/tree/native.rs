//! Telling native hosts where they are after each frame.

use super::node::{Inner, NodeKind, set_later};
use crate::handles::NativeBounds;
use vitral_render::Scene;

impl Inner {
    /// Reports to each native host where it was painted in `scene`, whether clipping left any
    /// of it visible and whether anything was drawn over it. Hosts that were not painted,
    /// such as hidden ones or those removed from the tree, are told they are gone.
    pub(crate) fn report_native_hosts(&mut self, scene: &Scene) {
        let items = scene.items();
        let mut current = Vec::new();
        for (_, node) in self.nodes.iter() {
            let NodeKind::NativeHost(handle) = &node.kind else {
                continue;
            };
            let Some(area) = scene
                .native_areas()
                .iter()
                .find(|area| area.id == handle.id)
            else {
                continue;
            };
            let covered = area.visible.size.width > 0.0
                && area.visible.size.height > 0.0
                && items[area.order..].iter().any(|item| {
                    item.primitive
                        .bounds()
                        .and_then(|bounds| match item.clip {
                            Some(clip) => bounds.intersect(clip),
                            None => Some(bounds),
                        })
                        .and_then(|bounds| bounds.intersect(area.visible))
                        .is_some_and(|overlap| {
                            overlap.size.width > 0.0 && overlap.size.height > 0.0
                        })
                });
            current.push((
                *handle,
                NativeBounds {
                    rect: area.rect,
                    visible: area.visible,
                    covered,
                },
            ));
        }
        let previous = std::mem::take(&mut self.native_hosts);
        for (handle, _) in &previous {
            if !current.iter().any(|(other, _)| other == handle) {
                self.defer(set_later(handle.bounds, None));
            }
        }
        for (handle, bounds) in &current {
            let unchanged = previous
                .iter()
                .any(|(other, old)| other == handle && old == bounds);
            if !unchanged {
                self.defer(set_later(handle.bounds, Some(*bounds)));
            }
        }
        self.native_hosts = current;
    }
}
