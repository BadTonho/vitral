# Rendering

`vitral-render` draws a `Scene` with `wgpu`, into a window or into an image in memory.

## Scenes

A `Scene` lists primitives in painting order, in logical pixels: later items cover earlier ones.

- **Box:** a rectangle with a background, a radius per corner and an optional border drawn inside its edge.
- **Shadow:** a soft shadow for a box, with an offset, a blur distance and a spread.
- **Stroke:** a line through three points with round ends, such as a check mark or an arrow head.
- **Image:** part of a `Bitmap` stretched over a rectangle, with rounded corners.
- **Text:** a shaped `TextLayout` from `vitral-text`, a position and a color.

`push_clip` and `pop_clip` clip what is added in between; nested clips intersect. Fully transparent items are left out.

## One pipeline

Every primitive becomes one instance of the same pipeline: six vertices covering its area, plus the data the fragment shader needs. Everything but images shares draw calls, so painting order is kept for free: a button's text is always over its background. Images split the instances into batches that bind their texture, in painting order, never reordered.

- **Boxes** are signed distance fields. The edge is antialiased over one pixel at any size and scale, the corners are true circular arcs, and the border is the band between the edge and the edge moved inward by the border width.
- **Shadows** are Gaussian-blurred boxes computed analytically with the error function: exact along straight edges, close around corners, and far cheaper than blurring in passes.
- **Glyphs** come from two atlas textures: coverage masks for ordinary text, tinted with the text color, and RGBA images for color glyphs such as emoji, drawn as they are.

Output is premultiplied alpha. Windows use a non-sRGB surface format when available, so colors look exactly as authored, as in other desktop toolkits.

- **Strokes** are the union of two capsule distance fields in one instance, so translucent colors are not blended twice at the joint.

## Images

Each `Bitmap` gets its own texture with mipmaps, filtered linearly. Colors are premultiplied by alpha before the smaller copies are made, so transparent pixels do not bleed into edges. An image larger than the GPU takes is halved until it fits. Textures of images not drawn lately are dropped once they pass 128 MiB.

## Glyph atlases

Glyphs are rasterized the first time they are drawn at a given size and placed row by row in a 2048 × 2048 atlas (one for masks, one for color). When an atlas fills up, it is emptied and the frame is built again, so the glyphs that frame needs are placed from scratch; glyphs no longer on screen simply drop out.

## Scale

Scenes are in logical pixels and the renderer multiplies by the window's scale factor. Text is shaped once in logical pixels and rasterized at the physical size, so it stays sharp at 150% or 200%.

## Targets

- `Renderer::for_window` creates a surface for a window and returns it as a `WindowSurface`, resized with the window. A lost or outdated surface is configured again and that frame skipped.
- `Renderer::headless` needs no window and falls back to a software adapter (WARP on Windows, lavapipe on Linux) when there is no GPU. `render_image` returns the pixels, which is how tests check drawing.

## Tests

`vitral-render` checks the instance data without a GPU, validates the shader with `naga`, and draws real scenes into images to check pixels: rounded corners, borders, clipping, scale, shadow falloff and text color. Without an adapter those drawing tests print `SKIPPED`; with `VITRAL_REQUIRE_GPU` set they fail instead, and CI sets it on Windows and Linux.
