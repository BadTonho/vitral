//! Interactive 2D vector canvas + HiDPI SVG viewer.
//!
//! Run with: `cargo run -p vitral --example vector_studio --features svg`

use vitral::prelude::*;

const STAR_SVG: &str = r##"
<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48">
  <polygon points="24,4 29.8,16.6 43.6,18.2 33.4,27.8 36.1,41.6 24,34.8 11.9,41.6 14.6,27.8 4.4,18.2 18.2,16.6"
           fill="#ffffff"/>
</svg>
"##;

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Vitral — Vector Studio").size(760.0, 520.0),
            vector_studio,
        )
        .run()
}

fn vector_studio() -> impl View {
    let theme = use_theme();
    let zoom = signal(1.0_f64);
    let points = signal(Vec::<Point>::new());
    let drawing = signal(false);
    let star = Svg::from_str(STAR_SVG).expect("valid embedded SVG");

    column((
        row((
            svg_image(star)
                .tint(move || theme.get().colors.accent)
                .width(28.0)
                .height(28.0)
                .decorative(),
            text("Vector Studio — Drag on the canvas to draw").font_size(16.0),
            empty().grow(1.0),
            text(move || format!("Zoom: {:.0}%", zoom.get() * 100.0)),
            slider(zoom).range(0.5..=2.5).width(140.0),
            button("Clear").on_click(move || points.set(Vec::new())),
        ))
        .gap(12.0)
        .align_items(Align::Center)
        .padding(Edges::symmetric(10.0, 16.0)),
        canvas(move |painter, size| {
            let scale = zoom.get() as f32;
            let t = theme.get();
            // Background gradient card inside the canvas.
            painter.fill_rounded_rect(
                Rect::new(0.0, 0.0, size.width, size.height),
                Corners::all(12.0),
                Paint::LinearGradient {
                    start: Point::new(0.0, 0.0),
                    end: Point::new(size.width, size.height),
                    stops: vec![
                        ColorStop::new(0.0, t.colors.raised_surface),
                        ColorStop::new(1.0, t.colors.surface),
                    ],
                },
            );
            painter.save();
            painter.translate(size.width * 0.5, size.height * 0.5);
            painter.scale(scale, scale);
            painter.fill_circle(
                Point::new(0.0, 0.0),
                72.0,
                Paint::RadialGradient {
                    center: Point::new(-20.0, -20.0),
                    radius: 90.0,
                    stops: vec![
                        ColorStop::new(0.0, Color::rgba(0.35, 0.70, 1.0, 0.95)),
                        ColorStop::new(1.0, Color::rgba(0.12, 0.28, 0.78, 0.95)),
                    ],
                },
            );
            painter.stroke_circle(
                Point::new(0.0, 0.0),
                92.0,
                t.colors.accent,
                StrokeStyle::new(2.5)
                    .cap(LineCap::Round)
                    .dash(vec![8.0, 6.0], 0.0),
            );
            painter.restore();

            // Freehand stroke recorded from pointer events.
            let pts = points.get();
            if pts.len() >= 2 {
                let mut pb = Path::builder();
                pb.move_to(pts[0]);
                for &p in &pts[1..] {
                    pb.line_to(p);
                }
                painter.stroke(
                    pb.build(),
                    t.colors.accent,
                    StrokeStyle::new(3.0)
                        .cap(LineCap::Round)
                        .join(LineJoin::Round),
                );
            }
        })
        .grow(1.0)
        .corner_radius(12.0)
        .border(move || Border::new(1.0, theme.get().colors.border))
        .on_pointer_down(move |e| {
            drawing.set(true);
            points.set(vec![e.local]);
        })
        .on_pointer_move(move |e| {
            if drawing.get_untracked() {
                points.update(|pts| pts.push(e.local));
            }
        })
        .on_pointer_up(move |_| drawing.set(false)),
    ))
    .gap(12.0)
    .padding(16.0)
    .size(Length::Percent(1.0), Length::Percent(1.0))
}
