//! The system's file dialogs.
//!
//! The interface's thread never waits: a dialog is made on it, as macOS requires, and
//! waited for on a thread of its own, which sends the answer back to the event loop. No
//! async runtime is needed.

use std::sync::Arc;
use vitral_view::{FileDialogError, FileDialogRequest, FileDialogResult};
use winit::window::Window;

/// What a dialog answered.
pub(crate) type Answer = FileDialogResult;

/// Shows the dialog over `parent`, calling `answer` once, from another thread, unless it
/// fails to start.
#[cfg(feature = "file-dialogs")]
pub(crate) fn show(
    parent: &Arc<Window>,
    request: FileDialogRequest,
    answer: impl FnOnce(Answer) + Send + 'static,
) -> Result<(), FileDialogError> {
    use std::{future::Future, path::PathBuf, pin::Pin};
    use vitral_view::FileDialogKind;

    let mut dialog = rfd::AsyncFileDialog::new().set_parent(parent.as_ref());
    if !request.title.is_empty() {
        dialog = dialog.set_title(request.title);
    }
    for filter in request.filters {
        dialog = dialog.add_filter(filter.name, &filter.extensions);
    }
    if let Some(directory) = request.directory {
        dialog = dialog.set_directory(directory);
    }
    if let Some(name) = request.file_name {
        dialog = dialog.set_file_name(name);
    }
    type Chosen = Pin<Box<dyn Future<Output = Option<Vec<PathBuf>>> + Send>>;
    let one = |file: Option<rfd::FileHandle>| file.map(|file| vec![file.path().to_path_buf()]);
    // Started here, on the interface's thread.
    let chosen: Chosen = match request.kind {
        FileDialogKind::OpenFile => {
            let future = dialog.pick_file();
            Box::pin(async move { one(future.await) })
        }
        FileDialogKind::OpenFiles => {
            let future = dialog.pick_files();
            Box::pin(async move {
                future
                    .await
                    .map(|files| files.iter().map(|file| file.path().to_path_buf()).collect())
            })
        }
        FileDialogKind::SaveFile => {
            let future = dialog.save_file();
            Box::pin(async move { one(future.await) })
        }
        FileDialogKind::PickFolder => {
            let future = dialog.pick_folder();
            Box::pin(async move { one(future.await) })
        }
        _ => return Err(FileDialogError::Unavailable),
    };
    std::thread::Builder::new()
        .name("vitral-file-dialog".to_owned())
        .spawn(move || {
            let waited = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                pollster::block_on(chosen)
            }));
            answer(waited.map_err(|_| {
                FileDialogError::Failed("the dialog stopped unexpectedly".to_owned())
            }));
        })
        .map(drop)
        .map_err(|error| FileDialogError::Failed(error.to_string()))
}

/// Without the `file-dialogs` feature, no dialog can be shown.
#[cfg(not(feature = "file-dialogs"))]
pub(crate) fn show(
    _parent: &Arc<Window>,
    _request: FileDialogRequest,
    _answer: impl FnOnce(Answer) + Send + 'static,
) -> Result<(), FileDialogError> {
    Err(FileDialogError::Unavailable)
}
