//! An editable and sortable inventory. Pass --software with the software-renderer feature
//! to run the example without a graphics adapter.

use vitral::prelude::*;

fn main() -> vitral::Result {
    let preference = if std::env::args().any(|arg| arg == "--software") {
        RendererPreference::Software
    } else {
        RendererPreference::Auto
    };
    App::new()
        .renderer(preference)
        .window(
            WindowOptions::new("Inventory").size(580.0, 380.0),
            inventory,
        )
        .run()
}

#[derive(Clone)]
struct Product {
    name: String,
    quantity: u32,
}

fn inventory() -> impl View {
    let products = signal(
        (0..10_000)
            .map(|index| Product {
                name: format!("Item {}", index + 1),
                quantity: (index * 17 % 100) as u32,
            })
            .collect::<Vec<_>>(),
    );
    let selection = signal(None);
    let order = signal(None::<GridSort>);
    let grid = data_grid(
        "Inventory",
        vec![
            GridColumn::new("Product", 300.0).sortable().editable(),
            GridColumn::new("Quantity", 160.0).sortable().editable(),
        ],
        move || {
            products.with(|products| {
                let mut rows: Vec<_> = (0..products.len()).collect();
                if let Some(sort) = order.get() {
                    rows.sort_by(|&left, &right| {
                        let compare = if sort.column == 0 {
                            products[left].name.cmp(&products[right].name)
                        } else {
                            products[left].quantity.cmp(&products[right].quantity)
                        };
                        if sort.ascending {
                            compare
                        } else {
                            compare.reverse()
                        }
                    });
                }
                rows
            })
        },
        selection,
        move |&key, column| {
            products.with(|products| {
                if column == 0 {
                    products[key].name.clone()
                } else {
                    products[key].quantity.to_string()
                }
            })
        },
    )
    .sort(order)
    .on_edit(move |&key, column, value| {
        let value = value.trim();
        if column == 0 {
            if value.is_empty() {
                return Err("Enter a product name.".to_owned());
            }
            products.update(|products| products[key].name = value.to_owned());
        } else {
            let quantity = value
                .parse()
                .map_err(|_| "Enter a non-negative whole number.".to_owned())?;
            products.update(|products| products[key].quantity = quantity);
        }
        Ok(())
    });
    column((
        text("Inventory").bold().font_size(22.0),
        text("Select a cell, then press Enter or F2 to edit."),
        grid.into_element().grow(1.0).min_height(0.0),
    ))
    .padding(20.0)
    .gap(8.0)
}
