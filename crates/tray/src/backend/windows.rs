//! The tray icon on Windows: an icon in the notification area, added with
//! `Shell_NotifyIconW`, whose clicks reach a message-only window. Its messages are handled
//! by the event loop's own message pump, on the thread that created it.

use super::{Backend, Sink, square_rgba};
use crate::{Tray, TrayError, TrayEvent, TrayItem, TrayMenu, menu::windows_label};
use std::{cell::RefCell, rc::Rc};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
            DeleteObject, HBITMAP, HGDIOBJ,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
                DestroyIcon, DestroyMenu, DestroyWindow, GWLP_USERDATA, GetCursorPos,
                GetSystemMetrics, GetWindowLongPtrW, HICON, HMENU, HWND_MESSAGE, ICONINFO,
                MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
                PostMessageW, RegisterClassW, RegisterWindowMessageW, SM_CXSMICON,
                SetForegroundWindow, SetWindowLongPtrW, TPM_NONOTIFY, TPM_RETURNCMD,
                TPM_RIGHTBUTTON, TrackPopupMenu, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
                WM_CONTEXTMENU, WM_NULL, WNDCLASSW,
            },
        },
    },
    core::{PCWSTR, w},
};

/// The message the icon sends to the window.
const CALLBACK: u32 = WM_APP + 1;
/// With version 4, a left click or Enter on the icon.
const NIN_SELECT: u32 = 0x400;
/// With version 4, Space or Enter on the icon after it was selected with the keyboard.
const NIN_KEYSELECT: u32 = 0x401;
const CLASS: PCWSTR = w!("VitralTrayWindow");

/// What the window procedure needs: the current tray, to build the menu when it is asked
/// for, and where to send what the user chose.
struct Shared {
    tray: Option<Tray>,
    sink: Sink,
    /// Sent by Explorer when the taskbar is created again, for example after it crashed:
    /// icons must then be added again.
    taskbar_created: u32,
    added: bool,
    icon: Option<HICON>,
}

pub(crate) struct WindowsTray {
    window: HWND,
    shared: Rc<RefCell<Shared>>,
}

impl WindowsTray {
    pub fn new(sink: Sink) -> Result<Self, TrayError> {
        let failed = |error: windows::core::Error| TrayError::Failed(error.message());
        unsafe {
            let instance = GetModuleHandleW(None).map_err(failed)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            // Fails harmlessly when a second tray registers the class again.
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!(""),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(instance.into()),
                None,
            )
            .map_err(failed)?;
            let shared = Rc::new(RefCell::new(Shared {
                tray: None,
                sink,
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                added: false,
                icon: None,
            }));
            // The window keeps a strong reference, released when it is destroyed.
            let pointer = Rc::into_raw(shared.clone());
            SetWindowLongPtrW(window, GWLP_USERDATA, pointer as isize);
            Ok(Self { window, shared })
        }
    }
}

impl Backend for WindowsTray {
    fn apply(&mut self, tray: &Tray) -> Result<(), TrayError> {
        let mut shared = self.shared.borrow_mut();
        let icon_changed = shared.tray.as_ref().is_none_or(|old| old.icon != tray.icon);
        if icon_changed {
            let icon = make_icon(&tray.icon)?;
            if let Some(old) = shared.icon.replace(icon) {
                unsafe {
                    let _ = DestroyIcon(old);
                }
            }
        }
        shared.tray = Some(tray.clone());
        update_icon(self.window, &mut shared)
    }
}

impl Drop for WindowsTray {
    fn drop(&mut self) {
        let mut shared = self.shared.borrow_mut();
        if shared.added {
            let data = notify_data(self.window);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
            shared.added = false;
        }
        if let Some(icon) = shared.icon.take() {
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
        drop(shared);
        unsafe {
            let pointer =
                SetWindowLongPtrW(self.window, GWLP_USERDATA, 0) as *const RefCell<Shared>;
            if !pointer.is_null() {
                drop(Rc::from_raw(pointer));
            }
            let _ = DestroyWindow(self.window);
        }
    }
}

fn notify_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}

/// Adds, changes or removes the system icon to match the shared tray.
fn update_icon(window: HWND, shared: &mut Shared) -> Result<(), TrayError> {
    let Some(tray) = &shared.tray else {
        return Ok(());
    };
    if !tray.visible {
        if shared.added {
            let data = notify_data(window);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
            shared.added = false;
        }
        return Ok(());
    }
    let mut data = notify_data(window);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = CALLBACK;
    data.hIcon = shared.icon.unwrap_or_default();
    let tip: Vec<u16> = tray.tooltip.encode_utf16().collect();
    // The tooltip has room for 127 characters and the terminating zero.
    let length = tip.len().min(data.szTip.len() - 1);
    data.szTip[..length].copy_from_slice(&tip[..length]);
    unsafe {
        if shared.added && Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
            return Ok(());
        }
        if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
            return Err(TrayError::Unavailable(
                "the notification area refused the icon".into(),
            ));
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
    }
    shared.added = true;
    Ok(())
}

