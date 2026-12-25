//! Local Todo & Chinese Lunar Calendar model (1900–2100):
//! - Chinese lunar date (month/day + leap months)
//! - 24 Solar Terms (二十四节气)
//! - Chinese statutory holidays (2025–2027) & traditional/solar festivals
//! - Local todo items persisted in `todos.json`

use chrono::{Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};

/// Category of a schedule/todo item (matches the left-side filter checkboxes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoCategory {
    #[default]
    Default,
    Work,
    Life,
    /// Countdown / Anniversary / Birthday / Client meeting.
    Countdown,
}

impl TodoCategory {
    pub const ALL: [TodoCategory; 4] = [
        TodoCategory::Default,
        TodoCategory::Work,
        TodoCategory::Life,
        TodoCategory::Countdown,
    ];
}

/// One user-created schedule/todo/countdown item attached to a calendar date (`YYYY-MM-DD`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoItem {
    pub id: String,
    pub title: String,
    /// `YYYY-MM-DD`
    pub date: String,
    #[serde(default)]
    pub category: TodoCategory,
    #[serde(default)]
    pub done: bool,
    /// When true (e.g. birthday or wedding anniversary), repeats every year on the same month/day.
    #[serde(default)]
    pub repeat_yearly: bool,
}

impl TodoItem {
    pub fn parsed_date(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").ok()
    }

    /// Days from `today` until this item's target date (or next yearly occurrence if `repeat_yearly`).
    /// Returns `0` for today, positive for upcoming days, negative for past one-time dates.
    pub fn days_until(&self, today: NaiveDate) -> Option<i64> {
        let base = self.parsed_date()?;
        if !self.repeat_yearly {
            return Some((base - today).num_days());
        }
        let target = next_yearly_date(base.month(), base.day(), today);
        Some((target - today).num_days())
    }

    /// True if this item falls on `date` (exact match, or same month/day when `repeat_yearly`).
    pub fn occurs_on(&self, date: NaiveDate, date_str: &str) -> bool {
        if self.date == date_str {
            return true;
        }
        if self.repeat_yearly
            && let Some(base) = self.parsed_date()
        {
            return base.month() == date.month() && base.day() == date.day();
        }
        false
    }
}

fn next_yearly_date(month: u32, day: u32, today: NaiveDate) -> NaiveDate {
    let this_year = safe_ymd(today.year(), month, day);
    if this_year >= today {
        this_year
    } else {
        safe_ymd(today.year() + 1, month, day)
    }
}

fn safe_ymd(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day)
        .or_else(|| NaiveDate::from_ymd_opt(year, month, day.saturating_sub(1).max(1)))
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, 1, 1).unwrap())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct StoredTodos {
    items: Vec<TodoItem>,
    show_default: bool,
    show_work: bool,
    show_life: bool,
    show_countdowns: bool,
    show_holidays: bool,
}

impl Default for StoredTodos {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            show_default: true,
            show_work: true,
            show_life: true,
            show_countdowns: true,
            show_holidays: true,
        }
    }
}

/// Runtime state for the Schedule/Todo & Calendar view held on `Nimbra`.
#[derive(Clone, Debug)]
pub struct TodoState {
    pub open: bool,
    pub view_year: i32,
    pub view_month: u32,
    pub selected: NaiveDate,
    pub items: Vec<TodoItem>,
    pub show_default: bool,
    pub show_work: bool,
    pub show_life: bool,
    pub show_countdowns: bool,
    pub show_holidays: bool,
    pub new_category: TodoCategory,
    pub new_repeat_yearly: bool,
    /// Highlighted when user clicks the top "+ 新建" button.
    pub composer_focused: bool,
}

impl Default for TodoState {
    fn default() -> Self {
        let today = Local::now().date_naive();
        Self {
            open: false,
            view_year: today.year(),
            view_month: today.month(),
            selected: today,
            items: Vec::new(),
            show_default: true,
            show_work: true,
            show_life: true,
            show_countdowns: true,
            show_holidays: true,
            new_category: TodoCategory::Default,
            new_repeat_yearly: false,
            composer_focused: false,
        }
    }
}

