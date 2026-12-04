//! A virtualized grid. The application owns the data and commits edits.

use crate::{
    Binding,
    advanced::{ItemFocus, item},
    look::use_look,
};
use std::rc::Rc;
use vitral_core::Rect;
use vitral_reactive::{Memo, Signal, effect, memo, signal};
use vitral_view::{
    Element, FocusHandle, ItemHeight, Key, Live, NamedKey, Propagation, Role, ScrollHandle,
    Semantics, View, column, container, dynamic, empty, row, text, text_edit, virtual_list,
};

const ROW_HEIGHT: f32 = 48.0;

/// A column's title, width in logical pixels and enabled interactions.
#[derive(Clone, Debug)]
pub struct GridColumn {
    pub title: String,
    pub width: f32,
    pub sortable: bool,
    pub editable: bool,
}

impl GridColumn {
    pub fn new(title: impl Into<String>, width: f32) -> Self {
        Self {
            title: title.into(),
            width,
            sortable: false,
            editable: false,
        }
    }

    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }
}

/// The current column ordering requested of the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridSort {
    pub column: usize,
    pub ascending: bool,
}

type ReadCell<K> = Rc<dyn Fn(&K, usize) -> String>;
type WriteCell<K> = Rc<dyn Fn(&K, usize, &str) -> Result<(), String>>;

/// A virtualized data grid with one selected cell. Row keys must be unique and stable
/// across changes in order. The application supplies all text, including validation errors.
pub fn data_grid<K: Clone + PartialEq + 'static>(
    label: impl Into<String>,
    columns: Vec<GridColumn>,
    rows: impl Fn() -> Vec<K> + 'static,
    selection: impl Into<Binding<Option<(K, usize)>>>,
    read_cell: impl Fn(&K, usize) -> String + 'static,
) -> DataGrid<K> {
    DataGrid {
        label: label.into(),
        columns,
        rows: Rc::new(rows),
        selection: selection.into(),
        read_cell: Rc::new(read_cell),
        sort: None,
        commit: None,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct DataGrid<K> {
    label: String,
    columns: Vec<GridColumn>,
    rows: Rc<dyn Fn() -> Vec<K>>,
    selection: Binding<Option<(K, usize)>>,
    read_cell: ReadCell<K>,
    sort: Option<Binding<Option<GridSort>>>,
    commit: Option<WriteCell<K>>,
}

impl<K: Clone + PartialEq + 'static> DataGrid<K> {
    /// Bind the order to the application. Its rows closure must return keys in that order.
    pub fn sort(mut self, sort: impl Into<Binding<Option<GridSort>>>) -> Self {
        self.sort = Some(sort.into());
        self
    }

    /// Commit a text edit. Return the application-localized error to leave the editor open.
    pub fn on_edit(
        mut self,
        commit: impl Fn(&K, usize, &str) -> Result<(), String> + 'static,
    ) -> Self {
        self.commit = Some(Rc::new(commit));
        self
    }
}

struct Model<K: Clone + 'static> {
    rows: Memo<Vec<K>>,
    columns: Rc<[GridColumn]>,
    selection: Binding<Option<(K, usize)>>,
    read_cell: ReadCell<K>,
    commit: Option<WriteCell<K>>,
    editing: Signal<Option<(K, usize)>>,
    draft: Signal<String>,
    error: Signal<Option<String>>,
    grid_focus: FocusHandle,
    cell_focus: ItemFocus<(K, usize)>,
    editor_focus: FocusHandle,
    scroll: ScrollHandle,
}

