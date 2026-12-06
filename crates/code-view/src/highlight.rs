//! Syntax highlighting: what kind of token each stretch of text is.

use std::ops::Range;
use vitral_core::Color;
use vitral_theme::Theme;

/// What a stretch of code is, for its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TokenKind {
    Keyword,
    String,
    Number,
    Comment,
    Function,
    Type,
    /// Named constants and literals such as `true`.
    Constant,
    /// Attributes, annotations, decorators and markup tags.
    Attribute,
    Operator,
    Punctuation,
    Variable,
    /// Text with no special meaning.
    Plain,
}

/// A stretch of the text, by byte offsets, and its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub range: Range<usize>,
    pub kind: TokenKind,
}

impl Token {
    pub fn new(range: Range<usize>, kind: TokenKind) -> Self {
        Self { range, kind }
    }
}

/// Finds the tokens of a text. It runs again whenever the text changes, over the whole
/// text, so tokens that span lines, such as block comments, are found.
///
/// Return tokens in order and without overlaps; text between them is plain.
pub trait Highlighter: 'static {
    fn highlight(&self, text: &str) -> Vec<Token>;
}

impl<F: Fn(&str) -> Vec<Token> + 'static> Highlighter for F {
    fn highlight(&self, text: &str) -> Vec<Token> {
        self(text)
    }
}

/// The color of `kind` in `theme`, from the theme's data colors, which read on its
/// surface in every mode.
pub fn token_color(kind: TokenKind, theme: &Theme) -> Color {
    let colors = &theme.colors;
    match kind {
        TokenKind::Keyword => colors.data[3],
        TokenKind::String => colors.data[2],
        TokenKind::Number | TokenKind::Constant => colors.data[1],
        TokenKind::Comment => colors.muted_text,
        TokenKind::Function => colors.data[0],
        TokenKind::Type => colors.data[6],
        TokenKind::Attribute => colors.data[4],
        TokenKind::Operator | TokenKind::Punctuation | TokenKind::Variable | TokenKind::Plain => {
            colors.text
        }
    }
}

/// A simple highlighter for languages of the C family and many others: keywords, types
/// and constants from lists, strings, numbers, line and block comments, and names before
/// `(` as functions. It knows no grammar; use the `syntect` feature for full grammars.
///
/// ```
/// use vitral_code_view::{KeywordHighlighter, Highlighter, TokenKind};
///
/// let rust = KeywordHighlighter::new(["fn", "let", "if", "else", "return"])
///     .types(["String", "Vec", "u32"])
///     .constants(["true", "false", "None"])
///     .line_comment("//")
///     .block_comment("/*", "*/");
/// let tokens = rust.highlight("let n: u32 = 7; // seven");
/// assert_eq!(tokens[0].kind, TokenKind::Keyword);
/// ```
#[derive(Clone, Debug, Default)]
pub struct KeywordHighlighter {
    keywords: Vec<String>,
    types: Vec<String>,
    constants: Vec<String>,
    line_comment: Option<String>,
    block_comment: Option<(String, String)>,
    quotes: Vec<char>,
}

impl KeywordHighlighter {
    pub fn new<S: Into<String>>(keywords: impl IntoIterator<Item = S>) -> Self {
        Self {
            keywords: keywords.into_iter().map(Into::into).collect(),
            quotes: vec!['"', '\''],
            ..Self::default()
        }
    }

    pub fn types<S: Into<String>>(mut self, types: impl IntoIterator<Item = S>) -> Self {
        self.types = types.into_iter().map(Into::into).collect();
        self
    }

    pub fn constants<S: Into<String>>(mut self, constants: impl IntoIterator<Item = S>) -> Self {
        self.constants = constants.into_iter().map(Into::into).collect();
        self
    }

    /// What starts a comment that runs to the end of the line, such as `//` or `#`.
    pub fn line_comment(mut self, start: impl Into<String>) -> Self {
        self.line_comment = Some(start.into());
        self
    }

    /// What starts and ends a comment that may span lines, such as `/*` and `*/`.
    pub fn block_comment(mut self, start: impl Into<String>, end: impl Into<String>) -> Self {
        self.block_comment = Some((start.into(), end.into()));
        self
    }

    /// The characters that open and close strings: `"` and `'` by default.
    pub fn quotes(mut self, quotes: impl IntoIterator<Item = char>) -> Self {
        self.quotes = quotes.into_iter().collect();
        self
    }
}

