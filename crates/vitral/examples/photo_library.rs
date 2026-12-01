//! A small photo library in Vitral's Glass variant: menus and context menus, a popover,
//! dialogs, toasts, a window for each opened photo, the system's file dialog and an
//! animated total.
//!
//! Run with `cargo run -p vitral --example photo_library --features file-dialogs`.
//! Without the feature, asking for a file reports that dialogs are unavailable.

use std::time::Duration;
use vitral::layout::LayoutStyle;
use vitral::prelude::*;
use vitral::theme::Layer;

fn main() -> vitral::Result {
    App::new()
        .theme(ThemeChoice::FollowSystem(Variant::Glass))
        .window(
            WindowOptions::new("Photo library").size(760.0, 560.0),
            photo_library,
        )
        .run()
}

#[derive(Clone, PartialEq)]
struct Photo {
    id: u32,
    name: String,
    /// The two colors of its made-up picture.
    colors: [u8; 2],
    favorite: bool,
}

#[derive(Clone, Copy)]
struct Library {
    photos: Signal<Vec<Photo>>,
    only_favorites: Signal<bool>,
    next: Signal<u32>,
}

impl Library {
    fn new() -> Self {
        let photos = ["Harbor", "Old town", "Dunes", "Orchard", "Lighthouse"]
            .iter()
            .enumerate()
            .map(|(index, name)| Photo {
                id: index as u32,
                name: (*name).to_owned(),
                colors: [(index * 51) as u8, (255 - index * 43) as u8],
                favorite: index % 2 == 0,
            })
            .collect::<Vec<_>>();
        Self {
            next: signal(photos.len() as u32),
            photos: signal(photos),
            only_favorites: signal(false),
        }
    }

    fn add(self, name: String) {
        let id = self.next.get_untracked();
        self.next.set(id + 1);
        self.photos.update(|photos| {
            photos.push(Photo {
                id,
                name,
                colors: [(id * 67 % 256) as u8, (id * 131 % 256) as u8],
                favorite: false,
            });
        });
    }

    fn change(self, id: u32, change: impl FnOnce(&mut Photo)) {
        self.photos.update(|photos| {
            if let Some(photo) = photos.iter_mut().find(|photo| photo.id == id) {
                change(photo);
            }
        });
    }

    fn shown(self) -> Vec<Photo> {
        let only_favorites = self.only_favorites.get();
        self.photos.with(|photos| {
            photos
                .iter()
                .filter(|photo| !only_favorites || photo.favorite)
                .cloned()
                .collect()
        })
    }
}

/// A picture made here, so the example needs no files: stripes between two hues.
fn picture(colors: [u8; 2]) -> Bitmap {
    let (width, height) = (160_u32, 100_u32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let stripe = (x + y * 2) / 24 % 2 == 0;
            let across = (x * 255 / width) as u8;
            pixels.extend_from_slice(&[
                colors[0].wrapping_add(across / 3),
                if stripe { 200 } else { 80 },
                colors[1],
                255,
            ]);
        }
    }
    Bitmap::from_rgba8(width, height, pixels).expect("the pixels match the size")
}

/// What a card's menus do to its photo.
fn photo_menu(
    library: Library,
    photo: Photo,
    renaming: Signal<Option<u32>>,
    deleting: Signal<Option<u32>>,
) -> impl Fn() -> Menu + 'static {
    let windows = use_windows();
    move || {
        let windows = windows.clone();
        let (id, name, colors) = (photo.id, photo.name.clone(), photo.colors);
        let favorite = Binding::new(
            move || {
                library
                    .photos
                    .with(|photos| photos.iter().any(|photo| photo.id == id && photo.favorite))
            },
            move |favorite| library.change(id, |photo| photo.favorite = favorite),
        );
        Menu::new()
            .item(MenuItem::new("Open in a window").on_select(move || {
                let name = name.clone();
                windows.open(
                    WindowOptions::new(name.clone()).size(420.0, 320.0),
                    move || viewer(name, colors),
                );
            }))
            .item(MenuItem::checkbox("Favorite", favorite))
            .separator()
            .item(MenuItem::new("Rename…").on_select(move || renaming.set(Some(id))))
            .item(MenuItem::new("Delete…").on_select(move || deleting.set(Some(id))))
    }
}

/// The window that shows one photo.
fn viewer(name: String, colors: [u8; 2]) -> impl View {
    let window = use_window();
    column((
        image(picture(colors))
            .fit(Fit::Cover)
            .accessible_label(name)
            .grow(1.0),
        button("Close").on_click(move || window.close()),
    ))
    .gap(12.0)
    .padding(16.0)
    .grow(1.0)
}

fn card(
    library: Library,
    photo: Photo,
    renaming: Signal<Option<u32>>,
    deleting: Signal<Option<u32>>,
) -> Element {
    let theme = use_theme();
    let hovered = Interaction::new();
    let label = format!("{}{}", if photo.favorite { "★ " } else { "" }, photo.name);
    let actions = photo_menu(library, photo.clone(), renaming, deleting);
    let again = photo_menu(library, photo.clone(), renaming, deleting);
    let content = column((
        image(picture(photo.colors))
            .corner_radius(8.0)
            .accessible_label(photo.name.clone()),
        row((
            container(text(label)).grow(1.0),
            menu_button("More", actions)
                .emphasis(Emphasis::Subtle)
                .accessible_label(format!("Actions for {}", photo.name)),
        ))
        .align_items(Align::Center),
    ))
    .gap(6.0)
    .padding(8.0)
    .width(Length::Px(176.0))
    .corner_radius(12.0)
    .background(move || theme.get().colors.raised_surface)
    .interaction(hovered)
    .transition(move || {
        let motion = theme.get().motion;
        Some(Transition::eased(motion.fast, motion.standard))
    })
    .offset(move || Point::new(0.0, if hovered.is_hovered() { -4.0 } else { 0.0 }))
    .shadow(move || {
        theme
            .get()
            .elevation
            .shadow(if hovered.is_hovered() { 3 } else { 1 })
    });
    context_menu(content, again).accessible_label(format!("Actions for {}", photo.name))
}