impl<K: Clone + PartialEq + 'static> Model<K> {
    fn editable(&self, index: usize) -> bool {
        self.commit.is_some() && self.columns[index].editable
    }

    fn edit(&self, key: K, index: usize) {
        if self.editable(index) {
            self.draft.set((self.read_cell)(&key, index));
            self.error.set(None);
            self.editing.set(Some((key, index)));
            self.editor_focus.focus();
        }
    }

    fn finish(&self, focus: bool) {
        let target = self.editing.get_untracked();
        self.editing.set(None);
        self.error.set(None);
        if focus {
            if let Some((key, index)) =
                target.filter(|(key, _)| self.rows.with(|rows| rows.contains(key)))
            {
                self.cell_focus.request((key, index));
            } else {
                self.grid_focus.focus();
            }
        }
    }

    fn submit(&self, key: &K, index: usize) {
        let Some(commit) = &self.commit else { return };
        let draft = self.draft.get_untracked();
        let result = commit(key, index, &draft);
        if self.editing.is_alive() && self.editing.get_untracked().is_some() {
            match result {
                Ok(()) => self.finish(true),
                Err(error) => self.error.set(Some(error)),
            }
        }
    }

    fn navigate(&self, key: NamedKey) -> Propagation {
        if self.editing.get_untracked().is_some() {
            return Propagation::Continue;
        }
        let previous = self.selection.get();
        let coordinates = self.rows.with(|rows| {
            if rows.is_empty() || self.columns.is_empty() {
                return None;
            }
            let current = previous.as_ref().and_then(|(key, column)| {
                rows.iter()
                    .position(|row| row == key)
                    .map(|index| (index, (*column).min(self.columns.len() - 1)))
            });
            let (row, column) = current.unwrap_or_default();
            let (row, column) = match key {
                NamedKey::Enter | NamedKey::F(2) if current.is_some() => {
                    return Some((rows[row].clone(), row, column, true));
                }
                NamedKey::ArrowUp => (row.saturating_sub(1), column),
                NamedKey::ArrowDown if current.is_some() => ((row + 1).min(rows.len() - 1), column),
                NamedKey::ArrowDown => (0, column),
                NamedKey::ArrowLeft => (row, column.saturating_sub(1)),
                NamedKey::ArrowRight if current.is_some() => {
                    (row, (column + 1).min(self.columns.len() - 1))
                }
                NamedKey::ArrowRight | NamedKey::Home => (row, 0),
                NamedKey::End => (row, self.columns.len() - 1),
                _ => return None,
            };
            Some((rows[row].clone(), row, column, false))
        });
        let Some((key, index, column, edit)) = coordinates else {
            return Propagation::Continue;
        };
        let x = self.columns[..column]
            .iter()
            .map(|column| column.width)
            .sum();
        self.scroll.scroll_into_view(Rect::new(
            x,
            index as f32 * ROW_HEIGHT,
            self.columns[column].width,
            ROW_HEIGHT,
        ));
        if edit {
            self.edit(key, column);
        } else {
            self.cell_focus.request((key.clone(), column));
            self.selection.set(Some((key, column)));
        }
        Propagation::Stop
    }
}

fn header(
    columns: &[GridColumn],
    sort: Option<Binding<Option<GridSort>>>,
    scroll: ScrollHandle,
) -> Element {
    let cells = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let mut semantics = Semantics::new(Role::ColumnHeader)
                .label(column.title.clone())
                .grid_position((0, index));
            let mut content = vec![text(column.title.clone())];
            let mut action = None;
            if let Some(sort) = sort.clone().filter(|_| column.sortable) {
                let status = sort.clone();
                semantics = semantics.sort_ascending(move || {
                    status
                        .get()
                        .filter(|sort| sort.column == index)
                        .map(|sort| sort.ascending)
                });
                let status = sort.clone();
                content.push(
                    text(
                        move || match status.get().filter(|sort| sort.column == index) {
                            Some(GridSort {
                                ascending: true, ..
                            }) => " ↑",
                            Some(_) => " ↓",
                            None => "",
                        },
                    )
                    .semantics_hidden(),
                );
                let change = move || {
                    let ascending = sort
                        .get()
                        .is_none_or(|sort| sort.column != index || !sort.ascending);
                    sort.set(Some(GridSort {
                        column: index,
                        ascending,
                    }));
                };
                action = Some(change);
            }
            let mut cell = row(content).width(column.width).shrink(0.0).clip();
            if let Some(change) = action {
                let click = change.clone();
                cell = cell
                    .focusable()
                    .on_click(move |_| click())
                    .on_key_down(move |event| {
                        if matches!(event.key, Key::Named(NamedKey::Enter | NamedKey::Space)) {
                            change();
                            Propagation::Stop
                        } else {
                            Propagation::Continue
                        }
                    });
            }
            cell.semantics(semantics)
        })
        .collect::<Vec<_>>();
    let width: f32 = columns.iter().map(|column| column.width).sum();
    container(
        row(cells)
            .width(width)
            .shrink(0.0)
            .absolute(move || vitral_layout::Inset {
                left: Some(-scroll.offset().x),
                top: Some(0.0),
                ..Default::default()
            })
            .semantics(Semantics::new(Role::Row)),
    )
    .height(ROW_HEIGHT)
    .shrink(0.0)
    .clip()
}

fn editor<K: Clone + PartialEq + 'static>(model: Rc<Model<K>>, key: K, index: usize) -> Element {
    let error = model.error;
    let keyboard = model.clone();
    let blur = model.clone();
    let blur_key = key.clone();
    let editor = text_edit(model.draft)
        .focus(model.editor_focus)
        .semantics(
            Semantics::new(Role::TextInput)
                .label(model.columns[index].title.clone())
                .invalid(move || error.with(Option::is_some))
                .description(move || error.get().unwrap_or_default()),
        )
        .on_blur(move || {
            if blur.editing.is_alive()
                && blur.editing.get_untracked().as_ref() == Some(&(blur_key.clone(), index))
            {
                blur.finish(false);
            }
        })
        .on_key_down(move |event| {
            match event.key {
                Key::Named(NamedKey::Enter) => keyboard.submit(&key, index),
                Key::Named(NamedKey::Escape) => keyboard.finish(true),
                _ => return Propagation::Continue,
            }
            Propagation::Stop
        });
    column((
        editor,
        dynamic(move || {
            error.get().map_or_else(empty, |message| {
                text(message).semantics(Semantics::new(Role::Alert).live(Live::Assertive))
            })
        }),
    ))
}

