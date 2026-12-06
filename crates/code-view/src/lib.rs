//! A read-only code view for Vitral.
//!
//! [`code_view`] shows code or other monospaced text with line numbers, building only the
//! lines in view, so it handles texts of any length. The text can be selected and copied
//! with the mouse and the keyboard, marked with [`Decoration`]s such as search matches,
//! and colored by a [`Highlighter`]: the simple [`KeywordHighlighter`], your own, or, with
//! the `syntect` feature, `SyntectHighlighter` with Sublime Text grammars for many
//! languages. Colors come from the theme's data colors, which read in every mode.

mod document;
mod highlight;
#[cfg(feature = "syntect")]
mod syntect;
mod view;

pub use document::{Document, Selection, TextPos};
pub use highlight::{Highlighter, KeywordHighlighter, Token, TokenKind, token_color};
#[cfg(feature = "syntect")]
pub use syntect::SyntectHighlighter;
pub use view::{CodeText, CodeView, CodeViewHandle, Decoration, code_view};