pub fn photo_library() -> impl View {
    let theme = use_theme();
    let library = Library::new();
    let toasts = toaster();
    let files = use_file_dialog();
    let renaming = signal(None::<u32>);
    let deleting = signal(None::<u32>);
    let new_name = signal(String::new());
    let rename_open = signal(false);
    let delete_open = signal(false);
    let filter_open = signal(false);
    // The dialogs follow which photo is being renamed or deleted.
    effect(move || {
        if let Some(id) = renaming.get() {
            let name = library.photos.with_untracked(|photos| {
                photos
                    .iter()
                    .find(|photo| photo.id == id)
                    .map(|photo| photo.name.clone())
            });
            new_name.set(name.unwrap_or_default());
        }
        rename_open.set(renaming.get().is_some());
    });
    effect(move || delete_open.set(deleting.get().is_some()));

    let add_file = move || {
        files
            .clone()
            .title("Add a picture")
            .filter("Pictures", ["png", "jpg", "jpeg"])
            .open_file(move |result| match result {
                Ok(Some(path)) => {
                    let name = path
                        .file_stem()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    library.add(name);
                    toasts.show(
                        Toast::new("Picture added")
                            .kind(ToastKind::Success)
                            .close_button("Close"),
                    );
                }
                Ok(None) => {}
                Err(error) => {
                    toasts.show(
                        Toast::new(error.to_string())
                            .kind(ToastKind::Error)
                            .close_button("Close"),
                    );
                }
            });
    };
    let total = animated(
        move || library.shown().len() as f32,
        move || {
            let motion = theme.get_untracked().motion;
            Transition::eased(motion.slow, motion.standard)
        },
    );

    let toolbar = row((
        menu_button("Library", move || {
            let add = add_file.clone();
            Menu::new()
                .item(MenuItem::new("Add from a file…").on_select(add))
                .item(
                    MenuItem::new("Add a sample")
                        .on_select(move || library.add("Sample".to_owned())),
                )
        }),
        popover(
            filter_open,
            button("Filter").on_click(move || filter_open.update(|open| *open = !*open)),
            move || switch(library.only_favorites, "Only favorites"),
        )
        .accessible_label("Filter"),
        empty().grow(1.0),
        text(move || format!("{:.0} photos", total.get())),
    ))
    .gap(12.0)
    .padding(12.0)
    .align_items(Align::Center)
    // A translucent bar: the cards scroll under it, blurred.
    .material(move || theme.get().materials.get(Layer::Raised))
    .corner_radius(12.0)
    .absolute(Inset {
        top: Some(12.0),
        left: Some(12.0),
        right: Some(12.0),
        bottom: None,
    });

    let cards = for_each(
        move || library.shown(),
        |photo| (photo.id, photo.name.clone(), photo.favorite),
        move |photo| card(library, photo, renaming, deleting),
    )
    .layout(LayoutStyle::row())
    .wrap()
    .align_items(Align::Start)
    .gap(16.0)
    .padding(Edges {
        top: 84.0,
        right: 24.0,
        bottom: 24.0,
        left: 24.0,
    });

    column((
        // A column gives the cards the window's width to wrap in.
        column(cards).grow(1.0).scroll(ScrollAxes::Vertical),
        toolbar,
        dialog(rename_open, "Rename photo", move || {
            column((
                text_field(new_name).accessible_label("New name"),
                row((
                    button("Cancel").on_click(move || renaming.set(None)),
                    button("Rename")
                        .emphasis(Emphasis::Primary)
                        .on_click(move || {
                            if let Some(id) = renaming.get_untracked() {
                                let name = new_name.get_untracked();
                                library.change(id, |photo| photo.name = name);
                            }
                            renaming.set(None);
                        }),
                ))
                .gap(8.0)
                .justify(Justify::End),
            ))
            .gap(16.0)
        })
        .on_dismiss(move |_| renaming.set(None)),
        dialog(delete_open, "Delete this photo?", move || {
            column((
                text("You can undo this for a few seconds."),
                row((
                    button("Cancel").on_click(move || deleting.set(None)),
                    button("Delete")
                        .emphasis(Emphasis::Danger)
                        .on_click(move || {
                            let Some(id) = deleting.get_untracked() else {
                                return;
                            };
                            let removed = library.photos.with_untracked(|photos| {
                                photos.iter().find(|photo| photo.id == id).cloned()
                            });
                            library
                                .photos
                                .update(|photos| photos.retain(|photo| photo.id != id));
                            deleting.set(None);
                            if let Some(photo) = removed {
                                toasts.show(
                                    Toast::new(format!("Deleted {}", photo.name))
                                        .duration(Duration::from_secs(8))
                                        .action("Undo", move || {
                                            let photo = photo.clone();
                                            library.photos.update(|photos| photos.push(photo));
                                        }),
                                );
                            }
                        }),
                ))
                .gap(8.0)
                .justify(Justify::End),
            ))
            .gap(16.0)
        })
        .alert()
        .on_dismiss(move |_| deleting.set(None)),
        toast_host(toasts),
    ))
    .grow(1.0)
}
