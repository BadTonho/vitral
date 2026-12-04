# Rendering

`vitral-render` draws a `Scene` with `wgpu`, into a window or into an image in memory.

## Scenes

A `Scene` lists primitives in painting order, in logical pixels: later items cover earlier ones.

- **Box:** a rectangle with a background, a radius per corner and an optional border drawn inside its edge.
- **Shadow:** a soft shadow for a box, with an offset, a blur distance and a spread. A *hollow* one is left out under the box itself.
- **Backdrop:** a translucent surface: what was drawn behind a box, blurred, with a tint over it.
- **Stroke:** a line through three points with round ends, such as a check mark or an arrow head.
- **Image:** part of a `Bitmap` stretched over a rectangle, with rounded corners, `Linear` or `Nearest` filtering and an optional color tint.
- **SVG** (optional `svg` feature): an `Svg` document rasterized at physical display scale via `resvg` and cached in an LRU texture pool.
- **Canvas:** a recorded 2D vector `CanvasDrawing` (paths, gradients, strokes, transforms, clips) rasterized at physical display scale via `tiny-skia` and cached in the LRU pool.
- **Surface:** an application-owned `GpuSurface` rendered by a `GpuPainter` into a pooled offscreen `wgpu::Texture` before the main pass, then composited in painting order with rounded corners, clipping, opacity and translucent overlays above it.
- **Text:** a shaped `TextLayout` from `vitral-text`, a position and a color.

`push_clip` and `pop_clip` clip what is added in between; nested clips intersect. Fully transparent items are left out. `push_opacity` and `push_offset` fade and move what is added in between; each item fades on its own.

## One pipeline

Every primitive becomes one instance of the same pipeline: six vertices covering its area, plus the data the fragment shader needs. Everything but images shares draw calls, so painting order is kept for free: a button's text is always over its background. Images split the instances into batches that bind their texture, in painting order, never reordered.

- **Boxes** are signed distance fields. The edge is antialiased over one pixel at any size and scale, the corners are true circular arcs, and the border is the band between the edge and the edge moved inward by the border width.
- **Shadows** are Gaussian-blurred boxes computed analytically with the error function: exact along straight edges, close around corners, and far cheaper than blurring in passes.
- **Glyphs** come from two atlas textures: coverage masks for ordinary text, tinted with the text color, and RGBA images for color glyphs such as emoji, drawn as they are.

Output is premultiplied alpha. Windows use a non-sRGB surface format when available, so colors look exactly as authored, as in other desktop toolkits.

- **Strokes** are the union of two capsule distance fields in one instance, so translucent colors are not blended twice at the joint.

## Translucent surfaces

A frame without a backdrop is drawn straight to its target in one pass. With one, the frame is drawn into a texture of its own: before each backdrop the pass stops, and the part of the frame behind it, a little larger than the surface, is shrunk (by up to 8 times, for large radii) and blurred across and then down with a Gaussian. The surface then samples that copy, with its tint, and drawing goes on. Because each blur reads the frame as it is then, stacked surfaces see the ones under them. The finished frame is copied to the target. Textures are reused from frame to frame, and the blur pipeline is made the first time it is needed. The cost grows with the area and the number of surfaces, hardly with the radius.

A shadow under a translucent surface would darken it, so it is drawn hollow.

## Images

Each `Bitmap` gets its own texture with mipmaps, filtered linearly. Colors are premultiplied by alpha before the smaller copies are made, so transparent pixels do not bleed into edges. An image larger than the GPU takes is halved until it fits. Textures of images not drawn lately are dropped once they pass 128 MiB.

## Glyph atlases

Glyphs are rasterized the first time they are drawn at a given size and placed row by row in a 2048 × 2048 atlas (one for masks, one for color). When an atlas fills up, it is emptied and the frame is built again, so the glyphs that frame needs are placed from scratch; glyphs no longer on screen simply drop out.

## Scale

Scenes are in logical pixels and the renderer multiplies by the window's scale factor. Text is shaped once in logical pixels and rasterized at the physical size, so it stays sharp at 150% or 200%.

## Targets

- `Renderer::for_window` creates a surface for a window and returns it as a `WindowSurface`, resized with the window. A lost or outdated surface is configured again and that frame skipped.
- `Renderer::headless` needs no window and falls back to a software adapter (WARP on Windows, lavapipe on Linux) when there is no GPU. `render_image` returns the pixels, which is how tests check drawing.

## Software rendering

The optional `software-renderer` feature rasterizes the same scene into a premultiplied RGBA buffer on the CPU. It uses the existing glyph rasterizer, SVG and canvas paths, with CPU composition for clipping, opacity, shadows and backdrop blur. The platform layer presents opaque windows through `softbuffer`. See [Advanced Components](../guide/advanced-components.md) for backend selection and limits.

## Tests

`vitral-render` checks the instance data without a GPU, validates the shaders with `naga`, and draws real scenes into images to check pixels: rounded corners, borders, clipping, scale, shadow falloff, text color, opacity and blur. Without an adapter those drawing tests print `SKIPPED`; with `VITRAL_REQUIRE_GPU` set they fail instead, and CI sets it on Windows and Linux.