impl Highlighter for KeywordHighlighter {
    fn highlight(&self, text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let bytes = text.as_bytes();
        let mut at = 0;
        while at < text.len() {
            let rest = &text[at..];
            if let Some(start) = &self.line_comment
                && !start.is_empty()
                && rest.starts_with(start.as_str())
            {
                let end = rest.find(['\n', '\r']).map_or(text.len(), |end| at + end);
                tokens.push(Token::new(at..end, TokenKind::Comment));
                at = end;
                continue;
            }
            if let Some((start, finish)) = &self.block_comment
                && !start.is_empty()
                && rest.starts_with(start.as_str())
            {
                let after = at + start.len();
                let end = text[after..]
                    .find(finish.as_str())
                    .map_or(text.len(), |end| after + end + finish.len());
                tokens.push(Token::new(at..end, TokenKind::Comment));
                at = end;
                continue;
            }
            let Some(character) = rest.chars().next() else {
                break;
            };
            if self.quotes.contains(&character) {
                let end = string_end(text, at, character);
                tokens.push(Token::new(at..end, TokenKind::String));
                at = end;
                continue;
            }
            if character.is_ascii_digit() {
                let end = rest
                    .find(|next: char| {
                        !(next.is_ascii_alphanumeric() || next == '.' || next == '_')
                    })
                    .map_or(text.len(), |end| at + end);
                tokens.push(Token::new(at..end, TokenKind::Number));
                at = end;
                continue;
            }
            if character.is_alphabetic() || character == '_' {
                let end = rest
                    .find(|next: char| !(next.is_alphanumeric() || next == '_'))
                    .map_or(text.len(), |end| at + end);
                let word = &text[at..end];
                let kind = if self.keywords.iter().any(|keyword| keyword == word) {
                    Some(TokenKind::Keyword)
                } else if self.types.iter().any(|name| name == word) {
                    Some(TokenKind::Type)
                } else if self.constants.iter().any(|name| name == word) {
                    Some(TokenKind::Constant)
                } else if bytes.get(end) == Some(&b'(') {
                    Some(TokenKind::Function)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    tokens.push(Token::new(at..end, kind));
                }
                at = end;
                continue;
            }
            at += character.len_utf8();
        }
        tokens
    }
}

/// Where the string opened by `quote` at `start` ends: after its closing quote, at the end
/// of its line when it is not closed there, or at the end of the text.
fn string_end(text: &str, start: usize, quote: char) -> usize {
    let body = start + quote.len_utf8();
    let mut escaped = false;
    for (offset, next) in text[body..].char_indices() {
        if next == '\n' || next == '\r' {
            return body + offset;
        }
        if escaped {
            escaped = false;
        } else if next == '\\' {
            escaped = true;
        } else if next == quote {
            return body + offset + next.len_utf8();
        }
    }
    text.len()
}

/// The tokens of each line, with ranges within the line, from tokens of the whole text.
/// Tokens that span lines are cut at each line's ends.
pub(crate) fn split_by_line(
    tokens: &[Token],
    lines: &[Range<usize>],
) -> Vec<Vec<(Range<usize>, TokenKind)>> {
    let mut result: Vec<Vec<(Range<usize>, TokenKind)>> = vec![Vec::new(); lines.len()];
    let mut line = 0;
    for token in tokens {
        while line < lines.len() && lines[line].end < token.range.start {
            line += 1;
        }
        let mut current = line;
        while current < lines.len()
            && lines[current].start < token.range.end.max(token.range.start + 1)
        {
            let range = &lines[current];
            let start = token.range.start.max(range.start);
            let end = token.range.end.min(range.end);
            if start < end {
                result[current].push((start - range.start..end - range.start, token.kind));
            }
            current += 1;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(highlighter: &KeywordHighlighter, text: &str) -> Vec<(String, TokenKind)> {
        highlighter
            .highlight(text)
            .into_iter()
            .map(|token| (text[token.range].to_owned(), token.kind))
            .collect()
    }

    fn rust() -> KeywordHighlighter {
        KeywordHighlighter::new(["fn", "let", "return"])
            .types(["u32"])
            .constants(["true"])
            .line_comment("//")
            .block_comment("/*", "*/")
    }

    #[test]
    fn keywords_strings_numbers_and_comments() {
        let found = kinds(
            &rust(),
            "fn add(a: u32) { let s = \"a\\\"b\"; return 0x1F; } // done",
        );
        assert_eq!(
            found,
            vec![
                ("fn".into(), TokenKind::Keyword),
                ("add".into(), TokenKind::Function),
                ("u32".into(), TokenKind::Type),
                ("let".into(), TokenKind::Keyword),
                ("\"a\\\"b\"".into(), TokenKind::String),
                ("return".into(), TokenKind::Keyword),
                ("0x1F".into(), TokenKind::Number),
                ("// done".into(), TokenKind::Comment),
            ]
        );
    }

    #[test]
    fn block_comments_and_open_strings_end_where_they_must() {
        assert_eq!(
            kinds(&rust(), "a /* one\ntwo */ true"),
            vec![
                ("/* one\ntwo */".into(), TokenKind::Comment),
                ("true".into(), TokenKind::Constant),
            ]
        );
        assert_eq!(
            kinds(&rust(), "\"open\nlet"),
            vec![
                ("\"open".into(), TokenKind::String),
                ("let".into(), TokenKind::Keyword),
            ]
        );
        assert_eq!(
            kinds(&rust(), "/* never ends"),
            vec![("/* never ends".into(), TokenKind::Comment)]
        );
        assert_eq!(kinds(&rust(), "'é"), vec![("'é".into(), TokenKind::String)]);
    }

    #[test]
    fn tokens_are_cut_into_lines() {
        let text = "a /* x\ny */ b";
        let tokens = rust().highlight(text);
        let lines = vec![0..6, 7..13];
        let split = split_by_line(&tokens, &lines);
        assert_eq!(split[0], vec![(2..6, TokenKind::Comment)]);
        assert_eq!(split[1], vec![(0..4, TokenKind::Comment)]);
    }
}
