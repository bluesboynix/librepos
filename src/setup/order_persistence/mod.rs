mod helpers;

use crate::{MainWindow, MenuItem, OrderLine, TableArea};
use crate::db;
use crate::setup::areas::rebuild_areas;
use helpers::{get_or_create_order_id, save_bill_to_order};
use slint::{ComponentHandle, Model, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub fn setup_order_persistence(
    window: &MainWindow,
    conn: Rc<rusqlite::Connection>,
    order_lines: Rc<VecModel<OrderLine>>,
    menu_items: Rc<VecModel<MenuItem>>,
    areas: Rc<VecModel<TableArea>>,
) {
    let open_orders: Rc<RefCell<HashMap<String, i64>>> =
        Rc::new(RefCell::new(HashMap::new()));

    // ==================== OPEN TABLE ====================
    let weak_window_open = window.as_weak();
    let weak_order_lines_open = Rc::downgrade(&order_lines);
    let conn_open = conn.clone();
    let open_orders_open = open_orders.clone();
    window.on_open_table(move |table_name: slint::SharedString| {
        let table = table_name.to_string();
        let (Some(window), Some(order_model)) = (
            weak_window_open.upgrade(),
            weak_order_lines_open.upgrade(),
        ) else {
            return;
        };

        order_model.set_vec(Vec::<OrderLine>::new());

        // Reset payment-related fields for a fresh bill view
        window.set_payment_mode(0);
        window.set_split_cash_text("".into());
        window.set_split_upi_text("".into());
        window.set_split_card_text("".into());
        

        let order_id = if let Some(id) = open_orders_open.borrow().get(&table) {
            Some(*id)
        } else {
            db::orders::get_open_order_by_table(&conn_open, &table)
                .ok()
                .flatten()
                .map(|o| o.id)
        };

        match order_id {
            Some(id) => {
                if let Ok(items) = db::orders::get_order_items(&conn_open, id) {
                    let lines: Vec<OrderLine> = items
                        .into_iter()
                        .map(|item| OrderLine {
                            name: item.name.into(),
                            price: item.price as f32,
                            quantity: item.quantity,
                            note: item.note.into(),
                        })
                        .collect();
                    order_model.set_vec(lines);
                }
                if let Ok(Some(order)) =
                    db::orders::get_open_order_by_table(&conn_open, &table)
                {
                    window.set_bill_subtotal(order.subtotal as f32);
                    window.set_bill_gst(order.gst as f32);
                    window.set_bill_total(order.total as f32);
                    window.set_packaging_text(
                        format!("{:.2}", order.packaging).into(),
                    );
                    window.set_delivery_text(
                        format!("{:.2}", order.delivery).into(),
                    );
                    window.set_discount_text(
                        format!("{:.2}", order.discount).into(),
                    );
                    window.set_customer_name(order.customer_name.into());
                    window.set_customer_phone(order.customer_phone.into());
                    window.set_customer_address(order.customer_address.into());
                    window.set_bill_notes(order.notes.into());
                }
                open_orders_open.borrow_mut().insert(table.clone(), id);
            }
            None => {
                window.set_bill_subtotal(0.0);
                window.set_bill_gst(0.0);
                window.set_bill_total(0.0);
                window.set_packaging_text("0.00".into());
                window.set_delivery_text("0.00".into());
                window.set_discount_text("0.00".into());
                window.set_customer_name("".into());
                window.set_customer_phone("".into());
                window.set_customer_address("".into());
                window.set_bill_notes("".into());          
            }
        }

        window.set_current_bill_table(table_name.clone());
        window.set_current_view(4);
    });

    // ==================== SAVE ORDER (PRINT) ====================
    let weak_window_save = window.as_weak();
    let weak_order_lines_save = Rc::downgrade(&order_lines);
    let conn_save = conn.clone();
    let open_orders_save = open_orders.clone();
    let areas_save = areas.clone();
    let menu_items_save = menu_items.clone();
    window.on_save_order(move || {
        let (Some(window), Some(order_model)) = (
            weak_window_save.upgrade(),
            weak_order_lines_save.upgrade(),
        ) else {
            return;
        };

        let table = window.get_current_bill_table().to_string();
        let order_id =
            get_or_create_order_id(&conn_save, &open_orders_save, &table);

        save_bill_to_order(
            &conn_save,
            order_id,
            &order_model,
            &menu_items_save,
            &window,
        );
        rebuild_areas(&conn_save, &areas_save);
    });

    // ==================== SAVE & CLOSE ORDER ====================
    let weak_window_save_close = window.as_weak();
    let weak_order_lines_save_close = Rc::downgrade(&order_lines);
    let conn_save_close = conn.clone();
    let open_orders_save_close = open_orders.clone();
    let areas_save_close = areas.clone();
    let menu_items_close = menu_items.clone();
    window.on_save_and_close_order(move || {
        let (Some(window), Some(order_model)) = (
            weak_window_save_close.upgrade(),
            weak_order_lines_save_close.upgrade(),
        ) else {
            return;
        };

        let table = window.get_current_bill_table().to_string();
        let order_id = get_or_create_order_id(
            &conn_save_close,
            &open_orders_save_close,
            &table,
        );

        save_bill_to_order(
            &conn_save_close,
            order_id,
            &order_model,
            &menu_items_close,
            &window,
        );

        // Reuse existing bill_no if present (e.g. when editing a closed bill),
        // otherwise generate a fresh one.
        let existing_bill_no: Option<String> = conn_save_close
            .query_row(
                "SELECT bill_no FROM orders WHERE id = ?1",
                [order_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .ok()
            .flatten();

        let bill_no = match existing_bill_no {
            Some(existing) if !existing.is_empty() => existing,
            _ => db::sequences::next_bill_number(&conn_save_close)
                .unwrap_or_default(),
        };

        let area_name = table.split(' ').next().unwrap_or("").to_string();
        let payment_status =
            helpers::payment_status_for_mode(window.get_payment_mode());

        let _ = db::orders::close_order(
            &conn_save_close,
            order_id,
            &bill_no,
            &area_name,
            payment_status,
        );

        open_orders_save_close.borrow_mut().remove(&table);
        rebuild_areas(&conn_save_close, &areas_save_close);

        order_model.set_vec(Vec::<OrderLine>::new());
        window.set_current_view(0);
    });

    // ==================== DASHBOARD (SAVE OPEN & GO BACK) ====================
    let weak_window_back = window.as_weak();
    let weak_order_lines_back = Rc::downgrade(&order_lines);
    let conn_back = conn.clone();
    let open_orders_back = open_orders.clone();
    let areas_back = areas.clone();
    let menu_items_back = menu_items.clone();
    window.on_close_bill(move || {
        let (Some(window), Some(order_model)) = (
            weak_window_back.upgrade(),
            weak_order_lines_back.upgrade(),
        ) else {
            return;
        };

        let subtotal = window.get_bill_subtotal() as f64;
        let packaging = window.get_packaging_text().parse::<f64>().unwrap_or(0.0);
        let delivery = window.get_delivery_text().parse::<f64>().unwrap_or(0.0);
        let discount = window.get_discount_text().parse::<f64>().unwrap_or(0.0);

        if order_model.row_count() == 0
            && subtotal == 0.0
            && packaging == 0.0
            && delivery == 0.0
            && discount == 0.0
        {
            order_model.set_vec(Vec::<OrderLine>::new());
            window.set_current_view(0);
            return;
        }

        let table = window.get_current_bill_table().to_string();
        let order_id =
            get_or_create_order_id(&conn_back, &open_orders_back, &table);

        save_bill_to_order(
            &conn_back,
            order_id,
            &order_model,
            &menu_items_back,
            &window,
        );

        rebuild_areas(&conn_back, &areas_back);
        order_model.set_vec(Vec::<OrderLine>::new());
        window.set_current_view(0);
    });

    // ==================== MOVE TABLE ====================
    let weak_window_move = window.as_weak();
    let conn_move = conn.clone();
    let open_orders_move = open_orders.clone();
    let areas_move = areas.clone();
    window.on_move_table(move |new_table_name: slint::SharedString| {
        let Some(window) = weak_window_move.upgrade() else {
            return;
        };

        let new_table = new_table_name.to_string();
        let old_table = window.get_current_bill_table().to_string();
        if old_table == new_table || new_table.is_empty() {
            return;
        }

        let old_order_id = open_orders_move
            .borrow()
            .get(&old_table)
            .copied()
            .or_else(|| {
                db::orders::get_open_order_by_table(&conn_move, &old_table)
                    .ok()
                    .flatten()
                    .map(|o| o.id)
            });

        let new_order_id = open_orders_move
            .borrow()
            .get(&new_table)
            .copied()
            .or_else(|| {
                db::orders::get_open_order_by_table(&conn_move, &new_table)
                    .ok()
                    .flatten()
                    .map(|o| o.id)
            });

        if new_order_id.is_some() {
            return;
        }

        if let Some(order_id) = old_order_id {
            let _ = db::orders::update_order_table(
                &conn_move,
                order_id,
                &new_table,
            );
            open_orders_move.borrow_mut().remove(&old_table);
            open_orders_move
                .borrow_mut()
                .insert(new_table.clone(), order_id);
        }

        window.set_current_bill_table(new_table_name.clone());
        rebuild_areas(&conn_move, &areas_move);
    });

    // ==================== PREVIEW OPEN BILL ====================
    let weak_window_preview = window.as_weak();
    let conn_preview = conn.clone();
    let open_orders_preview = open_orders.clone();
    let order_lines_preview = order_lines.clone();
    let menu_items_preview = menu_items.clone();
    window.on_preview_open_bill(move || {
        let Some(window) = weak_window_preview.upgrade() else {
            return;
        };

        let table = window.get_current_bill_table().to_string();
        if table.is_empty() {
            return;
        }

        // Save the current state to DB so we can read it back
        let order_id = get_or_create_order_id(
            &conn_preview,
            &open_orders_preview,
            &table,
        );

        save_bill_to_order(
            &conn_preview,
            order_id,
            &order_lines_preview,
            &menu_items_preview,
            &window,
        );

        // Load the fresh detail
        let Ok(Some(detail)) =
            db::reports::get_bill_detail(&conn_preview, order_id)
            else {
                return;
            };

        // Convert to Slint-friendly structs
        let items: Vec<crate::BillLine> = detail
            .items
            .into_iter()
            .map(|i| crate::BillLine {
                name: i.name.into(),
                category: i.category.into(),
                quantity: i.quantity,
                unit_price: format!("{:.2}", i.unit_price).into(),
                line_total: format!("{:.2}", i.line_total).into(),
                note: i.note.into(),
            })
            .collect();

        let payments: Vec<crate::BillPayment> = detail
            .payments
            .into_iter()
            .map(|p| crate::BillPayment {
                method: p.method.into(),
                amount: format!("{:.2}", p.amount).into(),
            })
            .collect();

        // Friendly fallbacks for an open (unsaved-bill) order
        let bill_no_display = if detail.bill_no.is_empty() {
            "DRAFT".to_string()
        } else {
            detail.bill_no.clone()
        };
        let closed_at_display = if detail.closed_at.is_empty() {
            "(open order)".to_string()
        } else {
            detail.closed_at.clone()
        };
        let payment_status_display = if detail.payment_status.is_empty() {
            "open".to_string()
        } else {
            detail.payment_status.clone()
        };

        window.set_current_bill_detail(crate::BillDetail {
            id: detail.id as i32,
            bill_no: bill_no_display.into(),
            table_name: detail.table_name.into(),
            area_name: detail.area_name.into(),
            closed_at: closed_at_display.into(),
            payment_status: payment_status_display.into(),
            status: detail.status.into(),
            void_reason: detail.void_reason.into(),
            voided_at: detail.voided_at.into(),
            subtotal: format!("{:.2}", detail.subtotal).into(),
            cgst: format!("{:.2}", detail.cgst).into(),
            sgst: format!("{:.2}", detail.sgst).into(),
            gst: format!("{:.2}", detail.gst).into(),
            packaging: format!("{:.2}", detail.packaging).into(),
            delivery: format!("{:.2}", detail.delivery).into(),
            discount: format!("{:.2}", detail.discount).into(),
            total: format!("{:.2}", detail.total).into(),
            customer_name: detail.customer_name.into(),
            customer_phone: detail.customer_phone.into(),
            customer_address: detail.customer_address.into(),
            notes: detail.notes.into(),
            items: Rc::new(VecModel::from(items)).into(),
            payments: Rc::new(VecModel::from(payments)).into(),
            edit_history: Rc::new(VecModel::<slint::SharedString>::default())
                .into(),
        });

        window.set_bill_preview_open(true);
    });

    // ==================== REMOVE ORDER ====================
    let weak_window_remove = window.as_weak();
    let conn_remove = conn.clone();
    let open_orders_remove = open_orders.clone();
    let order_lines_remove = order_lines.clone();
    let areas_remove = areas.clone();
    window.on_remove_order_confirmed(move || {
        let Some(window) = weak_window_remove.upgrade() else {
            return;
        };

        let table = window.get_current_bill_table().to_string();
        if table.is_empty() {
            return;
        }

        // Get the order id (cache or DB)
        let order_id = open_orders_remove
            .borrow()
            .get(&table)
            .copied()
            .or_else(|| {
                db::orders::get_open_order_by_table(&conn_remove, &table)
                    .ok()
                    .flatten()
                    .map(|o| o.id)
            });

        if let Some(id) = order_id {
            let _ = db::orders::delete_open_order(&conn_remove, id);
            open_orders_remove.borrow_mut().remove(&table);
        }

        // Clear in-memory model
        order_lines_remove.set_vec(Vec::<OrderLine>::new());

        // Refresh dashboard
        rebuild_areas(&conn_remove, &areas_remove);

        // Return to Dashboard
        window.set_current_view(0);
    });

    // Cancel handler — nothing to do
    let weak_window_cancel = window.as_weak();
    window.on_remove_order_cancelled(move || {
        let _ = weak_window_cancel.upgrade();  // keep handle alive
    });

    // ==================== AUTOSAVE ====================
    let weak_window_autosave = window.as_weak();
    let conn_autosave = conn.clone();
    let order_lines_autosave = order_lines.clone();
    let menu_items_autosave = menu_items.clone();
    let areas_autosave = areas.clone();
    let open_orders_autosave = open_orders.clone();
    window.on_autosave_order(move || {
        let Some(window) = weak_window_autosave.upgrade() else {
            return;
        };

        let table = window.get_current_bill_table().to_string();
        if table.is_empty() {
            return;
        }

        // If all items were removed, delete the open order (if any)
        if order_lines_autosave.row_count() == 0 {
            if let Ok(Some(existing)) =
                db::orders::get_open_order_by_table(&conn_autosave, &table)
            {
                let _ = db::orders::delete_open_order(&conn_autosave, existing.id);
                open_orders_autosave.borrow_mut().remove(&table);
                rebuild_areas(&conn_autosave, &areas_autosave);
            }
            return;
        }

        // Otherwise create/update the order
        let order_id = get_or_create_order_id(
            &conn_autosave,
            &open_orders_autosave,
            &table,
        );

        save_bill_to_order(
            &conn_autosave,
            order_id,
            &order_lines_autosave,
            &menu_items_autosave,
            &window,
        );

        rebuild_areas(&conn_autosave, &areas_autosave);
    });
}
