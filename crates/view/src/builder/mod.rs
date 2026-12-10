//! Builders that describe elements before they are added to a tree.
//!
//! The methods of [`Element`] are spread over files by topic: `layout.rs` (size, spacing,
//! placement, scrolling), `appearance.rs` (colors, borders, text style), `input.rs`
//! (pointer, keyboard, focus and actions) and `children.rs` (the element constructors and
//! the [`View`] and [`Children`] traits).

mod appearance;
mod children;
mod input;
mod layout;
mod style;

#[cfg(feature = "svg")]
pub use children::svg;
pub use children::{
    Children, View, bitmap, canvas, column, container, dynamic, empty, for_each, gpu_surface,
    native_host, row, stroke, text, text_edit,
};
pub use layout::ScrollAxes;
pub(crate) use layout::{LayoutBinding, LayoutEdit};
pub(crate) use style::{TextOverride, TextStyleParts};

use crate::{
    action::KeyBinding,
    control::{ElementRef, SharedControl},
    event::{
        CursorIcon, DragEndEvent, DragEvent, DragStart, DropEffect, FileDropEvent, KeyEvent,
        PointerEvent, Propagation, WheelEvent,
    },
    handles::{FocusHandle, GpuSurfaceHandle, Interaction, NativeHostHandle, ScrollHandle},
    overlay::Overlay,
    prop::Prop,
    semantics::{Role, SemanticEdit},
    shortcut::ParseShortcutError,
    tree::ChildrenBuilder,
};
use std::any::{Any, TypeId};
use std::mem::Discriminant;
use vitral_animation::Transition;
use vitral_core::{Bitmap, Border, Color, Corners, ImageFilter, Outline, Point, Shadow, Size};
use vitral_layout::LayoutStyle;
use vitral_reactive::Signal;
#[cfg(feature = "svg")]
use vitral_render::Svg;
use vitral_render::{GpuSurface, Painter};
use vitral_text::TextStyle;
use vitral_theme::Material;

/// How an image fills an element whose shape differs from its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Fit {
    /// All of the image, as large as it fits, centered.
    #[default]
    Contain,
    /// Fills the element, cutting off what sticks out, centered.
    Cover,
    /// Fills the element, stretching the image to its shape.
    Fill,
    /// The image's own size, centered, cut off where it is larger than the element.
    None,
}

pub(crate) type Handler = Box<dyn FnMut(&PointerEvent)>;
pub(crate) type WheelHandler = Box<dyn FnMut(&WheelEvent) -> Propagation>;
pub(crate) type KeyHandler = Box<dyn FnMut(&KeyEvent) -> Propagation>;
pub(crate) type ActionHandler = Box<dyn FnMut(&dyn Any)>;
pub(crate) type TextHandler = Box<dyn FnMut(&str)>;
pub(crate) type PreeditHandler = Box<dyn FnMut(&str, Option<std::ops::Range<usize>>)>;
pub(crate) type ImeAreaFn = std::rc::Rc<dyn Fn() -> Option<vitral_core::Rect>>;
pub(crate) type InputFilter = Box<dyn Fn(&str) -> String>;
pub(crate) type FocusChangeHandler = Box<dyn FnMut()>;
pub(crate) type ContextMenuHandler = Box<dyn FnMut(Point)>;
pub(crate) type DragStartHandler = Box<dyn FnMut(&PointerEvent) -> Option<DragStart>>;
pub(crate) type DragEndHandler = Box<dyn FnMut(&DragEndEvent)>;
pub(crate) type DragEnterHandler = Box<dyn FnMut(&DragEvent)>;
pub(crate) type DragOverHandler = Box<dyn FnMut(&DragEvent) -> DropEffect>;
pub(crate) type DragLeaveHandler = Box<dyn FnMut()>;
pub(crate) type DropHandler = Box<dyn FnMut(&DragEvent) -> DropEffect>;
pub(crate) type FileHoverHandler = Box<dyn FnMut(&FileDropEvent) -> bool>;
pub(crate) type FileLeaveHandler = Box<dyn FnMut()>;
pub(crate) type FileDropHandler = Box<dyn FnMut(&FileDropEvent)>;

