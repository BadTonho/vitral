//! A purchase order, as in a business application: text and number fields, a select, check
//! boxes, validation, and a total that follows what is typed.
//!
//! Run with `cargo run -p vitral --example order_form`.

use vitral::prelude::*;
use vitral::view::ElementRef;

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Purchase order").size(520.0, 640.0),
            order_form,
        )
        .run()
}

fn labelled(name: &'static str, control: impl FnOnce(ElementRef) -> Element) -> Element {
    let theme = use_theme();
    let caption = ElementRef::new();
    column((
        text(name)
            .element_ref(caption)
            .color(move || theme.get().colors.muted_text),
        control(caption),
    ))
    .gap(4.0)
}

pub fn order_form() -> impl View {
    let theme = use_theme();
    let supplier = signal(String::new());
    let payment = signal(None::<&'static str>);
    let quantity = signal(Some(1_u32));
    let price = signal(Some(0.0_f64));
    let urgent = signal(false);
    let accepted = signal(false);
    let tried = signal(false);
    let placed = signal(false);
    let total = memo(move || {
        let base = f64::from(quantity.get().unwrap_or(0)) * price.get().unwrap_or(0.0);
        if urgent.get() { base * 1.1 } else { base }
    });
    let problem = memo(move || {
        if supplier.with(|supplier| supplier.trim().is_empty()) {
            Some("Enter the supplier.")
        } else if payment.get().is_none() {
            Some("Choose how to pay.")
        } else if quantity.get().unwrap_or(0) == 0 {
            Some("Enter a quantity.")
        } else if !accepted.get() {
            Some("Accept the purchase terms.")
        } else {
            None
        }
    });
    let shown_problem = move || if tried.get() { problem.get() } else { None };
    let place = move || {
        tried.set(true);
        placed.set(problem.get_untracked().is_none());
    };
    let money = NumberFormat::new().grouping_separator(',').precision(2);
    let written = money.clone();
    column((
        text("New purchase order").font_size(20.0).bold(),
        labelled("Supplier", move |caption| {
            text_field(supplier)
                .labelled_by(caption)
                .max_length(60)
                .invalid(move || shown_problem() == Some("Enter the supplier."))
                .into_element()
        }),
        labelled("Payment", move |caption| {
            select(payment, || {
                vec![
                    SelectOption::new(Some("transfer"), "Bank transfer"),
                    SelectOption::new(Some("invoice"), "Invoice, 30 days"),
                    SelectOption::new(Some("card"), "Company card"),
                ]
            })
            .placeholder("Choose")
            .labelled_by(caption)
            .into_element()
        }),
        labelled("Quantity", move |caption| {
            number_field(quantity)
                .range(0.0..=10_000.0)
                .labelled_by(caption)
                .into_element()
        }),
        labelled("Unit price", move |caption| {
            number_field(price)
                .range(0.0..=1_000_000.0)
                .step(0.5)
                .format(money)
                .labelled_by(caption)
                .leading(text("$"))
                .into_element()
        }),
        checkbox(urgent, "Urgent delivery (+10 %)"),
        checkbox(accepted, "I accept the purchase terms"),
        text(move || {
            format!(
                "Total: ${}",
                written.write(total.get(), written.fixed_precision())
            )
        })
        .font_size(18.0),
        text(move || shown_problem().unwrap_or_default())
            .color(move || theme.get().colors.danger)
            .hidden(move || shown_problem().is_none()),
        text("Order placed.")
            .color(move || theme.get().colors.success)
            .hidden(move || !placed.get()),
        button("Place order")
            .emphasis(Emphasis::Primary)
            .align_self(Align::Start)
            .on_click(place),
    ))
    .gap(12.0)
    .padding(24.0)
    .grow(1.0)
    .scroll(ScrollAxes::Vertical)
}
