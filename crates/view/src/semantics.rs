//! What assistive technologies, such as screen readers, are told about an interface: the
//! role, name, state and value of each element.
//!
//! Text, editable text and scroll containers describe themselves. Components describe the
//! rest with [`Element::semantics`](crate::Element::semantics). The framework supplies no
//! words of its own: names come from the interface's text or from the application.
//!
//! [`ViewTree::semantics`](crate::ViewTree::semantics) lists the result as a
//! [`SemanticTree`], which the platform layer hands to the operating system, and
//! [`ViewTree::perform_semantic_action`](crate::ViewTree::perform_semantic_action) carries
//! out what an assistive technology asks for.

use crate::{
    control::ElementRef,
    prop::{IntoProp, IntoText, Prop},
    tree::ElementId,
};
use std::ops::Range;
use vitral_core::Rect;

/// What an element is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    Window,
    /// A group of related elements, or an element with no more specific role.
    Group,
    /// Text.
    Label,
    Button,
    CheckBox,
    RadioGroup,
    RadioButton,
    Switch,
    Slider,
    TextInput,
    MultilineTextInput,
    PasswordInput,
    /// A number that can be typed or stepped up and down.
    SpinButton,
    /// A control showing the chosen one of a list of options.
    ComboBox,
    ListBox,
    ListBoxOption,
    Grid,
    Row,
    ColumnHeader,
    GridCell,
    Tree,
    TreeItem,
    TabList,
    Tab,
    TabPanel,
    Splitter,
    ProgressIndicator,
    Image,
    /// Content that stands on its own and is described as a whole, such as a chart; its
    /// label and description say what it shows.
    Figure,
    /// A body of text read as a document, such as a code view.
    Document,
    ScrollView,
    /// A list of commands that floats over the interface.
    Menu,
    MenuItem,
    /// A command that turns something on and off.
    MenuItemCheckBox,
    /// One of a set of commands of which one is chosen.
    MenuItemRadio,
    /// A line between groups, such as in a menu.
    Separator,
    /// A box over the interface with its own content; see [`SemanticData::modal`].
    Dialog,
    /// A dialog that interrupts to report something that needs an answer.
    AlertDialog,
    /// A message that needs attention at once.
    Alert,
    /// A message that reports without interrupting.
    Status,
}

/// How urgently assistive technologies announce a change in a part of the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Live {
    /// When they finish what they are saying.
    Polite,
    /// At once.
    Assertive,
}

impl Role {
    /// Whether an element of this role without a label of its own is named after the text
    /// inside it.
    pub fn is_named_by_content(self) -> bool {
        matches!(
            self,
            Role::Button
                | Role::CheckBox
                | Role::RadioButton
                | Role::Switch
                | Role::ListBoxOption
                | Role::ColumnHeader
                | Role::TreeItem
                | Role::Tab
                | Role::MenuItem
                | Role::MenuItemCheckBox
                | Role::MenuItemRadio
        )
    }

    /// Whether a user can act on an element of this role.
    pub fn is_interactive(self) -> bool {
        matches!(
            self,
            Role::Button
                | Role::CheckBox
                | Role::RadioButton
                | Role::Switch
                | Role::Slider
                | Role::TextInput
                | Role::MultilineTextInput
                | Role::PasswordInput
                | Role::SpinButton
                | Role::ComboBox
                | Role::ListBoxOption
                | Role::GridCell
                | Role::TreeItem
                | Role::Tab
                | Role::Splitter
                | Role::MenuItem
                | Role::MenuItemCheckBox
                | Role::MenuItemRadio
        )
    }
}

/// Whether something that can be checked is checked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Toggled {
    #[default]
    Off,
    On,
    /// Partly on, as a check box over a list with only some items checked.
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// A value on a numeric scale, as of a slider or a progress bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NumericValue {
    /// `None` when the value is empty or unknown.
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// How much one step changes the value.
    pub step: Option<f64>,
}

