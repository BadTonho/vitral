//! The system clipboard, through `arboard`.

use std::cell::RefCell;
use vitral_view::{Clipboard, ClipboardError};

/// The system clipboard, opened the first time it is used and kept open, so text copied
/// stays available on systems where the application must keep serving it.
#[derive(Default)]
pub(crate) struct SystemClipboard {
    clipboard: RefCell<Option<arboard::Clipboard>>,
}

impl SystemClipboard {
    pub fn new() -> Self {
        Self::default()
    }

    fn with<R>(
        &self,
        use_clipboard: impl FnOnce(&mut arboard::Clipboard) -> Result<R, arboard::Error>,
    ) -> Result<R, arboard::Error> {
        let mut slot = self.clipboard.borrow_mut();
        if slot.is_none() {
            *slot = Some(arboard::Clipboard::new()?);
        }
        match slot.as_mut() {
            Some(clipboard) => use_clipboard(clipboard),
            None => Err(arboard::Error::ClipboardNotSupported),
        }
    }
}

/// The error without anything copied, which `arboard` never includes.
fn error(error: arboard::Error) -> ClipboardError {
    ClipboardError(error.to_string())
}

impl Clipboard for SystemClipboard {
    fn read_text(&self) -> Result<Option<String>, ClipboardError> {
        match self.with(|clipboard| clipboard.get_text()) {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(other) => Err(error(other)),
        }
    }

    fn write_text(&self, text: &str) -> Result<(), ClipboardError> {
        self.with(|clipboard| clipboard.set_text(text))
            .map_err(error)
    }
}