impl TodoState {
    pub fn load() -> Self {
        let stored = load_stored();
        let today = Local::now().date_naive();
        Self {
            open: false,
            view_year: today.year(),
            view_month: today.month(),
            selected: today,
            items: stored.items,
            show_default: stored.show_default,
            show_work: stored.show_work,
            show_life: stored.show_life,
            show_countdowns: stored.show_countdowns,
            show_holidays: stored.show_holidays,
            new_category: TodoCategory::Default,
            new_repeat_yearly: false,
            composer_focused: false,
        }
    }

    pub fn save(&self) {
        save_stored(&StoredTodos {
            items: self.items.clone(),
            show_default: self.show_default,
            show_work: self.show_work,
            show_life: self.show_life,
            show_countdowns: self.show_countdowns,
            show_holidays: self.show_holidays,
        });
    }

    pub fn go_today(&mut self) {
        let today = Local::now().date_naive();
        self.view_year = today.year();
        self.view_month = today.month();
        self.selected = today;
    }

    pub fn step_month(&mut self, delta: i32) {
        let total = self.view_year * 12 + (self.view_month as i32 - 1) + delta;
        let year = total.div_euclid(12);
        let month = (total.rem_euclid(12) + 1) as u32;
        if (1901..=2099).contains(&year) {
            self.view_year = year;
            self.view_month = month;
        }
    }

    pub fn select_date(&mut self, date: NaiveDate) {
        self.selected = date;
        self.view_year = date.year();
        self.view_month = date.month();
    }

    pub fn category_visible(&self, cat: TodoCategory) -> bool {
        match cat {
            TodoCategory::Default => self.show_default,
            TodoCategory::Work => self.show_work,
            TodoCategory::Life => self.show_life,
            TodoCategory::Countdown => self.show_countdowns,
        }
    }

    pub fn add_item(
        &mut self,
        title: &str,
        date: NaiveDate,
        category: TodoCategory,
        repeat_yearly: bool,
    ) -> bool {
        let title = title.trim();
        if title.is_empty() {
            return false;
        }
        let id = next_todo_id(&self.items);
        self.items.push(TodoItem {
            id,
            title: title.to_string(),
            date: format_date(date),
            category,
            done: false,
            repeat_yearly: category == TodoCategory::Countdown && repeat_yearly,
        });
        self.save();
        true
    }

    pub fn toggle_done(&mut self, id: &str) {
        if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
            item.done = !item.done;
            self.save();
        }
    }

    pub fn remove_item(&mut self, id: &str) {
        let before = self.items.len();
        self.items.retain(|i| i.id != id);
        if self.items.len() != before {
            self.save();
        }
    }

    pub fn items_on(&self, date: NaiveDate) -> Vec<&TodoItem> {
        let key = format_date(date);
        self.items
            .iter()
            .filter(|i| self.category_visible(i.category) && i.occurs_on(date, &key))
            .collect()
    }

    /// Upcoming countdowns/anniversaries sorted by nearest first (non-done items).
    pub fn upcoming_countdowns(&self, today: NaiveDate) -> Vec<(&TodoItem, i64)> {
        let mut list: Vec<(&TodoItem, i64)> = self
            .items
            .iter()
            .filter(|i| !i.done && i.category == TodoCategory::Countdown)
            .filter_map(|i| i.days_until(today).map(|d| (i, d)))
            .collect();
        list.sort_by_key(|(_, d)| if *d >= 0 { (0, *d) } else { (1, -*d) });
        list
    }

    /// Count of unfinished items for today (shown as badge on the sidebar row).
    pub fn today_pending_count(&self) -> usize {
        let today = Local::now().date_naive();
        let key = format_date(today);
        self.items
            .iter()
            .filter(|i| !i.done && i.occurs_on(today, &key))
            .count()
    }
}

