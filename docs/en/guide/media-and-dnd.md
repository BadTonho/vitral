# Media and Drag & Drop

Vitral provides five media and interaction primitives for desktop applications of any kind — from image viewers and vector editors to 3D/CAD viewports and Kanban boards.

## Images

`Bitmap::from_rgba8` accepts raw RGBA8 pixels with zero extra dependencies. To decode PNG, JPEG, WebP, GIF or BMP files or byte slices directly, enable the optional `images` Cargo feature on `vitral`:

```toml
vitral = { version = "0.0.6", features = ["images"] }
```

```rust
let photo = Bitmap::from_file("photo.png")?;
image(photo)
    .fit(Fit::Cover)
    .filter(ImageFilter::Linear) // or ImageFilter::Nearest for pixel art / sprites
    .tint(Color::WHITE)
    .accessible_label("Product photo")
```

## SVG (optional `svg` feature)

Enable the `svg` feature to parse and render SVG documents with `resvg`. SVGs are rasterized at the window's physical display scale so they stay crisp on HiDPI monitors and are cached in an LRU texture pool:

```toml
vitral = { version = "0.0.6", features = ["svg"] }
```

```rust
let icon = Svg::from_str(SVG_XML)?;
svg_image(icon)
    .tint(move || theme.get().colors.accent)
    .width(24.0)
    .height(24.0)
    .decorative()
```

## Vector Canvas

`canvas(|painter, size| { ... })` renders 2D vector graphics reactively. Whenever its laid-out `Size` or any reactive `Signal` read inside the closure changes, Vitral records a new `CanvasDrawing` and rasterizes it at the display's physical DPI:

```rust
canvas(move |painter, size| {
    painter.fill_rounded_rect(
        Rect::new(0.0, 0.0, size.width, size.height),
        Corners::all(12.0),
        Paint::LinearGradient {
            start: Point::new(0.0, 0.0),
            end: Point::new(size.width, size.height),
            stops: vec![
                ColorStop::new(0.0, Color::rgba(0.2, 0.5, 1.0, 1.0)),
                ColorStop::new(1.0, Color::rgba(0.1, 0.2, 0.6, 1.0)),
            ],
        },
    );
    painter.stroke_circle(
        Point::new(size.width * 0.5, size.height * 0.5),
        48.0,
        Color::WHITE,
        StrokeStyle::new(2.5).cap(LineCap::Round).dash(vec![8.0, 6.0], 0.0),
    );
})
```

`Painter` supports `PathBuilder` (`move_to`, `line_to`, `quad_to`, `cubic_to`, `rect`, `rounded_rect`, `circle`, `ellipse`), solid paints, linear and radial gradients, dashed strokes, line caps/joins, affine `Transform2D` stacks (`save`/`restore`), and `clip_rect`.

## Application-Owned `wgpu` Surface

For games, 3D editors, CAD viewports or video playback, `gpu_surface(painter)` gives your `GpuPainter` direct access to Vitral's `wgpu::Device`, `wgpu::Queue`, `CommandEncoder` and a pooled offscreen `TextureView`. Vitral composites the result with rounded corners, clipping, opacity and translucent overlays (including backdrop blur) on top:

```rust
let handle = GpuSurfaceHandle::new();

gpu_surface(my_renderer)
    .continuous(move || is_playing.get()) // 60/120fps loop while playing
    .surface_handle(handle)               // or call handle.request_redraw() on demand
    .corner_radius(12.0)
    .grow(1.0)
```

Use `vitral::render::wgpu` to guarantee the exact same `wgpu` version used by the framework.

## Drag and Drop

### Internal element-to-element drag and drop

Any `'static` Rust value can be dragged using `DragPayload::new(value)`:

- **Source:** `.on_drag_start(|_| Some(DragStart::new(DragPayload::new(id)).label("Card")))` and `.on_drag_end(|end| ...)`. A 5 logical pixel threshold keeps ordinary clicks working. Pressing `Escape` cancels an active drag. `DragEndEvent` tells the effect, whether the drag was cancelled, where the pointer was last and whether it was released outside the window (`outside`), which lets a source tear an item out into a new window. Windows, macOS and X11 keep sending pointer events outside the window while a button is held, so they report it.
- **Target:** `.on_drag_enter(...)`, `.on_drag_over(|e| DropEffect::Move)`, `.on_drag_leave(...)`, and `.on_drop(|e| ...)`. The pointer cursor automatically reflects `Move`, `Copy` or `NotAllowed`. `DragEvent` carries the pointer position in the window and in the target (`local`), and the target's `size`, to tell which part of it the pointer is over, as [docking panels](docking.md) do for their drop zones.

### External OS file drop

Attach `.on_file_hover(|e| true)`, `.on_file_leave(|| ...)` and `.on_file_drop(|e| ...)` to any element to receive file paths dragged from Explorer, Finder or Linux file managers.