/// An icon of the small icon size of the system, from straight RGBA pixels.
fn make_icon(bitmap: &vitral_core::Bitmap) -> Result<HICON, TrayError> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 256) as u32;
    let rgba = square_rgba(bitmap, size);
    let failed = |error: windows::core::Error| TrayError::Failed(error.message());
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                // Negative: rows from the top.
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let color: HBITMAP =
            CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).map_err(failed)?;
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(color.0));
            return Err(TrayError::Failed("cannot allocate the icon".into()));
        }
        let target = std::slice::from_raw_parts_mut(bits.cast::<u8>(), rgba.len());
        for (to, from) in target
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgba.as_chunks::<4>().0)
        {
            // Blue, green, red, alpha.
            to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
        }
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, None);
        let info = ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        };
        let icon = CreateIconIndirect(&info);
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        icon.map_err(failed)
    }
}

/// Builds a native popup menu for `menu`, numbering entries as [`TrayMenu::flatten`] does.
fn build_menu(menu: &TrayMenu) -> Option<HMENU> {
    fn fill(target: HMENU, items: &[TrayItem], number: &mut usize) {
        for item in items {
            *number += 1;
            let id = *number;
            let state = |enabled: bool| {
                if enabled {
                    MENU_ITEM_FLAGS(0)
                } else {
                    MF_GRAYED
                }
            };
            unsafe {
                match item {
                    TrayItem::Action { label, enabled, .. } => {
                        let label = wide(&windows_label(label));
                        let _ = AppendMenuW(
                            target,
                            MF_STRING | state(*enabled),
                            id,
                            PCWSTR(label.as_ptr()),
                        );
                    }
                    TrayItem::Check {
                        label,
                        checked,
                        enabled,
                        ..
                    } => {
                        let label = wide(&windows_label(label));
                        let check = if *checked {
                            MF_CHECKED
                        } else {
                            MENU_ITEM_FLAGS(0)
                        };
                        let _ = AppendMenuW(
                            target,
                            MF_STRING | check | state(*enabled),
                            id,
                            PCWSTR(label.as_ptr()),
                        );
                    }
                    TrayItem::Separator => {
                        let _ = AppendMenuW(target, MF_SEPARATOR, 0, PCWSTR::null());
                    }
                    TrayItem::Submenu {
                        label,
                        menu,
                        enabled,
                    } => {
                        let Ok(inner) = CreatePopupMenu() else {
                            continue;
                        };
                        fill(inner, menu.items(), number);
                        let label = wide(&windows_label(label));
                        let _ = AppendMenuW(
                            target,
                            MF_POPUP | state(*enabled),
                            inner.0 as usize,
                            PCWSTR(label.as_ptr()),
                        );
                    }
                }
            }
        }
    }
    if menu.is_empty() {
        return None;
    }
    let root = unsafe { CreatePopupMenu() }.ok()?;
    let mut number = 0;
    fill(root, menu.items(), &mut number);
    Some(root)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Shows the menu at the pointer and returns the event for what was chosen.
fn show_menu(window: HWND, menu: &TrayMenu) -> Option<TrayEvent> {
    let native = build_menu(menu)?;
    unsafe {
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        // Without this, the menu does not close when the user clicks elsewhere.
        let _ = SetForegroundWindow(window);
        let chosen = TrackPopupMenu(
            native,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            None,
            window,
            None,
        );
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(native);
        menu.event_for(chosen.0)
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<Shared>;
    if pointer.is_null() {
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    }
    // The window holds a strong reference until it is destroyed, so the pointer is valid.
    let shared = unsafe { &*pointer };
    if message == CALLBACK {
        // With version 4 the event is in the low word.
        let event = (lparam.0 as u32) & 0xffff;
        let (sink, tray) = {
            let Ok(shared) = shared.try_borrow() else {
                return LRESULT(0);
            };
            (shared.sink.clone(), shared.tray.clone())
        };
        match event {
            NIN_SELECT | NIN_KEYSELECT => sink(TrayEvent::Activated),
            WM_CONTEXTMENU => {
                if let Some(tray) = tray
                    && let Some(event) = show_menu(window, &tray.menu)
                {
                    sink(event);
                }
            }
            _ => {}
        }
        return LRESULT(0);
    }
    if let Ok(mut state) = shared.try_borrow_mut()
        && message == state.taskbar_created
        && state.taskbar_created != 0
    {
        state.added = false;
        let _ = update_icon(window, &mut state);
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
