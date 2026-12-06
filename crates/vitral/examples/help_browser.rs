//! A help center: topics on the left, the article in a web page on the right. The page and
//! the application talk both ways: links in the article open other topics through
//! `window.ipc.postMessage`, and the search field highlights words in the page with a
//! script.
//!
//! Open the "View" menu over the page to see it step aside while the menu covers it.
//!
//! Run with `cargo run -p vitral --example help_browser --features webview`.

use vitral::{
    prelude::*,
    webview::{WebView, WebViewExtension, webview},
};

fn main() -> vitral::Result {
    App::new()
        .extension(WebViewExtension::new())
        .window(
            WindowOptions::new("Help Center").size(900.0, 600.0),
            help_center,
        )
        .on_error(|error| eprintln!("{error}"))
        .run()
}

struct Topic {
    id: &'static str,
    title: &'static str,
    body: &'static str,
}

const TOPICS: [Topic; 3] = [
    Topic {
        id: "start",
        title: "Getting started",
        body: "<p>Create a project from the <b>File</b> menu, then add your first item.</p>\
               <p>Next, read about <a href='#' data-topic='sync'>syncing</a>.</p>",
    },
    Topic {
        id: "sync",
        title: "Syncing",
        body: "<p>Items sync every five minutes while you are online.</p>\
               <p>Problems? See <a href='#' data-topic='trouble'>troubleshooting</a>.</p>",
    },
    Topic {
        id: "trouble",
        title: "Troubleshooting",
        body: "<p>Check your connection, then sync again from the toolbar.</p>\
               <p>Back to <a href='#' data-topic='start'>getting started</a>.</p>",
    },
];

/// Links with a `data-topic` ask the application to open that topic.
const LINK_SCRIPT: &str = "document.addEventListener('click', function (event) {\
    var link = event.target.closest('[data-topic]');\
    if (link) { event.preventDefault(); window.ipc.postMessage('topic:' + link.dataset.topic); }\
});";

fn article(topic: &Topic, dark: bool) -> String {
    let (background, color, link) = if dark {
        ("#1f2329", "#e6e8eb", "#7ab4ff")
    } else {
        ("#ffffff", "#1f2329", "#2257c7")
    };
    format!(
        "<!doctype html><html><head><meta charset='utf-8'><title>{title}</title>\
         <style>body{{font-family:system-ui,sans-serif;margin:32px;line-height:1.6;\
         background:{background};color:{color}}}a{{color:{link}}}mark{{border-radius:3px}}</style>\
         </head><body><h1>{title}</h1>{body}</body></html>",
        title = topic.title,
        body = topic.body,
    )
}

fn help_center() -> impl View {
    let current = signal("start");
    let query = signal(String::new());
    let dark = signal(false);
    let page = WebView::html(article(&TOPICS[0], false)).initialization_script(LINK_SCRIPT);
    page.on_message(move |message| {
        // The page is outside input: only known topics are accepted.
        if let Some(id) = message.strip_prefix("topic:")
            && let Some(topic) = TOPICS.iter().find(|topic| topic.id == id)
        {
            current.set(topic.id);
        }
    });
    {
        let page = page.clone();
        effect(move || {
            let id = current.get();
            let topic = TOPICS
                .iter()
                .find(|topic| topic.id == id)
                .unwrap_or(&TOPICS[0]);
            page.load_html(article(topic, dark.get()));
        });
    }
    let highlight = {
        let page = page.clone();
        move |text: &str| {
            // Passed as a JSON string, so the page sees it as text, never as code.
            let words = format!("{text:?}");
            page.eval(format!(
                "(function(w){{document.querySelectorAll('mark').forEach(function(m){{\
                 m.replaceWith(document.createTextNode(m.textContent));}});\
                 if(!w)return;var walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);\
                 var nodes=[];while(walker.nextNode())nodes.push(walker.currentNode);\
                 nodes.forEach(function(n){{var i=n.data.toLowerCase().indexOf(w.toLowerCase());\
                 if(i<0)return;var r=document.createRange();r.setStart(n,i);r.setEnd(n,i+w.length);\
                 r.surroundContents(document.createElement('mark'));}});}})({words})"
            ));
        }
    };
    let status = page.clone();
    let menu_page = page.clone();
    column((
        row((
            text("Help Center").font_size(18.0).grow(1.0),
            text_field(query)
                .placeholder("Highlight a word")
                .on_submit(highlight),
            menu_button("View", move || {
                Menu::new()
                    .item(MenuItem::checkbox("Dark article", dark))
                    .separator()
                    .item(MenuItem::new("Reload").on_select({
                        let page = menu_page.clone();
                        move || page.reload()
                    }))
            }),
        ))
        .gap(12.0)
        .padding(12.0)
        .align_items(Align::Center),
        row((
            column(
                TOPICS
                    .iter()
                    .map(|topic| {
                        let id = topic.id;
                        button(topic.title).on_click(move || current.set(id))
                    })
                    .collect::<Vec<_>>(),
            )
            .gap(6.0)
            .padding(12.0)
            .width(200.0),
            webview(&page)
                .grow(1.0)
                .background(Color::from_hex("#e9ecef").unwrap()),
        ))
        .grow(1.0),
        text(move || match status.error() {
            Some(error) => error.to_string(),
            None if status.is_loading() => "Loading…".to_owned(),
            None => status.title(),
        })
        .font_size(12.0)
        .padding(8.0),
    ))
    .grow(1.0)
}