/// Drag-and-drop and external file drop handlers of one element.
#[derive(Default)]
pub(crate) struct DragHandlers {
    pub drag_start: Option<DragStartHandler>,
    pub drag_end: Option<DragEndHandler>,
    pub drag_enter: Option<DragEnterHandler>,
    pub drag_over: Option<DragOverHandler>,
    pub drag_leave: Option<DragLeaveHandler>,
    pub drop: Option<DropHandler>,
    pub file_hover: Option<FileHoverHandler>,
    pub file_leave: Option<FileLeaveHandler>,
    pub file_drop: Option<FileDropHandler>,
}

/// The pointer handlers of one element.
#[derive(Default)]
pub(crate) struct Handlers {
    pub click: Option<Handler>,
    pub down: Option<Handler>,
    pub up: Option<Handler>,
    pub moved: Option<Handler>,
    pub enter: Option<Handler>,
    pub leave: Option<Handler>,
    pub wheel: Option<WheelHandler>,
}

/// Keyboard, focus and action handlers of one element.
#[derive(Default)]
pub(crate) struct InputHandlers {
    pub key_down: Option<KeyHandler>,
    pub key_up: Option<KeyHandler>,
    pub text_input: Option<TextHandler>,
    pub ime_preedit: Option<PreeditHandler>,
    pub ime_area: Option<ImeAreaFn>,
    pub focus: Option<FocusChangeHandler>,
    pub blur: Option<FocusChangeHandler>,
    pub context_menu: Option<ContextMenuHandler>,
    pub actions: Vec<(TypeId, ActionHandler)>,
}

/// What the tree needs to build an editable text element.
pub(crate) struct EditorSpec {
    pub value: Signal<String>,
    pub multiline: bool,
    pub read_only: Option<Prop<bool>>,
    pub password: Option<Prop<bool>>,
    pub placeholder: Option<Prop<String>>,
    pub max_length: Option<usize>,
    pub filter: Option<InputFilter>,
    pub on_change: Option<TextHandler>,
    pub on_submit: Option<TextHandler>,
}

pub(crate) type CanvasDrawFn = Box<dyn FnMut(&mut Painter, Size)>;

pub(crate) enum Kind {
    Container,
    Text(Prop<String>),
    /// An image, sized by its pixels.
    Image(Prop<Bitmap>),
    /// An SVG document, rasterized at display scale.
    #[cfg(feature = "svg")]
    Svg(Prop<Svg>),
    /// A reactive 2D vector canvas.
    Canvas(CanvasDrawFn),
    /// An application-owned `wgpu` surface.
    Surface(GpuSurface),
    /// Room for content drawn outside the scene, such as a native child window.
    NativeHost(NativeHostHandle),
    /// A line through three points, given as fractions of the element's size.
    Stroke(Prop<[Point; 3]>),
    Editor(EditorSpec),
    /// Children produced by a closure that runs again when the signals it reads change.
    Children(Box<dyn FnMut(&mut ChildrenBuilder)>),
}

/// How an element takes part in keyboard focus.
#[derive(Clone, Copy, Default)]
pub(crate) struct FocusOptions {
    pub focusable: bool,
    /// Whether Tab stops at the element; when false it is focused only by clicks or code.
    pub skip_tab: bool,
    /// Whether a click on the element or one of its children leaves the focus where it was.
    pub keep_on_click: bool,
    pub trap: bool,
    /// Whether the focusable elements inside share one Tab stop.
    pub group: bool,
    pub handle: Option<FocusHandle>,
}

