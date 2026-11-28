# Scrolling, Dynamic Content and Lists

## Scroll containers

```rust
let scroll = ScrollHandle::new();
column(rows)
    .height(300.0)
    .scroll_with(scroll, ScrollAxes::Vertical)
```

`.scroll(axes)` lets content larger than the element scroll; `.scroll_with(handle, axes)` does the same with a handle to read and change the position. A scroll container:

- takes its size from its parent or its size properties, not from its content;
- keeps its children at their size instead of shrinking them to fit;
- clips its content and draws overlay scrollbars in the theme's colors, which can be dragged, and whose track pages when clicked;
- scrolls with the wheel and touchpad (Shift turns a vertical wheel sideways), and with the scrolling keys while focus is inside it, or the pointer is over it when nothing has focus: arrows, Page Up/Down, Space, Home and End.

With nested scroll containers, the innermost one that can still move in the wheel's direction takes it.

`ScrollHandle` gives the reactive `offset()` and `metrics()` (the viewport size and how far the content can scroll), and moves the content with `scroll_to`, `scroll_by` and `scroll_into_view`. An offset set before the content exists is kept until the first layout, then limited to the content. Focusing an element with the keyboard scrolls it into view.

### Sizes in nested layouts

A flex child cannot normally shrink below its content. The window's top element is the exception: Vitral gives it a minimum size of zero, so a view never grows past the window. Inside it, when a column holds a header and a scrolling list, give that column `.min_height(0.0)` if it must not grow with the list's content, or give the list a size.

## Content that changes

```rust
dynamic(move || if signed_in.get() { text("Welcome back") } else { text("Sign in") })
```

`dynamic` builds its content again when the signals the closure reads change. State created inside starts over each time.

## Keyed lists

```rust
for_each(
    move || people.get(),
    |person| person.id,
    |person| text(person.name),
)
```

`for_each` shows a row per item and matches rows by key: rows whose key stays are kept, with their state, and moved; new keys get new rows; rows whose key is gone are removed with everything they created. Duplicate keys show the first item. A row's content is built once from its item, so values that change while the key stays should be signals the row reads.

## Virtual lists

```rust
virtual_list(
    move || lines.with(Vec::len),
    ItemHeight::Fixed(20.0),
    move |index| text(lines.with(|lines| lines[index].clone())),
)
.into_element()
.grow(1.0)
```

`virtual_list` builds only the rows in view plus a margin (`overscan`, 200 pixels by default), so it stays fast with millions of rows. Rows are built from their index when they come into view and removed when they leave; rows that stay in view are kept, so content that can change should read signals. The length may read signals.

- `ItemHeight::Fixed(height)` for rows of one height, which costs nothing per row; `ItemHeight::variable(|index| ...)` for heights known from the index, which may read signals.
- `.handle(scroll)` connects a `ScrollHandle`; `VirtualList::scroll_to_index` scrolls a row into view.
- Row heights must be known without building the rows. Rows sized by their content are not supported yet.
- Positions are `f32` logical pixels, which stay exact up to about 16 million pixels; beyond that, rows whose height is not an even number of pixels may be placed up to a pixel off.

## Testing

`TestHarness::scroll(point, delta)` turns the wheel, `drag(from, to)` drags a scrollbar thumb, and `ViewTree::element_count` checks that lists only build what they show.
