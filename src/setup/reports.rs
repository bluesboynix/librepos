use crate::{
    BillDetail, BillLine, BillPayment, MainWindow, ReportBill, ReportDay,
    ReportItem, ReportPayment, ReportSummary,
};
use crate::db;
use slint::{ComponentHandle, Model, VecModel};
use std::rc::Rc;

fn sum_bills_total(bills: &[db::reports::BillRow]) -> f64 {
    bills
        .iter()
        .filter(|x| x.status == "closed")
        .map(|x| x.total)
        .sum()
}

fn nice_label(v: f64) -> String {
    if v <= 0.0 {
        return "0".to_string();
    }
    if v < 1000.0 {
        return format!("{:.0}", v);
    }
    if v < 1_000_000.0 {
        return format!("{:.1}K", v / 1000.0);
    }
    format!("{:.1}M", v / 1_000_000.0)
}

fn sort_bills_rows(rows: &mut Vec<ReportBill>, column: &str, ascending: bool) {
    use std::cmp::Ordering;
    rows.sort_by(|a, b| {
        let ord = match column {
            "bill_no" => a.bill_no.as_str().cmp(b.bill_no.as_str()),
            "table_name" => a.table_name.as_str().cmp(b.table_name.as_str()),
            "area_name" => a.area_name.as_str().cmp(b.area_name.as_str()),
            "total" => {
                let ta: f64 = a.total.as_str().parse().unwrap_or(0.0);
                let tb: f64 = b.total.as_str().parse().unwrap_or(0.0);
                ta.partial_cmp(&tb).unwrap_or(Ordering::Equal)
            }
            "closed_at" => a.closed_at.as_str().cmp(b.closed_at.as_str()),
            "status" => a.status.as_str().cmp(b.status.as_str()),
            "payment_methods" => {
                a.payment_methods.as_str().cmp(b.payment_methods.as_str())
            }
            "customer_name" => {
                a.customer_name.as_str().cmp(b.customer_name.as_str())
            }
            "customer_phone" => {
                a.customer_phone.as_str().cmp(b.customer_phone.as_str())
            }
            _ => Ordering::Equal,
        };
        if ascending { ord } else { ord.reverse() }
    });
}

fn set_sorted_bills(
    window: &MainWindow,
    bills_model: &Rc<VecModel<ReportBill>>,
    mut rows: Vec<ReportBill>,
) {
    let column = window.get_bills_sort_column().to_string();
    let ascending = window.get_bills_sort_ascending();
    sort_bills_rows(&mut rows, &column, ascending);
    bills_model.set_vec(rows);
}

