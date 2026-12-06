#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::include_modules!();

mod db;
mod setup;
mod utils;

use slint::{Model, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

fn clean_readme(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let t = line.trim_start();

        // Skip table rows and table separators
        if t.starts_with('|') {
            continue;
        }
        // Skip horizontal rules (---, ***, ___)
        if t.len() >= 3
            && (t.chars().all(|c| c == '-' || c == ' ')
                || t.chars().all(|c| c == '*' || c == ' ')
                || t.chars().all(|c| c == '_' || c == ' '))
        {
            continue;
        }
        // Skip code fence markers (but keep the code lines themselves)
        if t.starts_with("```") {
            continue;
        }

        // Strip leading # heading markers, then ** bold ** and backticks
        let stripped = t.trim_start_matches('#').trim_start();
        let clean = stripped.replace("**", "").replace('`', "");

        out.push_str(&clean);
        out.push('\n');
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MainWindow::new()?;
    window.set_app_version(env!("CARGO_PKG_VERSION").into());
    window.set_about_readme(clean_readme(include_str!("../README.md")).into());
    window.show()?;
    window.window().set_maximized(true);

    let conn = Rc::new(db::init_db("librepos.db")?);

    // Load menu items
    let db_menu_items = db::menu::get_all_menu_items(&conn)?;
    let menu_items: Rc<VecModel<MenuItem>> = Rc::new(VecModel::from(
        db_menu_items
            .into_iter()
            .map(|item| MenuItem {
                id: item.id as i32,
                name: item.name.into(),
                code: item.code.unwrap_or_default().into(),
                price: item.price as f32,
                category: item.category.into(),
            })
            .collect::<Vec<_>>(),
    ));
    window.set_menu_items(menu_items.clone().into());

    // Filtered model
    let filtered_menu_items: Rc<VecModel<MenuItem>> = Rc::new(VecModel::from(
        (0..menu_items.row_count())
            .map(|i| menu_items.row_data(i).unwrap())
            .collect::<Vec<_>>(),
    ));
    window.set_filtered_menu_items(filtered_menu_items.clone().into());

    // Categories (derived)
    let menu_categories: Rc<VecModel<slint::SharedString>> =
        Rc::new(VecModel::default());
    window.set_menu_categories(menu_categories.clone().into());
    utils::refresh_menu_categories(&menu_items, &menu_categories);

    // Load areas
    let areas: Rc<VecModel<TableArea>> = Rc::new(VecModel::default());
    window.set_areas(areas.clone().into());
    setup::areas::rebuild_areas(&conn, &areas);

    // Shared current ingredient model
    let current_ingredients: Rc<
        RefCell<Option<Rc<VecModel<IngredientRow>>>>,
    > = Rc::new(RefCell::new(None));

    // Order lines model
    let order_lines: Rc<VecModel<OrderLine>> = Rc::new(VecModel::default());
    window.set_order_lines(order_lines.clone().into());

    // Setup callbacks
    setup::menu::setup_menu_callbacks(
        &window,
        conn.clone(),
        menu_items.clone(),
        filtered_menu_items.clone(),
        menu_categories.clone(),
        current_ingredients,
    );
    setup::menu::setup_menu_search(
        &window,
        menu_items.clone(),
        filtered_menu_items.clone(),
    );
    setup::order_lines::setup_order_callbacks(&window, order_lines.clone());
    setup::areas::setup_area_callbacks(&window, conn.clone(), areas.clone());
    setup::settings::load_settings(&window, &conn);
    setup::settings::setup_settings_persistence(&window, conn.clone());
    setup::settings::load_settings(&window, &conn);
    setup::settings::setup_settings_persistence(&window, conn.clone());
    setup::theme::setup_theme(&window, conn.clone());
    setup::order_persistence::setup_order_persistence(
        &window,
        conn.clone(),
        order_lines.clone(),
        menu_items.clone(),
        areas.clone(),
    );

    // Report models
    let report_top_items: Rc<VecModel<ReportItem>> = Rc::new(VecModel::default());
    let report_payments: Rc<VecModel<ReportPayment>> = Rc::new(VecModel::default());
    let report_days: Rc<VecModel<ReportDay>> = Rc::new(VecModel::default());
    let report_bills: Rc<VecModel<ReportBill>> = Rc::new(VecModel::default());

    window.set_report_top_items(report_top_items.clone().into());
    window.set_report_payment_breakdown(report_payments.clone().into());
    window.set_report_daily_sales(report_days.clone().into());
    window.set_report_bills(report_bills.clone().into());

    setup::reports::setup_reports_callbacks(
        &window,
        conn.clone(),
        report_top_items.clone(),
        report_payments.clone(),
        report_days.clone(),
        report_bills.clone(),
    );

    // Date picker state + callbacks
    let calendar_state = Rc::new(RefCell::new(setup::date_picker::CalendarState {
        target: String::new(),
        year: 2026,
        month: 1,
    }));
    setup::date_picker::setup_date_picker(&window, calendar_state);

    // Shortcuts: load from DB, build display model, wire handler
    let shortcut_map = setup::shortcuts::load_shortcuts(&conn);
    setup::shortcuts::refresh_shortcut_entries(&window, &shortcut_map);
    setup::shortcuts::setup_shortcuts(
        &window,
        conn.clone(),
        shortcut_map.clone(),
    );

    window.on_quit(|| {
        std::process::exit(0);
    });

    window.run()?;
    Ok(())
}
