use crate::{CalendarDay, MainWindow};
use chrono::{Datelike, Local, NaiveDate};
use slint::{ComponentHandle, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

pub struct CalendarState {
    pub target: String, // "from" or "to"
    pub year: i32,
    pub month: u32,
}

pub type SharedCalendarState = Rc<RefCell<CalendarState>>;

fn month_name(m: u32) -> &'static str {
    match m {
        1 => "January", 2 => "February", 3 => "March", 4 => "April",
        5 => "May", 6 => "June", 7 => "July", 8 => "August",
        9 => "September", 10 => "October", 11 => "November", 12 => "December",
        _ => "",
    }
}

fn build_grid(year: i32, month: u32, selected: &str) -> (String, Vec<CalendarDay>) {
    let title = format!("{} {}", month_name(month), year);
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let first_weekday = first.weekday().num_days_from_sunday() as i32;

    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    };
    let days_in_month = (next_month - first).num_days() as i32;

    let today = Local::now().date_naive().format("%Y-%m-%d").to_string();

    let mut grid = Vec::with_capacity(42);
    for i in 0..42 {
        let day_index = i - first_weekday;
        if day_index >= 0 && day_index < days_in_month {
            let day_num = (day_index + 1) as u32;
            let date = NaiveDate::from_ymd_opt(year, month, day_num).unwrap();
            let date_str = date.format("%Y-%m-%d").to_string();
            grid.push(CalendarDay {
                day: day_num as i32,
                date_string: date_str.clone().into(),
                is_today: date_str == today,
                is_selected: date_str == selected,
            });
        } else {
            grid.push(CalendarDay {
                day: 0,
                date_string: "".into(),
                is_today: false,
                is_selected: false,
            });
        }
    }
    (title, grid)
}

fn refresh(window: &MainWindow, state: &SharedCalendarState) {
    let (year, month, target) = {
        let s = state.borrow();
        (s.year, s.month, s.target.clone())
    };
    let selected = match target.as_str() {
        "from" => window.get_report_from_date().to_string(),
        "to" => window.get_report_to_date().to_string(),
        _ => String::new(),
    };
    let (title, grid) = build_grid(year, month, &selected);
    window.set_date_picker_title(title.into());
    window.set_date_picker_days(Rc::new(VecModel::from(grid)).into());
}

pub fn setup_date_picker(window: &MainWindow, state: SharedCalendarState) {
    // Open
    let weak_open = window.as_weak();
    let state_open = state.clone();
    window.on_show_date_picker(move |target, x, y| {
        let Some(window) = weak_open.upgrade() else { return; };

        window.set_date_picker_x(x);
        window.set_date_picker_y(y);

        let target_str = target.to_string();

        let current = match target_str.as_str() {
            "from" => window.get_report_from_date().to_string(),
            "to" => window.get_report_to_date().to_string(),
            _ => String::new(),
        };

        let date = NaiveDate::parse_from_str(&current, "%Y-%m-%d")
            .ok()
            .unwrap_or_else(|| Local::now().date_naive());

        *state_open.borrow_mut() = CalendarState {
            target: target_str,
            year: date.year(),
            month: date.month(),
        };

        refresh(&window, &state_open);
        window.set_date_picker_open(true);
    });

    // Close
    let weak_close = window.as_weak();
    window.on_close_date_picker(move || {
        if let Some(window) = weak_close.upgrade() {
            window.set_date_picker_open(false);
        }
    });

    // Prev month
    let weak_prev = window.as_weak();
    let state_prev = state.clone();
    window.on_date_picker_prev_month(move || {
        let Some(window) = weak_prev.upgrade() else { return; };
        {
            let mut s = state_prev.borrow_mut();
            if s.month == 1 { s.month = 12; s.year -= 1; }
            else { s.month -= 1; }
        }
        refresh(&window, &state_prev);
    });

    // Next month
    let weak_next = window.as_weak();
    let state_next = state.clone();
    window.on_date_picker_next_month(move || {
        let Some(window) = weak_next.upgrade() else { return; };
        {
            let mut s = state_next.borrow_mut();
            if s.month == 12 { s.month = 1; s.year += 1; }
            else { s.month += 1; }
        }
        refresh(&window, &state_next);
    });

    // Today
    let weak_today = window.as_weak();
    let state_today = state.clone();
    window.on_date_picker_today(move || {
        let Some(window) = weak_today.upgrade() else { return; };
        let now = Local::now().date_naive();
        {
            let mut s = state_today.borrow_mut();
            s.year = now.year();
            s.month = now.month();
        }
        refresh(&window, &state_today);
    });

    // Day picked
    let weak_pick = window.as_weak();
    let state_pick = state.clone();
    window.on_date_picker_picked(move |date_str| {
        let Some(window) = weak_pick.upgrade() else { return; };
        let target = state_pick.borrow().target.clone();
        match target.as_str() {
            "from" => window.set_report_from_date(date_str.clone()),
            "to" => window.set_report_to_date(date_str.clone()),
            _ => {}
        }
        window.set_date_picker_open(false);
    });
}