fn run_report(
    conn: &rusqlite::Connection,
    window: &MainWindow,
    from: &str,
    to: &str,
    top_items: &Rc<VecModel<ReportItem>>,
    payments: &Rc<VecModel<ReportPayment>>,
    days: &Rc<VecModel<ReportDay>>,
    bills: &Rc<VecModel<ReportBill>>,
) {
    // Summary
    if let Ok(s) = db::reports::get_summary(conn, from, to) {
        window.set_report_summary(ReportSummary {
            total_sales: format!("{:.2}", s.total_sales).into(),
            order_count: s.order_count as i32,
            avg_order: format!("{:.2}", s.avg_order).into(),
        });
    }

    let cat = window.get_report_active_category().to_string();
    // top items
    if let Ok(items) = db::reports::get_top_items(conn, from, to, 20, &cat) {
        let rows: Vec<ReportItem> = items
            .into_iter()
            .map(|i| ReportItem {
                name: i.name.into(),
                category: i.category.into(),
                quantity: i.quantity as i32,
                revenue: format!("{:.2}", i.revenue).into(),
            })
            .collect();
        top_items.set_vec(rows);
    }

    // Payments
    if let Ok(p) = db::reports::get_payment_breakdown(conn, from, to) {
        let rows: Vec<ReportPayment> = p
            .into_iter()
            .map(|x| ReportPayment {
                method: x.method.into(),
                amount: format!("{:.2}", x.amount).into(),
                count: x.count as i32,
            })
            .collect();
        payments.set_vec(rows);
    }

    // Daily sales
    if let Ok(d) = db::reports::get_daily_sales(conn, from, to) {
        let rows: Vec<ReportDay> = d
            .into_iter()
            .map(|x| ReportDay {
                date: x.date.into(),
                sales: x.sales as f32,
                sales_display: format!("{:.2}", x.sales).into(),
                orders: x.orders as i32,
            })
            .collect();

        let max_sale = rows
            .iter()
            .map(|d| d.sales)
            .fold(0.0f32, f32::max);
        window.set_report_max_daily_sale(max_sale);
        window.set_report_max_daily_sale_text(
            format!("{:.2}", max_sale).into(),
        );

        let max_f = max_sale as f64;
        let ticks: Vec<slint::SharedString> = vec![
            nice_label(max_f).into(),
            nice_label(max_f * 0.75).into(),
            nice_label(max_f * 0.5).into(),
            nice_label(max_f * 0.25).into(),
            nice_label(0.0).into(),
        ];
        window.set_report_y_labels(Rc::new(VecModel::from(ticks)).into());

        days.set_vec(rows);
    }

    // Bills + total
    if let Ok(b) = db::reports::get_bills(
        conn,
        from,
        to,
        100,
        window.get_bills_show_voided(),
        "",
    ) {
        let total = sum_bills_total(&b);
        window.set_report_bills_total_text(format!("{:.2}", total).into());

        let rows: Vec<ReportBill> = b
            .into_iter()
            .map(|x| ReportBill {
                id: x.id as i32,
                bill_no: x.bill_no.into(),
                table_name: x.table_name.into(),
                area_name: x.area_name.into(),
                total: format!("{:.2}", x.total).into(),
                closed_at: x.closed_at.into(),
                payment_status: x.payment_status.into(),
                status: x.status.into(),
                void_reason: x.void_reason.into(),
                edit_count: x.edit_count,
                payment_methods: x.payment_methods.into(),
                customer_name: x.customer_name.into(),
                customer_phone: x.customer_phone.into(),
            })
            .collect();
        set_sorted_bills(window, bills, rows);
    }
}