pub fn format_date(date: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

/// Returns the 42 dates (6 weeks × 7 days, Monday first) displayed in the month grid.
pub fn month_grid(year: i32, month: u32) -> Vec<NaiveDate> {
    let first =
        NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_else(|| Local::now().date_naive());
    let offset = first.weekday().num_days_from_monday() as i64;
    let start = first - chrono::Duration::days(offset);
    (0..42).map(|d| start + chrono::Duration::days(d)).collect()
}

/// Complete calendar metadata for one solar date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayMeta {
    /// Lunar label shown next to the solar day (e.g. `冬月`, `初二`, `廿三`).
    pub lunar_label: String,
    /// Full lunar text (e.g. `冬月十七`).
    pub lunar_full: String,
    /// Solar term / statutory holiday / traditional or solar festival chips.
    pub tags: Vec<DayTag>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayTag {
    pub label: String,
    pub is_holiday: bool,
}

/// Computes Chinese lunar date, 24 solar terms, and statutory/traditional festivals for `date`.
pub fn day_meta(date: NaiveDate) -> DayMeta {
    let lunar = solar_to_lunar(date);
    let lunar_label = if lunar.day == 1 {
        lunar_month_name(lunar.month, lunar.is_leap)
    } else {
        lunar_day_name(lunar.day).to_string()
    };
    let lunar_full = format!(
        "{}{}",
        lunar_month_name(lunar.month, lunar.is_leap),
        lunar_day_name(lunar.day)
    );

    let mut tags: Vec<DayTag> = Vec::new();
    if let Some((name, is_hol)) = statutory_holiday(date.year(), date.month(), date.day()) {
        tags.push(DayTag {
            label: name.to_string(),
            is_holiday: is_hol,
        });
    }
    if let Some(term) = solar_term(date.year(), date.month(), date.day())
        && !tags.iter().any(|t| t.label == term)
    {
        tags.push(DayTag {
            label: term.to_string(),
            is_holiday: false,
        });
    }
    if let Some(fest) = lunar_festival(&lunar, date)
        && !tags.iter().any(|t| t.label.contains(fest))
    {
        tags.push(DayTag {
            label: fest.to_string(),
            is_holiday: matches!(fest, "春节" | "端午节" | "中秋节" | "除夕"),
        });
    }
    if let Some(fest) = solar_festival(date.month(), date.day())
        && !tags.iter().any(|t| t.label.contains(fest))
    {
        tags.push(DayTag {
            label: fest.to_string(),
            is_holiday: matches!(fest, "元旦" | "劳动节" | "国庆节"),
        });
    }

    DayMeta {
        lunar_label,
        lunar_full,
        tags,
    }
}

// ---------------------------------------------------------------------------
// Chinese Lunar Calendar (1900–2100)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LunarDate {
    year: i32,
    month: u32,
    day: u32,
    is_leap: bool,
}

