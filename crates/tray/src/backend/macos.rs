//! The tray icon on macOS: an `NSStatusItem` in the menu bar. AppKit allows it only on the
//! main thread, where the event loop runs and extensions are called.

use super::{Backend, Sink};
use crate::{Tray, TrayError, TrayEvent, TrayItem, TrayMenu};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject},
    sel,
};
use objc2_app_kit::{
    NSBitmapImageRep, NSControlStateValueOff, NSControlStateValueOn, NSDeviceRGBColorSpace,
    NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{NSSize, NSString};
use std::cell::RefCell;

/// The height of icons in the menu bar, in points.
const ICON_POINTS: f64 = 18.0;

struct TargetIvars {
    sink: Sink,
    menu: RefCell<TrayMenu>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `Target` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VitralTrayTarget"]
    #[ivars = TargetIvars]
    struct Target;

    impl Target {
        #[unsafe(method(chosen:))]
        fn chosen(&self, sender: &NSMenuItem) {
            let number = sender.tag() as i32;
            let event = self.ivars().menu.borrow().event_for(number);
            if let Some(event) = event {
                (self.ivars().sink)(event);
            }
        }

        #[unsafe(method(activated:))]
        fn activated(&self, _sender: Option<&AnyObject>) {
            (self.ivars().sink)(TrayEvent::Activated);
        }
    }
);

impl Target {
    fn new(mtm: MainThreadMarker, sink: Sink) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TargetIvars {
            sink,
            menu: RefCell::new(TrayMenu::new()),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub(crate) struct MacTray {
    mtm: MainThreadMarker,
    item: Retained<NSStatusItem>,
    target: Retained<Target>,
    shown: Option<Tray>,
}

impl MacTray {
    pub fn new(sink: Sink) -> Result<Self, TrayError> {
        let mtm = MainThreadMarker::new().ok_or_else(|| {
            TrayError::Failed("the tray must be created on the main thread".into())
        })?;
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        item.setVisible(false);
        let target = Target::new(mtm, sink);
        if let Some(button) = item.button(mtm) {
            unsafe {
                button.setTarget(Some(&target));
                button.setAction(Some(sel!(activated:)));
            }
        }
        Ok(Self {
            mtm,
            item,
            target,
            shown: None,
        })
    }

    fn build_menu(&self, menu: &TrayMenu) -> Retained<NSMenu> {
        fn fill(
            mtm: MainThreadMarker,
            target: &Target,
            native: &NSMenu,
            items: &[TrayItem],
            number: &mut i32,
        ) {
            native.setAutoenablesItems(false);
            for item in items {
                *number += 1;
                let entry = match item {
                    TrayItem::Separator => NSMenuItem::separatorItem(mtm),
                    TrayItem::Action { label, .. } | TrayItem::Check { label, .. } => {
                        let entry = unsafe {
                            NSMenuItem::initWithTitle_action_keyEquivalent(
                                NSMenuItem::alloc(mtm),
                                &NSString::from_str(label),
                                Some(sel!(chosen:)),
                                &NSString::from_str(""),
                            )
                        };
                        unsafe { entry.setTarget(Some(target)) };
                        entry
                    }
                    TrayItem::Submenu { label, menu, .. } => {
                        let entry = unsafe {
                            NSMenuItem::initWithTitle_action_keyEquivalent(
                                NSMenuItem::alloc(mtm),
                                &NSString::from_str(label),
                                None,
                                &NSString::from_str(""),
                            )
                        };
                        let inner =
                            NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(label));
                        fill(mtm, target, &inner, menu.items(), number);
                        entry.setSubmenu(Some(&inner));
                        entry
                    }
                };
                entry.setTag(*number as isize);
                if !matches!(item, TrayItem::Separator) {
                    entry.setEnabled(item.is_enabled());
                }
                if let TrayItem::Check { checked, .. } = item {
                    entry.setState(if *checked {
                        NSControlStateValueOn
                    } else {
                        NSControlStateValueOff
                    });
                }
                native.addItem(&entry);
            }
        }
        let native = NSMenu::new(self.mtm);
        let mut number = 0;
        fill(self.mtm, &self.target, &native, menu.items(), &mut number);
        native
    }
}

impl Backend for MacTray {
    fn apply(&mut self, tray: &Tray) -> Result<(), TrayError> {
        let old = self.shown.take();
        if old.as_ref().is_none_or(|old| old.icon != tray.icon) {
            let image = make_image(&tray.icon)?;
            if let Some(button) = self.item.button(self.mtm) {
                button.setImage(Some(&image));
            }
        }
        if old.as_ref().is_none_or(|old| old.tooltip != tray.tooltip)
            && let Some(button) = self.item.button(self.mtm)
        {
            let tip = (!tray.tooltip.is_empty()).then(|| NSString::from_str(&tray.tooltip));
            button.setToolTip(tip.as_deref());
        }
        if old.as_ref().is_none_or(|old| old.menu != tray.menu) {
            *self.target.ivars().menu.borrow_mut() = tray.menu.clone();
            // With a menu, a click opens it; without one, a click activates the icon.
            if tray.menu.is_empty() {
                self.item.setMenu(None);
            } else {
                let menu = self.build_menu(&tray.menu);
                self.item.setMenu(Some(&menu));
            }
        }
        self.item.setVisible(tray.visible);
        self.shown = Some(tray.clone());
        Ok(())
    }
}

impl Drop for MacTray {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

/// An image of the menu bar's height from straight RGBA pixels.
fn make_image(bitmap: &vitral_core::Bitmap) -> Result<Retained<NSImage>, TrayError> {
    let (width, height) = (bitmap.width() as isize, bitmap.height() as isize);
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width,
            height,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            width * 4,
            32,
        )
    }
    .ok_or_else(|| TrayError::Failed("cannot create the icon image".into()))?;
    let data = rep.bitmapData();
    if data.is_null() {
        return Err(TrayError::Failed("cannot create the icon image".into()));
    }
    let pixels = bitmap.pixels();
    let target = unsafe { std::slice::from_raw_parts_mut(data, pixels.len()) };
    for (to, from) in target
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(pixels.as_chunks::<4>().0)
    {
        // AppKit expects premultiplied alpha by default.
        let alpha = u16::from(from[3]);
        for channel in 0..3 {
            to[channel] = ((u16::from(from[channel]) * alpha + 127) / 255) as u8;
        }
        to[3] = from[3];
    }
    let ratio = bitmap.width() as f64 / bitmap.height().max(1) as f64;
    let image = NSImage::initWithSize(
        NSImage::alloc(),
        NSSize::new(ICON_POINTS * ratio, ICON_POINTS),
    );
    image.addRepresentation(&rep);
    Ok(image)
}