fn grid_row<K: Clone + PartialEq + 'static>(model: Rc<Model<K>>, index: usize, key: K) -> Element {
    let look = use_look();
    let cells = model
        .columns
        .iter()
        .enumerate()
        .map(|(column, config)| {
            let browse = model.clone();
            let row_key = key.clone();
            let editing = model.editing;
            let editor_key = row_key.clone();
            let editing = memo(move || {
                editing.with(|edit| {
                    edit.as_ref()
                        .is_some_and(|(key, index)| key == &editor_key && *index == column)
                })
            });
            let body = dynamic(move || {
                if editing.get() {
                    editor(browse.clone(), row_key.clone(), column)
                } else {
                    let read = browse.read_cell.clone();
                    let row_key = row_key.clone();
                    text(move || read(&row_key, column))
                }
            });
            let selection = model.selection.clone();
            let identity = key.clone();
            let selected = move || {
                selection
                    .get()
                    .as_ref()
                    .is_some_and(|(key, index)| key == &identity && *index == column)
            };
            let style = selected.clone();
            let read = model.read_cell.clone();
            let label_key = key.clone();
            let click = model.clone();
            let click_key = key.clone();
            let navigation = model.clone();
            let focus = model.cell_focus.handle((key.clone(), column));
            item(&look.grid_cell, container(body), focus, style)
                .width(config.width)
                .shrink(0.0)
                .clip()
                .focus(focus)
                .tab_stop(false)
                .semantics(
                    Semantics::new(Role::GridCell)
                        .label(config.title.clone())
                        .value(move || read(&label_key, column))
                        .grid_position((index + 1, column))
                        .read_only(!model.editable(column))
                        .selected(selected),
                )
                .on_click(move |event| {
                    if editing.get_untracked() {
                        return;
                    }
                    focus.focus();
                    click.selection.set(Some((click_key.clone(), column)));
                    if click.editing.is_alive() && event.click_count == 2 {
                        click.edit(click_key.clone(), column);
                    }
                })
                .on_key_down(move |event| match event.key {
                    Key::Named(key) => navigation.navigate(key),
                    _ => Propagation::Continue,
                })
        })
        .collect::<Vec<_>>();
    row(cells).semantics(Semantics::new(Role::Row))
}

impl<K: Clone + PartialEq + 'static> View for DataGrid<K> {
    fn into_element(self) -> Element {
        let columns: Rc<[GridColumn]> = self
            .columns
            .into_iter()
            .map(|mut column| {
                column.width = if column.width.is_finite() {
                    column.width.max(1.0)
                } else {
                    1.0
                };
                column
            })
            .collect();
        let width: f32 = columns.iter().map(|column| column.width).sum();
        let rows = memo(move || (self.rows)());
        let model = Rc::new(Model {
            rows,
            columns,
            selection: self.selection,
            read_cell: self.read_cell,
            commit: self.commit,
            editing: signal(None),
            draft: signal(String::new()),
            error: signal(None),
            grid_focus: FocusHandle::new(),
            editor_focus: FocusHandle::new(),
            cell_focus: ItemFocus::new(),
            scroll: ScrollHandle::new(),
        });
        let cleanup = model.clone();
        effect(move || {
            if let Some((key, _)) = cleanup.editing.get()
                && !cleanup.rows.with(|rows| rows.contains(&key))
            {
                cleanup.finish(true);
            }
        });
        let list_model = model.clone();
        let list = virtual_list(
            move || rows.with(Vec::len),
            ItemHeight::Fixed(ROW_HEIGHT),
            move |index| {
                let model = list_model.clone();
                let key = memo(move || rows.with(|rows| rows.get(index).cloned()));
                dynamic(move || {
                    key.get()
                        .map_or_else(empty, |key| grid_row(model.clone(), index, key))
                })
                .width(width)
                .shrink(0.0)
            },
        )
        .handle(model.scroll)
        .horizontal_scroll()
        .into_element()
        .grow(1.0)
        .min_height(0.0);
        let count = model.columns.len();
        column((header(&model.columns, self.sort, model.scroll), list))
            .semantics(
                Semantics::new(Role::Grid)
                    .label(self.label)
                    .grid_size(move || (rows.with(Vec::len) + 1, count)),
            )
            .focus(model.grid_focus)
            .on_key_down(move |event| match event.key {
                Key::Named(key) if model.grid_focus.is_focused() => model.navigate(key),
                _ => Propagation::Continue,
            })
    }
}