/// Bit-packed Chinese lunar calendar table for years 1900..=2100.
/// Bits 0..=3: leap month (0 if none), Bit 16: leap month has 30 days,
/// Bits 4..=15: months 12..=1 (1 = 30 days, 0 = 29 days).
#[rustfmt::skip]
const LUNAR_INFO: [u32; 201] = [
    0x04bd8, 0x04ae0, 0x0a570, 0x054d5, 0x0d260, 0x0d950, 0x16554, 0x056a0, 0x09ad0, 0x055d2,
    0x04ae0, 0x0a5b6, 0x0a4d0, 0x0d250, 0x1d255, 0x0b540, 0x0d6a0, 0x0ada2, 0x095b0, 0x14977,
    0x04970, 0x0a4b0, 0x0b4b5, 0x06a50, 0x06d40, 0x1ab54, 0x02b60, 0x09570, 0x052f2, 0x04970,
    0x06566, 0x0d4a0, 0x0ea50, 0x06e95, 0x05ad0, 0x02b60, 0x186e3, 0x092e0, 0x1c8d7, 0x0c950,
    0x0d4a0, 0x1d8a6, 0x0b550, 0x056a0, 0x1a5b4, 0x025d0, 0x092d0, 0x0d2b2, 0x0a950, 0x0b557,
    0x06ca0, 0x0b550, 0x15355, 0x04da0, 0x0a5b0, 0x14573, 0x052b0, 0x0a9a8, 0x0e950, 0x06aa0,
    0x0aea6, 0x0ab50, 0x04b60, 0x0aae4, 0x0a570, 0x05260, 0x0f263, 0x0d950, 0x05b57, 0x056a0,
    0x096d0, 0x04dd5, 0x04ad0, 0x0a4d0, 0x0d4d4, 0x0d250, 0x0d558, 0x0b540, 0x0b6a0, 0x195a6,
    0x095b0, 0x049b0, 0x0a974, 0x0a4b0, 0x0b27a, 0x06a50, 0x06d40, 0x0af46, 0x0ab60, 0x09570,
    0x04af5, 0x04970, 0x064b0, 0x074a3, 0x0ea50, 0x06b58, 0x05ac0, 0x0ab60, 0x096d5, 0x092e0,
    0x0c960, 0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5,
    0x0a950, 0x0b4a0, 0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930,
    0x07954, 0x06aa0, 0x0ad50, 0x05b52, 0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530,
    0x05aa0, 0x076a3, 0x096d0, 0x04afb, 0x04ad0, 0x0a4d0, 0x1d0b6, 0x0d250, 0x0d520, 0x0dd45,
    0x0b5a0, 0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255, 0x06d20, 0x0ada0,
    0x14b63, 0x09370, 0x049f8, 0x04970, 0x064b0, 0x168a6, 0x0ea50, 0x06b20, 0x1a6c4, 0x0aae0,
    0x092e0, 0x0d2e3, 0x0c960, 0x0d557, 0x0d4a0, 0x0da50, 0x05d55, 0x056a0, 0x0a6d0, 0x055d4,
    0x052d0, 0x0a9b8, 0x0a950, 0x0b4a0, 0x0b6a6, 0x0ad50, 0x055a0, 0x0aba4, 0x0a5b0, 0x052b0,
    0x0b273, 0x06930, 0x07337, 0x06aa0, 0x0ad50, 0x14b55, 0x04b60, 0x0a570, 0x054e4, 0x0d160,
    0x0e968, 0x0d520, 0x0daa0, 0x16aa6, 0x056d0, 0x04ae0, 0x0a9d4, 0x0a2d0, 0x0d150, 0x0f252,
    0x0d520,
];

fn leap_month(year: i32) -> u32 {
    LUNAR_INFO[(year - 1900) as usize] & 0x0f
}

fn leap_days(year: i32) -> i64 {
    if leap_month(year) != 0 {
        if (LUNAR_INFO[(year - 1900) as usize] & 0x10000) != 0 {
            30
        } else {
            29
        }
    } else {
        0
    }
}

fn month_days(year: i32, month: u32) -> i64 {
    if (LUNAR_INFO[(year - 1900) as usize] & (0x10000 >> month)) != 0 {
        30
    } else {
        29
    }
}

fn year_days(year: i32) -> i64 {
    let info = LUNAR_INFO[(year - 1900) as usize];
    let mut sum = 348i64;
    let mut mask = 0x8000u32;
    while mask > 0x08 {
        if (info & mask) != 0 {
            sum += 1;
        }
        mask >>= 1;
    }
    sum + leap_days(year)
}

fn solar_to_lunar(date: NaiveDate) -> LunarDate {
    let base = NaiveDate::from_ymd_opt(1900, 1, 31).unwrap();
    let mut offset = (date - base).num_days();
    if offset < 0 {
        return LunarDate {
            year: 1900,
            month: 1,
            day: 1,
            is_leap: false,
        };
    }

    let mut year = 1900i32;
    while year < 2100 {
        let yd = year_days(year);
        if offset < yd {
            break;
        }
        offset -= yd;
        year += 1;
    }

    let leap = leap_month(year);
    let mut is_leap = false;
    let mut month = 1u32;
    while month <= 12 {
        let md = if is_leap {
            leap_days(year)
        } else {
            month_days(year, month)
        };
        if offset < md {
            break;
        }
        offset -= md;
        if leap > 0 && month == leap && !is_leap {
            is_leap = true;
        } else {
            if is_leap {
                is_leap = false;
            }
            month += 1;
        }
    }

    LunarDate {
        year,
        month: month.clamp(1, 12),
        day: (offset + 1) as u32,
        is_leap,
    }
}