/// The properties of an element beyond its role.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SemanticData {
    /// A name that replaces the one from the element's text.
    pub label: Option<String>,
    pub description: Option<String>,
    /// The value as text, such as `"40 %"` or a chosen option's name.
    pub value: Option<String>,
    pub numeric: Option<NumericValue>,
    pub toggled: Option<Toggled>,
    pub selected: Option<bool>,
    /// For elements that show and hide something, whether it is shown.
    pub expanded: Option<bool>,
    pub invalid: bool,
    pub read_only: bool,
    /// Whether, while it is shown, nothing else can be used.
    pub modal: bool,
    /// Set on what is announced when it appears or changes.
    pub live: Option<Live>,
    /// For menu items, the keys that do the same, as the application writes them.
    pub shortcut: Option<String>,
    pub placeholder: Option<String>,
    pub orientation: Option<Orientation>,
    /// The element's place in its set, counted from one, and the size of the set.
    pub position_in_set: Option<(usize, usize)>,
    /// Total logical rows and columns, including rows outside the viewport.
    pub grid_size: Option<(usize, usize)>,
    /// Zero-based logical row and column indices.
    pub grid_position: Option<(usize, usize)>,
    /// Tree item nesting level, starting at one.
    pub level: Option<usize>,
    /// `Some(true)` is ascending, `Some(false)` is descending.
    pub sort_ascending: Option<bool>,
    /// The element whose text names this one, such as a visible label beside a field.
    pub labelled_by: Option<ElementRef>,
    /// The element this one shows or changes, such as a combo box's list.
    pub controls: Option<ElementRef>,
    /// The text of an element that draws editable text itself, such as a code editor on a
    /// canvas, with its caret and selection. Text fields describe their own text.
    pub text: Option<TextContent>,
}

pub(crate) type SemanticEdit = Box<dyn FnOnce(&mut SemanticData)>;

/// The semantics of an element: attach them with
/// [`Element::semantics`](crate::Element::semantics). Properties given as closures follow
/// the signals they read.
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_view::{Role, Semantics, Toggled, container};
///
/// let muted = signal(false);
/// let button = container("Mute").semantics(Semantics::new(Role::Button).toggled(move || {
///     if muted.get() { Toggled::On } else { Toggled::Off }
/// }));
/// ```
pub struct Semantics {
    pub(crate) role: Role,
    pub(crate) properties: Vec<Prop<SemanticEdit>>,
}

/// A property that stores `value` with `set`, at once or whenever its closure's signals
/// change.
pub(crate) fn edit<T: 'static>(
    value: Prop<T>,
    set: fn(&mut SemanticData, T),
) -> Prop<SemanticEdit> {
    fn boxed<T: 'static>(value: T, set: fn(&mut SemanticData, T)) -> SemanticEdit {
        Box::new(move |data| set(data, value))
    }
    match value {
        Prop::Static(value) => Prop::Static(boxed(value, set)),
        Prop::Dynamic(compute) => Prop::Dynamic(Box::new(move || boxed(compute(), set))),
    }
}

impl Semantics {
    pub fn new(role: Role) -> Self {
        Self {
            role,
            properties: Vec::new(),
        }
    }

    fn with<T: 'static>(mut self, value: Prop<T>, set: fn(&mut SemanticData, T)) -> Self {
        self.properties.push(edit(value, set));
        self
    }

    /// A name that replaces the one from the element's text. An empty one has no effect.
    pub fn label(self, label: impl IntoText) -> Self {
        self.with(label.into_text(), |data, text| data.label = non_empty(text))
    }

    pub fn description(self, description: impl IntoText) -> Self {
        self.with(description.into_text(), |data, text| {
            data.description = non_empty(text);
        })
    }

    pub fn value(self, value: impl IntoText) -> Self {
        self.with(value.into_text(), |data, text| data.value = Some(text))
    }

    pub fn numeric(self, numeric: impl IntoProp<NumericValue>) -> Self {
        self.with(numeric.into_prop(), |data, value| {
            data.numeric = Some(value)
        })
    }

    pub fn toggled(self, toggled: impl IntoProp<Toggled>) -> Self {
        self.with(toggled.into_prop(), |data, value| {
            data.toggled = Some(value)
        })
    }

    pub fn selected(self, selected: impl IntoProp<bool>) -> Self {
        self.with(selected.into_prop(), |data, value| {
            data.selected = Some(value);
        })
    }

    pub fn expanded(self, expanded: impl IntoProp<bool>) -> Self {
        self.with(expanded.into_prop(), |data, value| {
            data.expanded = Some(value);
        })
    }

    pub fn invalid(self, invalid: impl IntoProp<bool>) -> Self {
        self.with(invalid.into_prop(), |data, value| data.invalid = value)
    }

    /// The text the element shows and edits, line by line, with the caret and selection, for
    /// an element that draws its text itself. Requests to move the selection or change the
    /// text reach the element's `Control` as
    /// [`ControlEvent::Assistive`](crate::ControlEvent::Assistive). Describe only what the
    /// reader needs, such as the lines on screen of a long document.
    pub fn text(self, text: impl IntoProp<TextContent>) -> Self {
        self.with(text.into_prop(), |data, value| data.text = Some(value))
    }

    pub fn read_only(self, read_only: impl IntoProp<bool>) -> Self {
        self.with(read_only.into_prop(), |data, value| data.read_only = value)
    }

    pub fn modal(self, modal: impl IntoProp<bool>) -> Self {
        self.with(modal.into_prop(), |data, value| data.modal = value)
    }

    /// Announces the element when it appears or changes.
    pub fn live(self, live: Live) -> Self {
        self.with(Prop::Static(live), |data, value| data.live = Some(value))
    }

    /// The keys that do what a menu item does, as the application writes them.
    pub fn shortcut(self, shortcut: impl IntoText) -> Self {
        self.with(shortcut.into_text(), |data, text| {
            data.shortcut = non_empty(text);
        })
    }

    pub fn placeholder(self, placeholder: impl IntoText) -> Self {
        self.with(placeholder.into_text(), |data, text| {
            data.placeholder = non_empty(text);
        })
    }

    pub fn orientation(self, orientation: Orientation) -> Self {
        self.with(Prop::Static(orientation), |data, value| {
            data.orientation = Some(value);
        })
    }

    /// The element's place in its set, counted from one, and the size of the set.
    pub fn position_in_set(self, position: impl Fn() -> (usize, usize) + 'static) -> Self {
        self.with(Prop::Dynamic(Box::new(position)), |data, value| {
            data.position_in_set = Some(value);
        })
    }

    pub fn labelled_by(self, element: ElementRef) -> Self {
        self.with(Prop::Static(element), |data, value| {
            data.labelled_by = Some(value);
        })
    }

    pub fn grid_size(self, size: impl IntoProp<(usize, usize)>) -> Self {
        self.with(size.into_prop(), |data, size| data.grid_size = Some(size))
    }

    pub fn grid_position(self, position: (usize, usize)) -> Self {
        self.with(Prop::Static(position), |data, position| {
            data.grid_position = Some(position)
        })
    }

    pub fn level(self, level: usize) -> Self {
        self.with(Prop::Static(level), |data, level| data.level = Some(level))
    }

    pub fn sort_ascending(self, ascending: impl IntoProp<Option<bool>>) -> Self {
        self.with(ascending.into_prop(), |data, ascending| {
            data.sort_ascending = ascending
        })
    }

    pub fn controls(self, element: ElementRef) -> Self {
        self.with(Prop::Static(element), |data, value| {
            data.controls = Some(value);
        })
    }
}

