//! Highlighting with Sublime Text grammars, through syntect.

use crate::highlight::{Highlighter, Token, TokenKind};
use std::sync::OnceLock;
use syntect::{
    parsing::{ParseState, Scope, ScopeStack, SyntaxSet},
    util::LinesWithEndings,
};

/// The grammars syntect ships, loaded once.
fn defaults() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

/// Highlights one language with the grammars syntect ships, such as Rust, Python, C, Go,
/// JavaScript, HTML, JSON, YAML and many more. Its scopes are mapped to [`TokenKind`]s, so
/// the colors follow the theme.
///
/// ```
/// use vitral_code_view::{Highlighter, SyntectHighlighter, TokenKind};
///
/// let rust = SyntectHighlighter::for_extension("rs").unwrap();
/// let tokens = rust.highlight("fn main() {}");
/// assert!(tokens.iter().any(|token| token.kind == TokenKind::Function));
/// ```
#[derive(Clone, Debug)]
pub struct SyntectHighlighter {
    syntaxes: &'static SyntaxSet,
    name: String,
}

impl SyntectHighlighter {
    /// The language of files ending in `extension`, such as `"rs"` or `"py"`.
    pub fn for_extension(extension: &str) -> Option<Self> {
        let syntaxes = defaults();
        syntaxes
            .find_syntax_by_extension(extension)
            .map(|syntax| Self {
                syntaxes,
                name: syntax.name.clone(),
            })
    }

    /// The language named `name`, such as `"Rust"` or `"Python"`.
    pub fn for_name(name: &str) -> Option<Self> {
        let syntaxes = defaults();
        syntaxes.find_syntax_by_name(name).map(|syntax| Self {
            syntaxes,
            name: syntax.name.clone(),
        })
    }

    /// The names of every language available.
    pub fn languages() -> Vec<String> {
        defaults()
            .syntaxes()
            .iter()
            .map(|syntax| syntax.name.clone())
            .collect()
    }
}

/// The kind of the innermost scope that means something. Comments and strings win over
/// what is inside them, such as the punctuation that opens them.
fn kind_of(stack: &ScopeStack) -> TokenKind {
    let scopes = stack.as_slice();
    for whole in [TokenKind::Comment, TokenKind::String] {
        if scopes
            .iter()
            .any(|scope| kind_of_scope(*scope) == Some(whole))
        {
            return whole;
        }
    }
    for scope in scopes.iter().rev() {
        if let Some(kind) = kind_of_scope(*scope) {
            return kind;
        }
    }
    TokenKind::Plain
}

fn kind_of_scope(scope: Scope) -> Option<TokenKind> {
    let name = scope.build_string();
    let starts = |prefix: &str| name == prefix || name.starts_with(&format!("{prefix}."));
    Some(if starts("comment") {
        TokenKind::Comment
    } else if starts("string") {
        TokenKind::String
    } else if starts("constant.numeric") {
        TokenKind::Number
    } else if starts("constant") {
        TokenKind::Constant
    } else if starts("entity.name.function")
        || starts("support.function")
        || starts("variable.function")
        || starts("meta.function-call")
    {
        TokenKind::Function
    } else if starts("entity.name.type")
        || starts("entity.name.class")
        || starts("entity.name.struct")
        || starts("entity.name.enum")
        || starts("support.type")
        || starts("support.class")
    {
        TokenKind::Type
    } else if starts("keyword.operator") {
        TokenKind::Operator
    } else if starts("keyword") || starts("storage") {
        TokenKind::Keyword
    } else if starts("entity.other.attribute-name")
        || starts("meta.attribute")
        || starts("meta.annotation")
        || starts("entity.name.tag")
    {
        TokenKind::Attribute
    } else if starts("punctuation") {
        TokenKind::Punctuation
    } else if starts("variable") {
        TokenKind::Variable
    } else {
        return None;
    })
}

impl Highlighter for SyntectHighlighter {
    fn highlight(&self, text: &str) -> Vec<Token> {
        let Some(syntax) = self.syntaxes.find_syntax_by_name(&self.name) else {
            return Vec::new();
        };
        let mut state = ParseState::new(syntax);
        let mut stack = ScopeStack::new();
        let mut tokens: Vec<Token> = Vec::new();
        let mut push = |range: std::ops::Range<usize>, kind: TokenKind| {
            if range.is_empty() || kind == TokenKind::Plain {
                return;
            }
            match tokens.last_mut() {
                Some(last) if last.kind == kind && last.range.end == range.start => {
                    last.range.end = range.end;
                }
                _ => tokens.push(Token::new(range, kind)),
            }
        };
        let mut line_start = 0;
        for line in LinesWithEndings::from(text) {
            // A grammar that fails leaves the rest of the text plain.
            let Ok(operations) = state.parse_line(line, self.syntaxes) else {
                break;
            };
            // Tokens stop before the line break.
            let content = line.trim_end_matches(['\n', '\r']).len();
            let mut at = 0;
            for (position, operation) in operations {
                let end = position.min(content);
                if end > at {
                    push(line_start + at..line_start + end, kind_of(&stack));
                }
                at = at.max(end);
                if stack.apply(&operation).is_err() {
                    return tokens;
                }
            }
            if content > at {
                push(line_start + at..line_start + content, kind_of(&stack));
            }
            line_start += line.len();
        }
        tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_has_keywords_functions_strings_and_comments() {
        let rust = SyntectHighlighter::for_extension("rs").unwrap();
        let text = "// note\nfn main() {\n    let s = \"hi\";\n}\n";
        let found: Vec<(&str, TokenKind)> = rust
            .highlight(text)
            .into_iter()
            .map(|token| (&text[token.range], token.kind))
            .collect();
        assert!(
            found.contains(&("// note", TokenKind::Comment)),
            "{found:?}"
        );
        assert!(found.contains(&("fn", TokenKind::Keyword)), "{found:?}");
        assert!(found.contains(&("main", TokenKind::Function)), "{found:?}");
        assert!(
            found
                .iter()
                .any(|(text, kind)| text.contains("hi") && *kind == TokenKind::String)
        );
        assert!(SyntectHighlighter::for_extension("no-such-language").is_none());
        assert!(
            SyntectHighlighter::languages()
                .iter()
                .any(|name| name == "Python")
        );
    }
}