fn lunar_month_name(month: u32, is_leap: bool) -> String {
    const MONTHS: [&str; 12] = [
        "正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月",
        "腊月",
    ];
    let base = MONTHS
        .get((month.saturating_sub(1)) as usize)
        .copied()
        .unwrap_or("");
    if is_leap {
        format!("闰{base}")
    } else {
        base.to_string()
    }
}

fn lunar_day_name(day: u32) -> &'static str {
    const DAYS: [&str; 30] = [
        "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一",
        "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二",
        "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
    ];
    DAYS.get((day.saturating_sub(1)) as usize)
        .copied()
        .unwrap_or("")
}

fn lunar_festival(lunar: &LunarDate, date: NaiveDate) -> Option<&'static str> {
    if lunar.is_leap {
        return None;
    }
    // Check 除夕 (day before 正月初一)
    let tomorrow = solar_to_lunar(date + chrono::Duration::days(1));
    if !tomorrow.is_leap && tomorrow.month == 1 && tomorrow.day == 1 {
        return Some("除夕");
    }
    match (lunar.month, lunar.day) {
        (1, 1) => Some("春节"),
        (1, 15) => Some("元宵节"),
        (2, 2) => Some("龙抬头"),
        (5, 5) => Some("端午节"),
        (7, 7) => Some("七夕"),
        (7, 15) => Some("中元节"),
        (8, 15) => Some("中秋节"),
        (9, 9) => Some("重阳节"),
        (12, 8) => Some("腊八节"),
        (12, 23) => Some("小年"),
        _ => None,
    }
}

fn solar_festival(month: u32, day: u32) -> Option<&'static str> {
    match (month, day) {
        (1, 1) => Some("元旦"),
        (2, 14) => Some("情人节"),
        (3, 8) => Some("妇女节"),
        (4, 1) => Some("愚人节"),
        (5, 1) => Some("劳动节"),
        (5, 4) => Some("青年节"),
        (6, 1) => Some("儿童节"),
        (9, 10) => Some("教师节"),
        (10, 1) => Some("国庆节"),
        (10, 31) => Some("万圣节"),
        (12, 24) => Some("平安夜"),
        (12, 25) => Some("圣诞节"),
        _ => None,
    }
}

/// 24 Solar Terms for 2000–2099 using the standard ShouXing C-constant formula.
fn solar_term(year: i32, month: u32, day: u32) -> Option<&'static str> {
    if !(2000..=2099).contains(&year) {
        return None;
    }
    const TERMS: [&str; 24] = [
        "小寒", "大寒", "立春", "雨水", "惊蛰", "春分", "清明", "谷雨", "立夏", "小满", "芒种",
        "夏至", "小暑", "大暑", "立秋", "处暑", "白露", "秋分", "寒露", "霜降", "立冬", "小雪",
        "大雪", "冬至",
    ];
    const C_21ST: [f64; 24] = [
        5.4055, 20.12, 3.87, 18.73, 5.63, 20.646, 4.81, 20.1, 5.52, 21.04, 5.678, 21.37, 7.108,
        22.83, 7.5, 23.13, 7.646, 23.042, 8.318, 23.438, 7.438, 22.36, 7.18, 21.94,
    ];
    let y = (year - 2000) as f64;
    let l = ((year - 2000) / 4) as f64;
    let idx_base = ((month - 1) * 2) as usize;
    for offset in 0..2 {
        let idx = idx_base + offset;
        let mut d = (y * 0.2422 + C_21ST[idx]).floor() as i32 - l as i32;
        // Leap year correction for Jan/Feb terms (indices 0..4)
        if idx < 4 && (year - 2000) % 4 == 0 && year > 2000 {
            d -= 1;
        }
        if d as u32 == day {
            return Some(TERMS[idx]);
        }
    }
    None
}