pub(crate) fn non_empty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

/// The text of an editable element, with the selection as byte offsets.
#[derive(Clone, Debug, PartialEq)]
pub struct TextContent {
    pub text: String,
    /// Where the selection started.
    pub anchor: usize,
    /// The end of the selection that moves, where the caret is.
    pub focus: usize,
    /// The visual lines, which cover the whole text.
    pub lines: Vec<TextLine>,
}

/// One visual line of an editable text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    /// The line's bytes in [`TextContent::text`], including its line break.
    pub range: Range<usize>,
    /// In logical window coordinates.
    pub bounds: Rect,
    pub characters: Vec<TextCharacter>,
    /// The indices in `characters` where words start. Empty for passwords.
    pub word_starts: Vec<usize>,
}

/// A character as a user sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextCharacter {
    /// Its length in bytes.
    pub length: usize,
    /// Where it starts, from the left edge of the line's bounds.
    pub x: f32,
    pub width: f32,
}

/// One element as assistive technologies see it.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticNode {
    pub id: ElementId,
    pub role: Role,
    /// The label, or else the text that names the element. For [`Role::Label`], the text.
    pub name: String,
    pub data: SemanticData,
    /// In logical window coordinates.
    pub bounds: Rect,
    pub disabled: bool,
    pub focusable: bool,
    pub focused: bool,
    /// Whether a click does something.
    pub clickable: bool,
    pub children: Vec<ElementId>,
    pub text: Option<TextContent>,
}

/// The elements assistive technologies see. Containers that mean nothing by themselves are
/// left out, their children taking their place.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticTree {
    /// Parents come before their children; the first is the window.
    pub nodes: Vec<SemanticNode>,
}

impl SemanticTree {
    /// The window, which contains everything.
    pub fn root(&self) -> Option<&SemanticNode> {
        self.nodes.first()
    }

    pub fn get(&self, id: ElementId) -> Option<&SemanticNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// The element with keyboard focus.
    pub fn focused(&self) -> Option<&SemanticNode> {
        self.nodes.iter().find(|node| node.focused)
    }
}

/// What an assistive technology asks an element to do.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SemanticAction {
    Click,
    Focus,
    Blur,
    /// Move a value one step up.
    Increment,
    Decrement,
    /// Replace the value with this text.
    SetValue(String),
    SetNumericValue(f64),
    /// Replace the selected text, as dictation does.
    ReplaceSelectedText(String),
    /// Select text, by byte offsets.
    SetTextSelection {
        anchor: usize,
        focus: usize,
    },
    Expand,
    Collapse,
    ScrollIntoView,
}
