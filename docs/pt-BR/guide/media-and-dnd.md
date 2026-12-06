# Mídia e Arrastar e Soltar

O Vitral oferece cinco primitivas de mídia e interação para aplicações desktop de qualquer tipo — de visualizadores de imagem e editores vetoriais a viewports 3D/CAD e quadros Kanban.

## Imagens

`Bitmap::from_rgba8` aceita pixels RGBA8 brutos sem dependências extras. Para decodificar arquivos ou bytes em PNG, JPEG, WebP, GIF ou BMP diretamente, habilite a feature opcional `images` no `vitral`:

```toml
vitral = { version = "0.0.6", features = ["images"] }
```

```rust
let photo = Bitmap::from_file("foto.png")?;
image(photo)
    .fit(Fit::Cover)
    .filter(ImageFilter::Linear) // ou ImageFilter::Nearest para pixel art / sprites
    .tint(Color::WHITE)
    .accessible_label("Foto do produto")
```

## SVG (feature opcional `svg`)

Habilite a feature `svg` para interpretar e renderizar documentos SVG com `resvg`. Os SVGs são rasterizados na escala física da janela para permanecerem nítidos em monitores HiDPI e ficam em cache LRU na GPU:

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

## Canvas Vetorial

`canvas(|painter, size| { ... })` desenha gráficos vetoriais 2D de forma reativa. Sempre que o `Size` resolvido pelo layout ou qualquer `Signal` lido na closure mudar, o Vitral grava um novo `CanvasDrawing` e o rasteriza no DPI físico do monitor:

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

O `Painter` suporta `PathBuilder` (`move_to`, `line_to`, `quad_to`, `cubic_to`, `rect`, `rounded_rect`, `circle`, `ellipse`), preenchimentos sólidos, gradientes lineares e radiais, traços tracejados, caps/joins, pilha de transformações afins `Transform2D` (`save`/`restore`) e `clip_rect`.

## Superfície `wgpu` da Própria Aplicação

Para jogos, editores 3D, CAD ou vídeo, `gpu_surface(painter)` entrega ao seu `GpuPainter` acesso direto ao `wgpu::Device`, `wgpu::Queue`, `CommandEncoder` e a um `TextureView` offscreen gerenciado pelo `Renderer`. O Vitral compõe o resultado com cantos arredondados, recorte, opacidade e camadas translúcidas com desfoque por cima:

```rust
let handle = GpuSurfaceHandle::new();

gpu_surface(my_renderer)
    .continuous(move || is_playing.get()) // loop contínuo enquanto reproduz
    .surface_handle(handle)               // ou chame handle.request_redraw() sob demanda
    .corner_radius(12.0)
    .grow(1.0)
```

Use `vitral::render::wgpu` para garantir exatamente a mesma versão de `wgpu` usada pelo framework.

## Arrastar e Soltar

### Arraste interno entre elementos

Qualquer valor Rust `'static` pode ser arrastado usando `DragPayload::new(valor)`:

- **Origem:** `.on_drag_start(|_| Some(DragStart::new(DragPayload::new(id)).label("Cartão")))` e `.on_drag_end(|end| ...)`. Um limiar de 5 pixels lógicos garante que cliques normais continuem funcionando. Pressionar `Escape` cancela o arraste. O `DragEndEvent` informa o efeito, se o arraste foi cancelado, onde o ponteiro estava por último e se ele foi solto fora da janela (`outside`), o que permite a uma origem destacar um item para uma janela nova. Windows, macOS e X11 continuam mandando eventos do ponteiro fora da janela enquanto um botão está pressionado, por isso informam isso.
- **Alvo:** `.on_drag_enter(...)`, `.on_drag_over(|e| DropEffect::Move)`, `.on_drag_leave(...)` e `.on_drop(|e| ...)`. O cursor do mouse reflete automaticamente `Move`, `Copy` ou `NotAllowed`. O `DragEvent` traz a posição do ponteiro na janela e no alvo (`local`), e o tamanho do alvo (`size`), para saber sobre que parte dele o ponteiro está, como os [painéis encaixáveis](docking.md) fazem com suas zonas de encaixe.

### Soltura de arquivos do sistema operacional

Anexe `.on_file_hover(|e| true)`, `.on_file_leave(|| ...)` e `.on_file_drop(|e| ...)` a qualquer elemento para receber caminhos de arquivos arrastados do Explorer, Finder ou gerenciadores de arquivo do Linux.
