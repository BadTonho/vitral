//! A source browser: a file list, code views with line numbers and highlighting, and a
//! find panel that marks every match, all in panels people drag into place, split, close
//! or float into windows of their own. F6 moves from panel group to panel group.
//!
//! Run with `cargo run -p vitral --example source_browser --features code-view,dock`.
//! Add `syntect` to highlight with full grammars.

use vitral::{
    code_view::{Decoration, KeywordHighlighter, TextPos, code_view},
    dock::{DockLabels, DockLayout, Panel, Zone, dock},
    prelude::*,
};

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Source browser").size(1100.0, 720.0),
            source_browser,
        )
        .run()
}

/// The project shown, built in so the example runs anywhere.
const FILES: [(&str, &str); 3] = [
    (
        "main.rs",
        "// Counts the words of the files named on the command line.\n\
         use std::{collections::HashMap, env, fs};\n\
         \n\
         mod count;\n\
         \n\
         fn main() {\n\
         \x20   let mut totals: HashMap<String, usize> = HashMap::new();\n\
         \x20   for path in env::args().skip(1) {\n\
         \x20       match fs::read_to_string(&path) {\n\
         \x20           Ok(text) => count::add(&text, &mut totals),\n\
         \x20           Err(error) => eprintln!(\"{path}: {error}\"),\n\
         \x20       }\n\
         \x20   }\n\
         \x20   let mut words: Vec<_> = totals.into_iter().collect();\n\
         \x20   words.sort_by(|a, b| b.1.cmp(&a.1));\n\
         \x20   for (word, count) in words.iter().take(10) {\n\
         \x20       println!(\"{count:>6} {word}\");\n\
         \x20   }\n\
         }\n",
    ),
    (
        "count.rs",
        "use std::collections::HashMap;\n\
         \n\
         /// Adds the words of `text` to `totals`, ignoring case.\n\
         pub fn add(text: &str, totals: &mut HashMap<String, usize>) {\n\
         \x20   for word in text.split(|c: char| !c.is_alphanumeric()) {\n\
         \x20       if word.is_empty() {\n\
         \x20           continue;\n\
         \x20       }\n\
         \x20       *totals.entry(word.to_lowercase()).or_insert(0) += 1;\n\
         \x20   }\n\
         }\n\
         \n\
         #[cfg(test)]\n\
         mod tests {\n\
         \x20   #[test]\n\
         \x20   fn counts_ignore_case() {\n\
         \x20       let mut totals = super::HashMap::new();\n\
         \x20       super::add(\"One one TWO\", &mut totals);\n\
         \x20       assert_eq!(totals[\"one\"], 2);\n\
         \x20   }\n\
         }\n",
    ),
    (
        "README.md",
        "# Word count\n\
         \n\
         Counts the words of text files and prints the ten most common.\n\
         \n\
         \tcargo run -- notes.txt letters.txt\n",
    ),
];

fn source(name: &str) -> &'static str {
    FILES
        .iter()
        .find(|(file, _)| *file == name)
        .map_or("", |(_, text)| text)
}

fn labels() -> DockLabels {
    DockLabels {
        panels: "Panels".into(),
        close: "Close".into(),
        resize: "Resize".into(),
        float: "Open in a new window".into(),
        dock: "Put back".into(),
    }
}

fn rust() -> KeywordHighlighter {
    KeywordHighlighter::new([
        "fn", "let", "mut", "use", "mod", "pub", "for", "in", "if", "match", "continue",
    ])
    .types(["String", "HashMap", "Vec", "usize", "str", "char"])
    .line_comment("//")
}

/// Where `query` appears in `text`, line by line.
fn matches(text: &str, query: &str) -> Vec<Decoration> {
    if query.is_empty() {
        return Vec::new();
    }
    let length = query.chars().count();
    text.lines()
        .enumerate()
        .flat_map(|(line, content)| {
            content.match_indices(query).map(move |(byte, _)| {
                let column = content[..byte].chars().count();
                Decoration::new(
                    TextPos::new(line, column),
                    TextPos::new(line, column + length),
                )
            })
        })
        .collect()
}

pub fn source_browser() -> impl View {
    let mut start = DockLayout::new();
    let files = start.add("files", None);
    let editor = start
        .split(files, Zone::Right, ["main.rs", "count.rs"])
        .expect("the files group is docked");
    start.split(editor, Zone::Bottom, ["find"]);
    start.resize(files, 0.22);
    start.resize(editor, 0.7);
    let layout = signal(start);
    let query = signal(String::new());
    // The file find looks in: the first file shown, from the top left.
    let current = signal("main.rs".to_owned());
    effect(move || {
        let shown = layout.with(|layout| {
            layout
                .groups()
                .into_iter()
                .filter_map(|group| layout.group(group)?.active_panel().map(str::to_owned))
                .find(|panel| FILES.iter().any(|(file, _)| file == panel))
        });
        if let Some(shown) = shown
            && shown != current.get_untracked()
        {
            current.set(shown);
        }
    });

    let open = move |name: &'static str| {
        layout.update(|layout| {
            if !layout.activate(name) {
                let near = layout.find("main.rs").or_else(|| layout.find("count.rs"));
                layout.add(name, near);
            }
        })
    };

    let panel = move |id: &str| match id {
        "files" => Panel::new("Files", move || {
            column(
                FILES
                    .iter()
                    .map(|(name, _)| button(*name).on_click(move || open(name)).into_element())
                    .collect::<Vec<_>>(),
            )
            .gap(4.0)
            .padding(8.0)
        }),
        "find" => Panel::new("Find", move || {
            let found = move || {
                let count = matches(source(&current.get()), &query.get()).len();
                format!("{count} matches in {}", current.get())
            };
            column((
                text_field(query)
                    .placeholder("Find in the file")
                    .accessible_label("Find"),
                text(found),
            ))
            .gap(8.0)
            .padding(8.0)
        }),
        file => {
            let name = file.to_owned();
            Panel::new(file, move || {
                let text = source(&name);
                let rust_file = name.ends_with(".rs");
                let marked = name.clone();
                let view = code_view(text)
                    .accessible_label(name.clone())
                    .decorations(move || {
                        if current.get() == marked {
                            matches(text, &query.get())
                        } else {
                            Vec::new()
                        }
                    });
                let view = if rust_file {
                    view.highlighter(rust())
                } else {
                    view
                };
                view.into_element().grow(1.0)
            })
            .closable(true)
        }
    };

    column(dock(layout, labels(), panel).into_element().grow(1.0))
        .padding(8.0)
        .grow(1.0)
}