/// Chinese statutory holiday schedule (2025–2027).
fn statutory_holiday(year: i32, month: u32, day: u32) -> Option<(&'static str, bool)> {
    match (year, month, day) {
        // 2025
        (2025, 1, 1) => Some(("元旦", true)),
        (2025, 1, 28..=31) | (2025, 2, 1..=4) => Some(("春节假期", true)),
        (2025, 4, 4..=6) => Some(("清明假期", true)),
        (2025, 5, 1..=5) => Some(("劳动节假期", true)),
        (2025, 5, 31) | (2025, 6, 1..=2) => Some(("端午假期", true)),
        (2025, 10, 1..=8) => Some(("国庆中秋假期", true)),
        // 2026
        (2026, 1, 1..=3) => Some(("元旦假期", true)),
        (2026, 2, 15..=23) => Some(("春节假期", true)),
        (2026, 4, 4..=6) => Some(("清明假期", true)),
        (2026, 5, 1..=5) => Some(("劳动节假期", true)),
        (2026, 6, 19..=21) => Some(("端午假期", true)),
        (2026, 9, 25..=27) => Some(("中秋假期", true)),
        (2026, 10, 1..=7) => Some(("国庆假期", true)),
        // 2027
        (2027, 1, 1) => Some(("元旦", true)),
        (2027, 1, 2..=3) => Some(("元旦假期", true)),
        (2027, 2, 5..=12) => Some(("春节假期", true)),
        (2027, 4, 3..=5) => Some(("清明假期", true)),
        (2027, 5, 1..=5) => Some(("劳动节假期", true)),
        (2027, 6, 9..=11) => Some(("端午假期", true)),
        (2027, 9, 15..=17) => Some(("中秋假期", true)),
        (2027, 10, 1..=7) => Some(("国庆假期", true)),
        _ => None,
    }
}

fn next_todo_id(items: &[TodoItem]) -> String {
    let mut n = items.len() + 1;
    loop {
        let id = format!("todo-{n}");
        if !items.iter().any(|i| i.id == id) {
            return id;
        }
        n += 1;
    }
}

fn todos_path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("todos.json")
}

fn load_stored() -> StoredTodos {
    crate::window_frame::kept()
        .then(todos_path)
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<StoredTodos>(&bytes).ok())
        .unwrap_or_default()
}

fn save_stored(stored: &StoredTodos) {
    if !crate::window_frame::kept() {
        return;
    }
    let Some(path) = todos_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec_pretty(stored) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dec_2026_lunar_and_solar_terms_match() {
        let d22 = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        let m22 = day_meta(d22);
        assert_eq!(m22.lunar_label, "十四");
        assert!(m22.tags.iter().any(|t| t.label == "冬至"));

        let d25 = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let m25 = day_meta(d25);
        assert_eq!(m25.lunar_label, "十七");
        assert!(m25.tags.iter().any(|t| t.label == "圣诞节"));

        let d01 = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let m01 = day_meta(d01);
        assert_eq!(m01.lunar_label, "廿四");
        assert!(m01.tags.iter().any(|t| t.label == "元旦"));

        let d05 = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
        let m05 = day_meta(d05);
        assert!(m05.tags.iter().any(|t| t.label == "小寒"));
    }

    #[test]
    fn todo_crud_and_filtering() {
        let mut state = TodoState::default();
        let d = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        assert!(state.add_item("准备周报", d, TodoCategory::Work, false));
        assert_eq!(state.items_on(d).len(), 1);
        let id = state.items[0].id.clone();
        state.toggle_done(&id);
        assert!(state.items[0].done);
        state.show_work = false;
        assert_eq!(state.items_on(d).len(), 0);
        state.show_work = true;
        state.remove_item(&id);
        assert!(state.items.is_empty());

        // Countdown & yearly repeat (wedding anniversary)
        let anniv = NaiveDate::from_ymd_opt(2020, 12, 30).unwrap();
        assert!(state.add_item("结婚纪念日", anniv, TodoCategory::Countdown, true));
        let upcoming = state.upcoming_countdowns(d);
        assert_eq!(upcoming.len(), 1);
        assert_eq!(upcoming[0].1, 5);
        assert_eq!(
            state
                .items_on(NaiveDate::from_ymd_opt(2026, 12, 30).unwrap())
                .len(),
            1
        );
    }
}
