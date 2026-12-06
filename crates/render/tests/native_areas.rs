//! Areas reserved for content drawn outside the scene.

use vitral_core::{Color, Point, Rect};
use vitral_render::{BoxPaint, Primitive, Scene};

#[test]
fn native_areas_follow_offsets_and_clips() {
    let mut scene = Scene::new();
    scene.push_clip(Rect::new(0.0, 0.0, 100.0, 100.0));
    scene.push_offset(Point::new(10.0, 20.0));
    scene.mark_native_area(7, Rect::new(50.0, 50.0, 80.0, 80.0));
    scene.pop_offset();
    scene.pop_clip();
    let area = scene.native_areas()[0];
    assert_eq!(area.id, 7);
    assert_eq!(area.rect, Rect::new(60.0, 70.0, 80.0, 80.0));
    assert_eq!(area.visible, Rect::new(60.0, 70.0, 40.0, 30.0));
    assert_eq!(area.order, 0);
}

#[test]
fn native_areas_know_what_is_drawn_after_them() {
    let mut scene = Scene::new();
    let paint = BoxPaint {
        background: Color::WHITE,
        ..BoxPaint::default()
    };
    scene.draw_box(Rect::new(0.0, 0.0, 10.0, 10.0), paint);
    scene.mark_native_area(1, Rect::new(0.0, 0.0, 10.0, 10.0));
    scene.draw_box(Rect::new(5.0, 5.0, 10.0, 10.0), paint);
    assert_eq!(scene.native_areas()[0].order, 1);
    assert_eq!(scene.items().len(), 2);
}

#[test]
fn clipped_away_areas_are_empty_and_faded_ones_are_skipped() {
    let mut scene = Scene::new();
    scene.push_clip(Rect::new(0.0, 0.0, 10.0, 10.0));
    scene.mark_native_area(1, Rect::new(50.0, 50.0, 10.0, 10.0));
    scene.pop_clip();
    assert!(scene.native_areas()[0].visible.size.width == 0.0);
    scene.push_opacity(0.0);
    scene.mark_native_area(2, Rect::new(0.0, 0.0, 10.0, 10.0));
    scene.pop_opacity();
    assert_eq!(scene.native_areas().len(), 1);
}

#[test]
fn primitives_report_their_bounds() {
    let stroke = Primitive::Stroke {
        points: [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 4.0),
        ],
        width: 2.0,
        color: Color::WHITE,
    };
    assert_eq!(stroke.bounds(), Some(Rect::new(-1.0, -1.0, 12.0, 6.0)));
    let rect = Rect::new(1.0, 2.0, 3.0, 4.0);
    let boxed = Primitive::Box {
        rect,
        paint: BoxPaint::default(),
    };
    assert_eq!(boxed.bounds(), Some(rect));
}