fn compute_range(conn: &rusqlite::Connection, kind: i32) -> (String, String) {
    match kind {
        0 => {
            let today: String = conn
                .query_row(
                    "SELECT date('now', 'localtime')",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or_default();
            (today.clone(), today)
        }
        1 => {
            let from: String = conn
                .query_row(
                    "SELECT date('now', 'localtime', '-6 days')",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or_default();
            let to: String = conn
                .query_row(
                    "SELECT date('now', 'localtime')",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or_default();
            (from, to)
        }
        2 => {
            let from: String = conn
                .query_row(
                    "SELECT date('now', 'localtime', 'start of month')",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or_default();
            let to: String = conn
                .query_row(
                    "SELECT date('now', 'localtime')",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or_default();
            (from, to)
        }
        _ => {
            let today: String = conn
                .query_row(
                    "SELECT date('now', 'localtime')",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or_default();
            (today.clone(), today)
        }
    }
}

pub fn setup_reports_callbacks(
    window: &MainWindow,
    conn: Rc<rusqlite::Connection>,
    top_items: Rc<VecModel<ReportItem>>,
    payments: Rc<VecModel<ReportPayment>>,
    days: Rc<VecModel<ReportDay>>,
    bills: Rc<VecModel<ReportBill>>,
) {
    // ==================== LOAD REPORTS ====================
    let weak_window_refresh = window.as_weak();
    let conn_refresh = conn.clone();
    let top_items_r = top_items.clone();
    let payments_r = payments.clone();
    let days_r = days.clone();
    let bills_r = bills.clone();
    window.on_load_reports(move |from, to| {
        if let Some(window) = weak_window_refresh.upgrade() {
            run_report(
                &conn_refresh,
                &window,
                &from.to_string(),
                &to.to_string(),
                &top_items_r,
                &payments_r,
                &days_r,
                &bills_r,
            );
        }
    });

    // ==================== FILTER TOP ITEMS BY CATEGORY ====================
    let weak_window_cat = window.as_weak();
    let conn_cat = conn.clone();
    let top_items_cat = top_items.clone();
    window.on_filter_top_items(move |category| {
        let Some(window) = weak_window_cat.upgrade() else {
            return;
        };
        window.set_report_active_category(category.clone());

        let from = window.get_report_from_date().to_string();
        let to = window.get_report_to_date().to_string();
        let cat = category.to_string();

        if let Ok(items) =
            db::reports::get_top_items(&conn_cat, &from, &to, 20, &cat)
        {
            let rows: Vec<ReportItem> = items
                .into_iter()
                .map(|i| ReportItem {
                    name: i.name.into(),
                    category: i.category.into(),
                    quantity: i.quantity as i32,
                    revenue: format!("{:.2}", i.revenue).into(),
                })
                .collect();
            top_items_cat.set_vec(rows);
        }
    });

    // ==================== QUICK RANGE ====================
    let weak_window_qr = window.as_weak();
    let conn_qr = conn.clone();
    let top_items_qr = top_items.clone();
    let payments_qr = payments.clone();
    let days_qr = days.clone();
    let bills_qr = bills.clone();
    window.on_reports_quick_range(move |kind| {
        let Some(window) = weak_window_qr.upgrade() else {
            return;
        };
        let (from, to) = compute_range(&conn_qr, kind);
        window.set_report_from_date(from.clone().into());
        window.set_report_to_date(to.clone().into());
        run_report(
            &conn_qr,
            &window,
            &from,
            &to,
            &top_items_qr,
            &payments_qr,
            &days_qr,
            &bills_qr,
        );
    });

    // ==================== LOAD BILL DETAIL ====================
    let weak_window_bill = window.as_weak();
    let conn_bill = conn.clone();
    window.on_load_bill_detail(move |order_id| {
        let Some(window) = weak_window_bill.upgrade() else {
            return;
        };
        let Some(detail) =
            db::reports::get_bill_detail(&conn_bill, order_id as i64)
                .ok()
                .flatten()
            else {
                return;
            };

        let items: Vec<BillLine> = detail
            .items
            .into_iter()
            .map(|i| BillLine {
                name: i.name.into(),
                category: i.category.into(),
                quantity: i.quantity,
                unit_price: format!("{:.2}", i.unit_price).into(),
                line_total: format!("{:.2}", i.line_total).into(),
                note: i.note.into(),
            })
            .collect();

        let payments: Vec<BillPayment> = detail
            .payments
            .into_iter()
            .map(|p| BillPayment {
                method: p.method.into(),
                amount: format!("{:.2}", p.amount).into(),
            })
            .collect();

        let edit_history: Vec<slint::SharedString> = detail
            .edit_history
            .into_iter()
            .map(slint::SharedString::from)
            .collect();

        window.set_current_bill_detail(BillDetail {
            id: detail.id as i32,
            bill_no: detail.bill_no.into(),
            table_name: detail.table_name.into(),
            area_name: detail.area_name.into(),
            closed_at: detail.closed_at.into(),
            payment_status: detail.payment_status.into(),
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
            edit_history: Rc::new(VecModel::from(edit_history)).into(),
        });
        window.set_bills_detail_open(true);
    });

    // ==================== CLEAR BILL DETAIL ====================
    let weak_window_clear = window.as_weak();
    window.on_clear_bill_detail(move || {
        if let Some(window) = weak_window_clear.upgrade() {
            window.set_bills_detail_open(false);
        }
    });

    // ==================== VOID BILL ====================
    let weak_window_v = window.as_weak();
    let conn_v = conn.clone();
    window.on_perform_void(move || {
        let Some(window) = weak_window_v.upgrade() else {
            return;
        };
        let detail = window.get_current_bill_detail();
        let reason = window.get_void_reason().to_string();
        let _ = db::orders::void_order(&conn_v, detail.id as i64, &reason);
        window.set_void_reason("".into());
        window.set_bills_detail_open(false);
        let from = window.get_report_from_date().to_string();
        let to = window.get_report_to_date().to_string();
        window.invoke_load_reports(from.into(), to.into());
    });

    // ==================== REVIVE BILL ====================
    let weak_window_rv = window.as_weak();
    let conn_rv = conn.clone();
    window.on_revive(move || {
        let Some(window) = weak_window_rv.upgrade() else {
            return;
        };
        let detail = window.get_current_bill_detail();
        let _ = db::orders::revive_order(&conn_rv, detail.id as i64);
        window.set_bills_detail_open(false);
        let from = window.get_report_from_date().to_string();
        let to = window.get_report_to_date().to_string();
        window.invoke_load_reports(from.into(), to.into());
    });

    // ==================== TOGGLE VOIDED ====================
    let weak_window_t = window.as_weak();
    let conn_t = conn.clone();
    let bills_t = bills.clone();
    window.on_toggle_voided(move || {
        if let Some(window) = weak_window_t.upgrade() {
            let current = window.get_bills_show_voided();
            window.set_bills_show_voided(!current);
            let from = window.get_report_from_date().to_string();
            let to = window.get_report_to_date().to_string();
            let query = window.get_bills_search_text().to_string();
            let include_voided = !current;

            if let Ok(b) = db::reports::get_bills(
                &conn_t, &from, &to, 100, include_voided, &query,
            ) {
                let total = sum_bills_total(&b);
                window.set_report_bills_total_text(format!("{:.2}", total).into());

                let rows: Vec<ReportBill> = b
                    .into_iter()
                    .map(|x| ReportBill {
                        id: x.id as i32,
                        bill_no: x.bill_no.into(),
                        table_name: x.table_name.into(),
                        area_name: x.area_name.into(),
                        total: format!("{:.2}", x.total).into(),
                        closed_at: x.closed_at.into(),
                        payment_status: x.payment_status.into(),
                        status: x.status.into(),
                        void_reason: x.void_reason.into(),
                        edit_count: x.edit_count,
                        payment_methods: x.payment_methods.into(),
                        customer_name: x.customer_name.into(),
                        customer_phone: x.customer_phone.into(),
                    })
                    .collect();
                set_sorted_bills(&window, &bills_t, rows);
            }
        }
    });

    // ==================== FILTER BILLS ====================
    let weak_window_filt = window.as_weak();
    let conn_filt = conn.clone();
    let bills_filt = bills.clone();
    window.on_filter_bills(move |query| {
        let Some(window) = weak_window_filt.upgrade() else {
            return;
        };
        let from = window.get_report_from_date().to_string();
        let to = window.get_report_to_date().to_string();
        let include_voided = window.get_bills_show_voided();
        let q = query.to_string();

        if let Ok(b) =
            db::reports::get_bills(&conn_filt, &from, &to, 100, include_voided, &q)
        {
            let total = sum_bills_total(&b);
            window.set_report_bills_total_text(format!("{:.2}", total).into());

            let rows: Vec<ReportBill> = b
                .into_iter()
                .map(|x| ReportBill {
                    id: x.id as i32,
                    bill_no: x.bill_no.into(),
                    table_name: x.table_name.into(),
                    area_name: x.area_name.into(),
                    total: format!("{:.2}", x.total).into(),
                    closed_at: x.closed_at.into(),
                    payment_status: x.payment_status.into(),
                    status: x.status.into(),
                    void_reason: x.void_reason.into(),
                    edit_count: x.edit_count,
                    payment_methods: x.payment_methods.into(),
                    customer_name: x.customer_name.into(),
                    customer_phone: x.customer_phone.into(),
                })
                .collect();
            set_sorted_bills(&window, &bills_filt, rows);
        }
    });

    // ==================== SORT BILLS ====================
    let weak_window_sort = window.as_weak();
    let bills_sort = bills.clone();
    window.on_sort_bills(move |column| {
        let Some(window) = weak_window_sort.upgrade() else {
            return;
        };

        let current = window.get_bills_sort_column().to_string();
        let column_str = column.to_string();
        let ascending = if current == column_str {
            !window.get_bills_sort_ascending()
        } else {
            true // new column: default to ascending
        };
        window.set_bills_sort_column(column.clone());
        window.set_bills_sort_ascending(ascending);

        let mut rows: Vec<ReportBill> = (0..bills_sort.row_count())
            .map(|i| bills_sort.row_data(i).unwrap())
            .collect();
        sort_bills_rows(&mut rows, &column_str, ascending);
        bills_sort.set_vec(rows);
    });

    // ==================== EXPORT REPORTS ====================
    let weak_window_exp = window.as_weak();
    let conn_exp = conn.clone();
    window.on_export_reports(move |from, to| {
        let Some(window) = weak_window_exp.upgrade() else {
            return;
        };
        let from_s = from.to_string();
        let to_s = to.to_string();
        match db::export::export_reports(&conn_exp, &from_s, &to_s) {
            Ok(dir) => {
                window.set_export_dialog_message(
                    format!(
                        "Saved 3 CSV files to ./{}/\n\nbills_{}_{}.csv\nitems_{}_{}.csv\npayments_{}_{}.csv",
                        dir, from_s, to_s, from_s, to_s, from_s, to_s
                    )
                        .into(),
                );
            }
            Err(e) => {
                window.set_export_dialog_message(
                    format!("Export failed:\n{}", e).into(),
                );
            }
        }
        window.set_export_dialog_open(true);
    });

    // ==================== SAVE BILL AS PDF ====================
    let weak_window_pdf = window.as_weak();
    let conn_pdf = conn.clone();
    window.on_save_bill_pdf(move || {
        let Some(window) = weak_window_pdf.upgrade() else {
            return;
        };

        let detail_slint = window.get_current_bill_detail();
        let order_id = detail_slint.id as i64;

        let detail = match db::reports::get_bill_detail(&conn_pdf, order_id) {
            Ok(Some(d)) => d,
            _ => {
                window.set_export_dialog_message(
                    "Failed to load bill detail.".into(),
                );
                window.set_export_dialog_open(true);
                return;
            }
        };

        let store_name = window.get_store_name_text().to_string();
        let store_address = window.get_store_address_text().to_string();
        let store_phone = window.get_store_phone_text().to_string();
        let store_fssai = window.get_store_fssai_text().to_string();
        let store_footer = window.get_store_footer_text().to_string();

        match db::pdf::generate_bill_pdf(
            &detail,
            &store_name,
            &store_address,
            &store_phone,
            &store_fssai,
            &store_footer,
        ) {
            Ok(path) => {
                window.set_export_dialog_message(
                    format!("Saved PDF:\n./{}", path).into(),
                );
            }
            Err(e) => {
                window.set_export_dialog_message(
                    format!("PDF export failed:\n{}", e).into(),
                );
            }
        }

        window.set_bill_preview_open(false);
        window.set_export_dialog_open(true);
    });

    // ==================== EDIT CLOSED BILL ====================
    let weak_window_edit = window.as_weak();
    let conn_edit = conn.clone();
    window.on_edit_bill(move || {
        let Some(window) = weak_window_edit.upgrade() else {
            return;
        };
        let detail = window.get_current_bill_detail();
        let order_id = detail.id as i64;
        let table_name = detail.table_name.to_string();

        // Check if the table has ANY active order right now
        if let Ok(Some(existing)) =
            db::orders::get_open_order_by_table(&conn_edit, &table_name)
        {
            // If the table is active, block the edit and show the popup.
            // (Even if it's technically the same order ID, it's currently open).
            eprintln!("[edit] Blocked! Table {} has active order id={}", table_name, existing.id);
            window.set_edit_blocked_dialog_open(true);
            return;
        }

        // Safe to edit
        let _ = db::orders::reopen_order(&conn_edit, order_id);

        window.set_bills_detail_open(false);
        window.invoke_open_table(table_name.into());
    });
}