/// A description of one element and its children. Build it with [`container`], [`column`],
/// [`row`], [`text`] or [`text_edit`], style it with chained methods, and return it from a
/// view function.
///
/// Methods taking `impl IntoProp<T>` accept a value or a closure. A closure becomes reactive:
/// it runs again when the signals it reads change, and only that property is updated.
#[must_use = "an element does nothing until it is part of a view"]
pub struct Element {
    pub(crate) kind: Kind,
    pub(crate) layout: LayoutStyle,
    /// Layout properties given as closures, applied over `layout`.
    pub(crate) layout_bindings: Vec<LayoutBinding>,
    pub(crate) background: Option<Prop<Color>>,
    pub(crate) material: Option<Prop<Material>>,
    pub(crate) border: Option<Prop<Border>>,
    pub(crate) corners: Option<Prop<Corners>>,
    pub(crate) shadow: Option<Prop<Option<Shadow>>>,
    pub(crate) opacity: Option<Prop<f32>>,
    pub(crate) offset: Option<Prop<Point>>,
    pub(crate) transition: Option<Prop<Option<Transition>>>,
    pub(crate) hidden: Option<Prop<bool>>,
    pub(crate) disabled: Option<Prop<bool>>,
    pub(crate) outline: Option<Prop<Option<Outline>>>,
    pub(crate) stroke_width: Option<Prop<f32>>,
    pub(crate) fit: Fit,
    pub(crate) pixel_density: f32,
    pub(crate) image_filter: ImageFilter,
    pub(crate) image_tint: Option<Prop<Color>>,
    pub(crate) surface_continuous: Option<Prop<bool>>,
    pub(crate) surface_handle: Option<GpuSurfaceHandle>,
    /// The text style given as values: a base and the fields set over it.
    pub(crate) text: TextStyleParts,
    /// The base text style and the fields over it that are given as closures.
    pub(crate) text_base: Option<Prop<TextStyle>>,
    pub(crate) text_bindings: Vec<(Discriminant<TextOverride>, Prop<TextOverride>)>,
    pub(crate) text_color: Option<Prop<Color>>,
    pub(crate) clip: bool,
    pub(crate) cursor: Option<Prop<CursorIcon>>,
    pub(crate) scroll: Option<(ScrollHandle, ScrollAxes)>,
    pub(crate) focus: FocusOptions,
    /// Whether this element is the one of its focus group that Tab stops at.
    pub(crate) group_current: Option<Prop<bool>>,
    pub(crate) control: Option<SharedControl>,
    pub(crate) element_ref: Option<ElementRef>,
    pub(crate) interaction: Option<Interaction>,
    pub(crate) semantic_role: Option<Role>,
    pub(crate) semantic_properties: Vec<Prop<SemanticEdit>>,
    pub(crate) semantics_hidden: bool,
    pub(crate) pointer_transparent: bool,
    pub(crate) overlay: Option<Box<Overlay>>,
    pub(crate) children: Vec<Element>,
    pub(crate) handlers: Handlers,
    pub(crate) drag: DragHandlers,
    pub(crate) input: InputHandlers,
    pub(crate) bindings: Vec<KeyBinding>,
    pub(crate) binding_errors: Vec<ParseShortcutError>,
}

impl Element {
    pub(crate) fn new(kind: Kind, layout: LayoutStyle, children: Vec<Element>) -> Self {
        Self {
            kind,
            layout,
            layout_bindings: Vec::new(),
            background: None,
            material: None,
            border: None,
            corners: None,
            shadow: None,
            opacity: None,
            offset: None,
            transition: None,
            hidden: None,
            disabled: None,
            outline: None,
            stroke_width: None,
            fit: Fit::default(),
            pixel_density: 1.0,
            image_filter: ImageFilter::default(),
            image_tint: None,
            surface_continuous: None,
            surface_handle: None,
            text: TextStyleParts::default(),
            text_base: None,
            text_bindings: Vec::new(),
            text_color: None,
            clip: false,
            cursor: None,
            scroll: None,
            focus: FocusOptions::default(),
            group_current: None,
            control: None,
            element_ref: None,
            interaction: None,
            semantic_role: None,
            semantic_properties: Vec::new(),
            semantics_hidden: false,
            pointer_transparent: false,
            overlay: None,
            children,
            handlers: Handlers::default(),
            drag: DragHandlers::default(),
            input: InputHandlers::default(),
            bindings: Vec::new(),
            binding_errors: Vec::new(),
        }
    }
}
