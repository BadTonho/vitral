//! Charts as people use them: labels, hovering, the keyboard, assistive technologies and
//! data that changes.

use vitral_charts::{ChartData, ChartKind, ScaleKind, Series, Slice, chart, pie_chart};
use vitral_core::Point;
use vitral_reactive::signal;
use vitral_render::Primitive;
use vitral_testing::TestHarness;
use vitral_view::{Role, View};

fn sales() -> ChartData {
    ChartData::new()
        .categories(["Jan", "Feb", "Mar", "Apr"])
        .series(Series::values("North", [120.0, 135.0, 150.0, 90.0]))
        .series(Series::values("South", [80.0, 110.0, 95.0, 60.0]))
}

fn has_canvas(ui: &mut TestHarness) -> bool {
    ui.scene()
        .items()
        .iter()
        .any(|item| matches!(item.primitive, Primitive::Canvas { .. }))
}

#[test]
fn charts_draw_axes_and_a_legend() {
    let mut ui = TestHarness::new(600.0, 360.0, || {
        chart(ChartKind::Bar, "Sales", sales())
            .into_element()
            .grow(1.0)
    });
    assert!(has_canvas(&mut ui));
    for label in ["Jan", "Apr", "0", "150", "North", "South"] {
        assert!(ui.has_text(label), "missing {label}: {:?}", texts(&mut ui));
    }
}

#[test]
fn hovering_a_category_shows_every_value() {
    let mut ui = TestHarness::new(600.0, 360.0, || {
        chart(ChartKind::Line, "Sales", sales())
            .into_element()
            .grow(1.0)
    });
    ui.scene();
    let feb = ui.find_text("Feb").expect("an axis label");
    // Straight above the label, inside the plot.
    ui.move_pointer(Point::new(feb.origin.x + feb.size.width / 2.0, 100.0));
    assert!(ui.has_text("North: 135"), "{:?}", texts(&mut ui));
    assert!(ui.has_text("South: 110"));
    let status = ui
        .all_by_role(Role::Status)
        .into_iter()
        .next()
        .expect("the tooltip is announced");
    assert!(status.name.contains("North: 135"));
}

#[test]
fn the_keyboard_moves_between_categories() {
    let mut ui = TestHarness::new(600.0, 360.0, || {
        chart(ChartKind::Bar, "Sales", sales())
            .description("North leads every month")
            .into_element()
            .grow(1.0)
    });
    let figure = ui.get_by_role(Role::Figure, "Sales");
    assert!(figure.focusable);
    ui.focus_role(Role::Figure, "Sales");
    ui.press("ArrowRight");
    assert!(ui.has_text("North: 120"));
    ui.press("End");
    assert!(ui.has_text("North: 90"));
    ui.press("ArrowLeft");
    assert!(ui.has_text("North: 150"));
    ui.press("Escape");
    assert!(!ui.has_text("North: 150"));
}

#[test]
fn charts_follow_their_signals() {
    let values = signal(vec![1.0, 2.0, 3.0]);
    let mut ui = TestHarness::new(500.0, 300.0, move || {
        chart(ChartKind::Area, "Visits", move || {
            ChartData::new()
                .categories(["a", "b", "c"])
                .series(Series::values("Visits", values.get()))
        })
        .format_value(|value| format!("{value:.0} visits"))
        .into_element()
        .grow(1.0)
    });
    assert!(ui.has_text("3 visits"));
    values.set(vec![100.0, 200.0, 400.0]);
    assert!(ui.has_text("400 visits"), "{:?}", texts(&mut ui));
    // One series: no legend unless asked.
    assert!(!ui.has_text("Visits"));
}

#[test]
fn scatter_plots_and_log_scales() {
    let mut ui = TestHarness::new(500.0, 300.0, || {
        chart(
            ChartKind::Scatter,
            "Growth",
            ChartData::new().series(Series::points("Users", [(1.0, 5.0), (2.0, 800.0)])),
        )
        .y_scale(ScaleKind::Log)
        .into_element()
        .grow(1.0)
    });
    assert!(ui.has_text("1000"));
    assert!(ui.has_text("1"));
}

#[test]
fn pies_show_shares_and_announce_slices() {
    let mut ui = TestHarness::new(500.0, 300.0, || {
        pie_chart(
            "Budget",
            vec![
                Slice::new("Rent", 50.0),
                Slice::new("Food", 30.0),
                Slice::new("Fun", 20.0),
            ],
        )
        .donut(0.6)
        .into_element()
        .grow(1.0)
    });
    assert!(has_canvas(&mut ui));
    assert!(ui.has_text("Rent · 50.0%"), "{:?}", texts(&mut ui));
    ui.focus_role(Role::Figure, "Budget");
    ui.press("ArrowRight");
    assert!(ui.has_text("Rent: 50 (50.0%)"), "{:?}", texts(&mut ui));
    ui.press("ArrowRight");
    assert!(ui.has_text("Food: 30 (30.0%)"));
}

fn texts(ui: &mut TestHarness) -> Vec<String> {
    ui.texts().into_iter().map(|info| info.text).collect()
}

#[test]
fn labels_and_tooltips_stay_inside_the_chart() {
    let mut ui = TestHarness::new(600.0, 360.0, || {
        chart(ChartKind::Bar, "Sales", sales())
            .into_element()
            .grow(1.0)
    });
    // Value labels sit in the gutter left of the plot, the top one fully visible.
    let top = ui.find_text("150").expect("the top value label");
    assert!(top.origin.x >= 0.0 && top.origin.y >= 0.0, "{top:?}");
    let jan = ui.find_text("Jan").expect("a category label");
    assert!(
        top.origin.x + top.size.width <= jan.origin.x,
        "{top:?} {jan:?}"
    );
    // The tooltip opens beside the hovered category, each line on one row.
    ui.move_pointer(Point::new(jan.origin.x + jan.size.width / 2.0, 120.0));
    let line = ui.find_text("North: 120").expect("the tooltip");
    assert!(line.size.width > line.size.height * 2.0, "{line:?}");
    assert!(line.origin.x > jan.origin.x, "{line:?}");
}

#[test]
fn hovering_a_slice_shows_its_share() {
    let mut ui = TestHarness::new(400.0, 300.0, || {
        pie_chart(
            "Budget",
            vec![Slice::new("Rent", 75.0), Slice::new("Food", 25.0)],
        )
        .into_element()
        .grow(1.0)
    });
    let rent = ui.find_text("Rent · 75.0%").expect("a legend entry");
    // The pie is left of the legend; its right half is "Rent".
    let center_y = 150.0;
    let pie_right = rent.origin.x - 40.0;
    ui.move_pointer(Point::new(pie_right, center_y));
    assert!(ui.has_text("Rent: 75 (75.0%)"), "{:?}", texts(&mut ui));
    ui.move_pointer(Point::new(1.0, 1.0));
    assert!(!ui.has_text("Rent: 75 (75.0%)"));
}
