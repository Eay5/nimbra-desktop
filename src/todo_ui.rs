//! Todo & Chinese Lunar Calendar workspace UI (inspired by NetEase MailMaster's calendar/todo).

use chrono::{Datelike, Local, NaiveDate};

use super::*;
use crate::todo::{TodoCategory, day_meta, month_grid};

/// Width of the far-left primary navigation rail (邮件 / 日程 / 设置).
pub(super) const NAV_RAIL_W: f32 = 52.;

impl Nimbra {
    /// Renders the NetEase MailMaster-style far-left vertical icon rail:
    /// Mail (邮件), Attachments (附件), Schedule (日程), Contacts (通讯录),
    /// Rules & Templates (规则), and bottom Settings (设置).
    pub(super) fn nav_rail(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let hub = self.workspace.hub;
        let pending_todo = self.todo.today_pending_count();
        let hover = t.hover;
        let selected_bg = t.selected;

        let rail_btn = |id: &'static str,
                        glyph: &'static str,
                        label: SharedString,
                        aria: Option<SharedString>,
                        active: bool,
                        badge: Option<usize>| {
            div()
                .id(id)
                .role(gpui::Role::Button)
                .aria_label(aria.unwrap_or_else(|| label.clone()))
                .relative()
                .flex_none()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(dp(2.))
                .w(dp(40.))
                .h(dp(42.))
                .rounded(dp(10.))
                .cursor_pointer()
                .when(active, |d| d.bg(selected_bg))
                .when(!active, |d| d.hover(move |s| s.bg(hover)))
                .tooltip(tip(t.dark, label.clone(), ""))
                .child(icon(glyph, 19., if active { t.violet } else { t.text2 }))
                .child(
                    div()
                        .text_size(dp(10.))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if active { t.violet } else { t.text3 })
                        .child(label),
                )
                .when_some(badge.filter(|&n| n > 0), |d, n| {
                    d.child(
                        div()
                            .absolute()
                            .top(dp(2.))
                            .right(dp(2.))
                            .px(dp(4.))
                            .rounded(dp(99.))
                            .bg(t.rose)
                            .text_size(dp(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(gpui::white())
                            .child(if n > 99 {
                                "99+".to_string()
                            } else {
                                n.to_string()
                            }),
                    )
                })
        };

        div()
            .id("nav-rail")
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .w(dp(NAV_RAIL_W))
            .h_full()
            .pt(dp(14.))
            .pb(dp(14.))
            .gap(dp(8.))
            .bg(t.surface)
            .border_r_1()
            .border_color(t.border)
            // Mail button (邮件)
            .child(
                rail_btn(
                    "rail-mail",
                    "mail",
                    t!("rail-mail"),
                    None,
                    hub == crate::workspace::ActiveHub::Mail && !self.workspace.recent_only,
                    None,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.workspace.recent_only = false;
                    this.set_hub(crate::workspace::ActiveHub::Mail, cx);
                })),
            )
            // Recently viewed shortcut (最近查看)
            .child(
                rail_btn(
                    "rail-recent",
                    "clock",
                    t!("rail-recent"),
                    Some(t!("recent-filter-pill")),
                    hub == crate::workspace::ActiveHub::Mail && self.workspace.recent_only,
                    Some(self.workspace.recent.len()),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = !this.workspace.recent_only;
                    this.workspace.recent_only = next;
                    if next {
                        this.workspace.attachments_only = false;
                    }
                    this.set_hub(crate::workspace::ActiveHub::Mail, cx);
                })),
            )
            // Attachments Center button (附件)
            .child(
                rail_btn(
                    "rail-attachments",
                    "attach",
                    t!("rail-attachments"),
                    None,
                    hub == crate::workspace::ActiveHub::Attachments,
                    None,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_hub(crate::workspace::ActiveHub::Attachments, cx);
                })),
            )
            // Schedule / Todo Calendar button (日程)
            .child(
                rail_btn(
                    "rail-schedule",
                    "calendar",
                    t!("sidebar-todo"),
                    None,
                    hub == crate::workspace::ActiveHub::Schedule,
                    Some(pending_todo),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_hub(crate::workspace::ActiveHub::Schedule, cx);
                })),
            )
            // Contacts Hub button (通讯录)
            .child(
                rail_btn(
                    "rail-contacts",
                    "users",
                    t!("rail-contacts"),
                    None,
                    hub == crate::workspace::ActiveHub::Contacts,
                    None,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_hub(crate::workspace::ActiveHub::Contacts, cx);
                })),
            )
            // Rules & Templates Hub button (规则)
            .child(
                rail_btn(
                    "rail-rules",
                    "zap",
                    t!("rail-rules"),
                    None,
                    hub == crate::workspace::ActiveHub::Rules,
                    None,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_hub(crate::workspace::ActiveHub::Rules, cx);
                })),
            )
            .child(div().flex_1())
            // Settings button (设置)
            .child(
                rail_btn(
                    "rail-settings",
                    "settings",
                    t!("rail-settings"),
                    Some(t!("rail-settings-a11y")),
                    false,
                    None,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.open_settings(cx);
                })),
            )
            .into_any_element()
    }

    pub(super) fn close_todo_view(&mut self) {
        self.workspace.hub = crate::workspace::ActiveHub::Mail;
        self.todo.open = false;
    }

    pub(super) fn submit_todo_input(&mut self, cx: &mut Context<Self>) {
        let title = self.todo_input.read(cx).text();
        let date = self.todo.selected;
        let cat = self.todo.new_category;
        let yearly = self.todo.new_repeat_yearly;
        if self.todo.add_item(&title, date, cat, yearly) {
            self.todo_input
                .update(cx, |input, cx| input.set(String::new(), 0, cx));
            self.todo.composer_focused = false;
            cx.notify();
        }
    }

    pub(super) fn add_mail_to_todo(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(mail) = self.mails.get(row) else {
            return;
        };
        let title = mail.shown_subject().to_string();
        let today = Local::now().date_naive();
        if self.todo.add_item(&title, today, TodoCategory::Work, false) {
            self.notice = Some(t!("todo-added-from-mail", title = short(&title, 28)));
            cx.notify();
        }
    }

    fn category_color(t: &Theme, cat: TodoCategory) -> Hsla {
        match cat {
            TodoCategory::Default => t.sky,
            TodoCategory::Work => t.amber,
            TodoCategory::Life => t.mint,
            TodoCategory::Countdown => t.rose,
        }
    }

    fn category_label(cat: TodoCategory) -> SharedString {
        match cat {
            TodoCategory::Default => t!("todo-cat-default"),
            TodoCategory::Work => t!("todo-cat-work"),
            TodoCategory::Life => t!("todo-cat-life"),
            TodoCategory::Countdown => t!("todo-cat-countdown"),
        }
    }

    fn countdown_badge_text(days: i64) -> SharedString {
        if days == 0 {
            t!("todo-countdown-today")
        } else if days > 0 {
            t!("todo-countdown-in", n = days)
        } else {
            t!("todo-countdown-ago", n = -days)
        }
    }

    /// Renders the full Todo & Chinese Lunar Calendar workspace in the main content area.
    pub(super) fn todo_calendar_view(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let today = Local::now().date_naive();
        let year = self.todo.view_year;
        let month = self.todo.view_month;
        let selected = self.todo.selected;
        let grid = month_grid(year, month);
        let hover = t.hover;

        div()
            .id("todo-workspace")
            .flex()
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .bg(t.surface)
            // Left sub-panel: mini calendar + category filter checkboxes
            .child(self.todo_left_panel(t, today, &grid, cx))
            // Center: header + 6-week month grid
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(dp(0.))
                    .h_full()
                    .border_r_1()
                    .border_color(t.border)
                    // Top toolbar (aligned with app top_bar)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(dp(10.))
                            .h(dp(crate::ui::top_bar()))
                            .px(dp(16.))
                            .border_b_1()
                            .border_color(t.border)
                            .on_mouse_down(MouseButton::Left, drag_or_zoom)
                            .child(
                                div()
                                    .text_size(dp(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text)
                                    .child(t!("todo-month-title", year = year, month = month)),
                            )
                            // < 今天 > navigation pill
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .rounded(dp(7.))
                                    .border_1()
                                    .border_color(t.border)
                                    .child(
                                        div()
                                            .id("todo-prev-month")
                                            .px(dp(8.))
                                            .py(dp(4.))
                                            .text_size(dp(12.5))
                                            .text_color(t.text2)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .child("<")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.todo.step_month(-1);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("todo-go-today")
                                            .px(dp(10.))
                                            .py(dp(4.))
                                            .border_x_1()
                                            .border_color(t.border)
                                            .text_size(dp(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.text)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .child(t!("todo-today"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.todo.go_today();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("todo-next-month")
                                            .px(dp(8.))
                                            .py(dp(4.))
                                            .text_size(dp(12.5))
                                            .text_color(t.text2)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .child(">")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.todo.step_month(1);
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(div().flex_1())
                            // + 新建 button focuses the right-side quick input
                            .child(
                                div()
                                    .id("todo-new-btn")
                                    .flex()
                                    .items_center()
                                    .gap(dp(5.))
                                    .px(dp(11.))
                                    .py(dp(5.))
                                    .rounded(dp(7.))
                                    .bg(t.rose)
                                    .text_size(dp(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(gpui::white())
                                    .cursor_pointer()
                                    .child(icon("plus", 13., gpui::white()))
                                    .child(t!("todo-new"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.todo.composer_focused = true;
                                        let fh = this.todo_input.read(cx).focus_handle(cx);
                                        this.pending_focus = Some(fh.clone());
                                        window.focus(&fh, cx);
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Weekday header (周一 .. 周日)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .border_b_1()
                            .border_color(t.border)
                            .children(
                                ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]
                                    .into_iter()
                                    .map(|wd| {
                                        div()
                                            .flex_1()
                                            .min_w(dp(0.))
                                            .px(dp(8.))
                                            .py(dp(6.))
                                            .text_size(dp(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.text3)
                                            .child(wd)
                                    }),
                            ),
                    )
                    // 6-week calendar grid
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(dp(0.))
                            .children((0..6).map(|week| {
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_h(dp(0.))
                                    .when(week < 5, |d| d.border_b_1().border_color(t.border))
                                    .children((0..7).map(|col| {
                                        let idx = week * 7 + col;
                                        let date = grid[idx];
                                        self.todo_day_cell(
                                            t,
                                            date,
                                            month,
                                            today,
                                            selected,
                                            col == 0,
                                            col < 6,
                                            idx,
                                            cx,
                                        )
                                    }))
                            })),
                    ),
            )
            // Right panel: selected date's schedule + quick create input
            .child(self.todo_right_panel(t, selected, cx))
            .into_any_element()
    }

    fn todo_left_panel(
        &self,
        t: &Theme,
        today: NaiveDate,
        grid: &[NaiveDate],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover = t.hover;
        let year = self.todo.view_year;
        let month = self.todo.view_month;
        let selected = self.todo.selected;

        let filter_row = |id: &'static str, label: SharedString, color: Hsla, checked: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(dp(8.))
                .px(dp(8.))
                .py(dp(5.))
                .rounded(dp(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(dp(14.))
                        .h(dp(14.))
                        .rounded(dp(3.))
                        .border_1()
                        .border_color(if checked { color } else { t.border })
                        .bg(if checked { color } else { t.surface })
                        .when(checked, |d| d.child(icon("check", 10., gpui::white()))),
                )
                .child(div().text_size(dp(12.5)).text_color(t.text).child(label))
        };

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(dp(196.))
            .h_full()
            .border_r_1()
            .border_color(t.border)
            .px(dp(12.))
            .pt(dp(14.))
            .gap(dp(14.))
            // Mini month header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(dp(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(t!("todo-month-title", year = year, month = month)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(4.))
                            .child(
                                div()
                                    .id("mini-prev")
                                    .px(dp(5.))
                                    .py(dp(2.))
                                    .rounded(dp(4.))
                                    .text_size(dp(12.))
                                    .text_color(t.text3)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .child("<")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.todo.step_month(-1);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("mini-next")
                                    .px(dp(5.))
                                    .py(dp(2.))
                                    .rounded(dp(4.))
                                    .text_size(dp(12.))
                                    .text_color(t.text3)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .child(">")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.todo.step_month(1);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            // Mini 7x6 calendar grid
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(3.))
                    .child(
                        div().flex().children(
                            ["一", "二", "三", "四", "五", "六", "日"]
                                .into_iter()
                                .map(|d| {
                                    div()
                                        .flex_1()
                                        .flex()
                                        .justify_center()
                                        .text_size(dp(11.))
                                        .text_color(t.text3)
                                        .child(d)
                                }),
                        ),
                    )
                    .children((0..6).map(|w| {
                        div().flex().children((0..7).map(|c| {
                            let idx = w * 7 + c;
                            let date = grid[idx];
                            let in_month = date.month() == month;
                            let is_today = date == today;
                            let is_sel = date == selected;
                            div()
                                .id(("mini-day", idx))
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_center()
                                .h(dp(22.))
                                .rounded(dp(5.))
                                .cursor_pointer()
                                .when(is_today, |d| d.bg(t.rose))
                                .when(!is_today && is_sel, |d| d.bg(t.selected))
                                .when(!is_today && !is_sel, |d| d.hover(move |s| s.bg(hover)))
                                .text_size(dp(11.5))
                                .font_weight(if is_today || is_sel {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if is_today {
                                    gpui::white()
                                } else if in_month {
                                    t.text
                                } else {
                                    t.faint
                                })
                                .child(date.day().to_string())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.todo.select_date(date);
                                    cx.notify();
                                }))
                        }))
                    })),
            )
            // Divider
            .child(div().h(dp(1.)).bg(t.border))
            // Category filter checkboxes (默认 / 工作 / 生活 / 节假日)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(2.))
                    .child(
                        div()
                            .px(dp(8.))
                            .pb(dp(4.))
                            .text_size(dp(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text3)
                            .child(t!("todo-categories-title")),
                    )
                    .child(
                        filter_row(
                            "todo-filter-default",
                            t!("todo-cat-default"),
                            t.sky,
                            self.todo.show_default,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.todo.show_default = !this.todo.show_default;
                            this.todo.save();
                            cx.notify();
                        })),
                    )
                    .child(
                        filter_row(
                            "todo-filter-work",
                            t!("todo-cat-work"),
                            t.amber,
                            self.todo.show_work,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.todo.show_work = !this.todo.show_work;
                            this.todo.save();
                            cx.notify();
                        })),
                    )
                    .child(
                        filter_row(
                            "todo-filter-life",
                            t!("todo-cat-life"),
                            t.mint,
                            self.todo.show_life,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.todo.show_life = !this.todo.show_life;
                            this.todo.save();
                            cx.notify();
                        })),
                    )
                    .child(
                        filter_row(
                            "todo-filter-countdown",
                            t!("todo-cat-countdown"),
                            t.rose,
                            self.todo.show_countdowns,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.todo.show_countdowns = !this.todo.show_countdowns;
                            this.todo.save();
                            cx.notify();
                        })),
                    )
                    .child(
                        filter_row(
                            "todo-filter-holidays",
                            t!("todo-cat-holidays"),
                            t.text3,
                            self.todo.show_holidays,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.todo.show_holidays = !this.todo.show_holidays;
                            this.todo.save();
                            cx.notify();
                        })),
                    ),
            )
            // Upcoming countdowns / anniversaries summary
            .child(div().h(dp(1.)).bg(t.border))
            .child({
                let upcoming = self.todo.upcoming_countdowns(today);
                let sel_hover = t.selected;
                div()
                    .id("todo-upcoming-countdowns")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(dp(0.))
                    .overflow_y_scroll()
                    .gap(dp(4.))
                    .child(
                        div()
                            .px(dp(6.))
                            .pb(dp(2.))
                            .text_size(dp(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text3)
                            .child(t!("todo-upcoming-title")),
                    )
                    .when(upcoming.is_empty(), |d| {
                        d.child(
                            div()
                                .px(dp(6.))
                                .text_size(dp(11.))
                                .text_color(t.faint)
                                .child(t!("todo-upcoming-empty")),
                        )
                    })
                    .children(upcoming.into_iter().take(8).enumerate().map(
                        |(idx, (item, days))| {
                            let jump_date = item.parsed_date().map(|base| {
                                if item.repeat_yearly {
                                    NaiveDate::from_ymd_opt(today.year(), base.month(), base.day())
                                        .filter(|&d| d >= today)
                                        .or_else(|| {
                                            NaiveDate::from_ymd_opt(
                                                today.year() + 1,
                                                base.month(),
                                                base.day(),
                                            )
                                        })
                                        .unwrap_or(base)
                                } else {
                                    base
                                }
                            });
                            div()
                                .id(("cd-row", idx))
                                .flex()
                                .items_center()
                                .gap(dp(6.))
                                .px(dp(6.))
                                .py(dp(5.))
                                .rounded(dp(6.))
                                .bg(t.hover)
                                .cursor_pointer()
                                .hover(move |s| s.bg(sel_hover))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(dp(0.))
                                        .truncate()
                                        .text_size(dp(12.))
                                        .text_color(t.text)
                                        .child(item.title.clone()),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .px(dp(5.))
                                        .py(dp(1.))
                                        .rounded(dp(5.))
                                        .bg(t.surface)
                                        .text_size(dp(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if days >= 0 { t.rose } else { t.text3 })
                                        .child(Self::countdown_badge_text(days)),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(d) = jump_date {
                                        this.todo.select_date(d);
                                        cx.notify();
                                    }
                                }))
                        },
                    ))
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn todo_day_cell(
        &self,
        t: &Theme,
        date: NaiveDate,
        view_month: u32,
        today: NaiveDate,
        selected: NaiveDate,
        show_week_num: bool,
        right_border: bool,
        idx: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let in_month = date.month() == view_month;
        let is_today = date == today;
        let is_selected = date == selected;
        let meta = day_meta(date);
        let todos = self.todo.items_on(date);
        let hover = t.hover;
        let week_num = date.iso_week().week();

        div()
            .id(("cal-day", idx))
            .flex()
            .flex_col()
            .flex_1()
            .min_w(dp(0.))
            .min_h(dp(0.))
            .p(dp(6.))
            .gap(dp(3.))
            .overflow_hidden()
            .when(right_border, |d| d.border_r_1().border_color(t.border))
            .when(is_selected, |d| d.bg(t.selected))
            .when(!is_selected, |d| d.hover(move |s| s.bg(hover)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.todo.select_date(date);
                cx.notify();
            }))
            // Row 1: Solar day + Lunar day + ISO week number on Mondays
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(5.))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(is_today, |d| {
                                d.w(dp(22.))
                                    .h(dp(22.))
                                    .rounded(dp(99.))
                                    .bg(t.rose)
                                    .text_color(gpui::white())
                            })
                            .when(!is_today, |d| {
                                d.text_color(if in_month { t.text } else { t.faint })
                            })
                            .text_size(dp(12.5))
                            .font_weight(if is_today || is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .child(date.day().to_string()),
                    )
                    .child(
                        div()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(11.))
                            .text_color(if in_month { t.text3 } else { t.faint })
                            .child(meta.lunar_label),
                    )
                    .when(show_week_num, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(dp(10.5))
                                .text_color(t.faint)
                                .child(format!("{week_num}周")),
                        )
                    }),
            )
            // Holiday / Solar term badges
            .when(self.todo.show_holidays, |d| {
                d.children(meta.tags.into_iter().take(2).map(|tag| {
                    div()
                        .w_full()
                        .px(dp(5.))
                        .py(dp(1.))
                        .rounded(dp(4.))
                        .bg(if tag.is_holiday { t.selected } else { t.hover })
                        .truncate()
                        .text_size(dp(11.))
                        .text_color(if tag.is_holiday { t.rose } else { t.text2 })
                        .child(tag.label)
                }))
            })
            // Todo item chips (up to 2 visible in cell)
            .children(todos.iter().take(2).map(|item| {
                let color = Self::category_color(t, item.category);
                div()
                    .flex()
                    .items_center()
                    .gap(dp(4.))
                    .w_full()
                    .px(dp(5.))
                    .py(dp(1.))
                    .rounded(dp(4.))
                    .bg(t.hover)
                    .child(
                        div()
                            .flex_none()
                            .w(dp(5.))
                            .h(dp(5.))
                            .rounded(dp(99.))
                            .bg(color),
                    )
                    .child(
                        div()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(11.))
                            .text_color(if item.done { t.faint } else { t.text })
                            .child(item.title.clone()),
                    )
            }))
            .when(todos.len() > 2, |d| {
                d.child(
                    div()
                        .text_size(dp(10.5))
                        .text_color(t.text3)
                        .child(format!("+{} 项", todos.len() - 2)),
                )
            })
            .into_any_element()
    }

    fn todo_right_panel(
        &self,
        t: &Theme,
        selected: NaiveDate,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let meta = day_meta(selected);
        let todos = self.todo.items_on(selected);
        let hover = t.hover;
        let selected_bg = t.selected;
        let weekday_zh = match selected.weekday() {
            chrono::Weekday::Mon => "周一",
            chrono::Weekday::Tue => "周二",
            chrono::Weekday::Wed => "周三",
            chrono::Weekday::Thu => "周四",
            chrono::Weekday::Fri => "周五",
            chrono::Weekday::Sat => "周六",
            chrono::Weekday::Sun => "周日",
        };

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(dp(260.))
            .h_full()
            .bg(t.surface)
            .px(dp(14.))
            .pt(dp(14.))
            .pb(dp(12.))
            .gap(dp(10.))
            // Header: "12月25日 代办" + lunar date subtitle
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(2.))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(dp(6.))
                            .child(
                                div()
                                    .text_size(dp(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text)
                                    .child(format!("{}月{}日", selected.month(), selected.day())),
                            )
                            .child(
                                div()
                                    .text_size(dp(12.5))
                                    .text_color(t.text3)
                                    .child(t!("todo-right-subtitle")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(dp(11.5))
                            .text_color(t.text3)
                            .child(format!("农历{} · {}", meta.lunar_full, weekday_zh)),
                    ),
            )
            // Quick-add input (Enter or click Add) + category selector pills + yearly repeat for countdowns
            .child({
                let is_cd = self.todo.new_category == TodoCategory::Countdown;
                let yearly = self.todo.new_repeat_yearly;
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(7.))
                    .p(dp(8.))
                    .rounded(dp(8.))
                    .bg(t.hover)
                    .border_1()
                    .border_color(if self.todo.composer_focused {
                        t.violet
                    } else {
                        t.border
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(6.))
                            .child(icon("plus", 13., t.text3))
                            .child(div().flex_1().min_w(dp(0.)).child(self.todo_input.clone()))
                            .child(
                                div()
                                    .id("todo-submit-btn")
                                    .flex_none()
                                    .px(dp(8.))
                                    .py(dp(3.))
                                    .rounded(dp(5.))
                                    .bg(t.violet)
                                    .text_size(dp(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(gpui::white())
                                    .cursor_pointer()
                                    .child(t!("todo-add-btn"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_todo_input(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(dp(4.))
                            .children(TodoCategory::ALL.into_iter().map(|cat| {
                                let on = self.todo.new_category == cat;
                                let color = Self::category_color(t, cat);
                                div()
                                    .id(("todo-new-cat", cat as usize))
                                    .flex()
                                    .items_center()
                                    .gap(dp(4.))
                                    .px(dp(6.))
                                    .py(dp(2.))
                                    .rounded(dp(5.))
                                    .text_size(dp(11.))
                                    .text_color(if on { t.text } else { t.text3 })
                                    .when(on, |d| d.bg(selected_bg))
                                    .when(!on, |d| d.hover(move |s| s.bg(hover)))
                                    .cursor_pointer()
                                    .child(div().w(dp(6.)).h(dp(6.)).rounded(dp(99.)).bg(color))
                                    .child(Self::category_label(cat))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.todo.new_category = cat;
                                        cx.notify();
                                    }))
                            })),
                    )
                    .when(is_cd, |d| {
                        d.child(
                            div()
                                .id("todo-repeat-yearly")
                                .flex()
                                .items_center()
                                .gap(dp(6.))
                                .pt(dp(2.))
                                .cursor_pointer()
                                .child(
                                    div()
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .w(dp(14.))
                                        .h(dp(14.))
                                        .rounded(dp(3.))
                                        .border_1()
                                        .border_color(if yearly { t.rose } else { t.border })
                                        .bg(if yearly { t.rose } else { t.surface })
                                        .when(yearly, |d| {
                                            d.child(icon("check", 10., gpui::white()))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(dp(11.5))
                                        .text_color(t.text2)
                                        .child(t!("todo-repeat-yearly")),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.todo.new_repeat_yearly = !this.todo.new_repeat_yearly;
                                    cx.notify();
                                })),
                        )
                    })
            })
            // Day's holidays + todo items list
            .child(
                div()
                    .id("todo-day-list")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(dp(0.))
                    .overflow_y_scroll()
                    .gap(dp(6.))
                    // Festivals / holidays for the selected day
                    .when(self.todo.show_holidays, |d| {
                        d.children(meta.tags.into_iter().map(|tag| {
                            div()
                                .flex()
                                .items_center()
                                .gap(dp(8.))
                                .px(dp(8.))
                                .py(dp(6.))
                                .rounded(dp(7.))
                                .bg(t.hover)
                                .child(
                                    div()
                                        .w(dp(6.))
                                        .h(dp(6.))
                                        .rounded(dp(99.))
                                        .bg(if tag.is_holiday { t.rose } else { t.text3 }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(dp(12.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text)
                                                .child(tag.label),
                                        )
                                        .child(div().text_size(dp(11.)).text_color(t.text3).child(
                                            format!(
                                                "{}月{}日 {}",
                                                selected.month(),
                                                selected.day(),
                                                weekday_zh
                                            ),
                                        )),
                                )
                        }))
                    })
                    // User todos & countdowns for the selected day
                    .children(todos.into_iter().enumerate().map(|(idx, item)| {
                        let id_toggle = item.id.clone();
                        let id_remove = item.id.clone();
                        let color = Self::category_color(t, item.category);
                        let done = item.done;
                        let today = Local::now().date_naive();
                        let cd_badge = (item.category == TodoCategory::Countdown)
                            .then(|| item.days_until(today))
                            .flatten();
                        div()
                            .id(("todo-item", idx))
                            .flex()
                            .items_center()
                            .gap(dp(8.))
                            .px(dp(8.))
                            .py(dp(7.))
                            .rounded(dp(7.))
                            .bg(t.hover)
                            .child(
                                div()
                                    .id(("todo-check", idx))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(dp(15.))
                                    .h(dp(15.))
                                    .rounded(dp(4.))
                                    .border_1()
                                    .border_color(if done { color } else { t.border })
                                    .bg(if done { color } else { t.surface })
                                    .cursor_pointer()
                                    .when(done, |d| d.child(icon("check", 10., gpui::white())))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.todo.toggle_done(&id_toggle);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w(dp(0.))
                                    .gap(dp(2.))
                                    .child(
                                        div()
                                            .text_size(dp(12.5))
                                            .text_color(if done { t.faint } else { t.text })
                                            .child(item.title.clone()),
                                    )
                                    .when_some(cd_badge, |d, days| {
                                        d.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(dp(5.))
                                                .child(
                                                    div()
                                                        .text_size(dp(11.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(if days >= 0 {
                                                            t.rose
                                                        } else {
                                                            t.text3
                                                        })
                                                        .child(Self::countdown_badge_text(days)),
                                                )
                                                .when(item.repeat_yearly, |d| {
                                                    d.child(
                                                        div()
                                                            .text_size(dp(10.5))
                                                            .text_color(t.text3)
                                                            .child(t!("todo-yearly-tag")),
                                                    )
                                                }),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id(("todo-del", idx))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(dp(20.))
                                    .h(dp(20.))
                                    .rounded(dp(5.))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(selected_bg))
                                    .child(icon("x", 11., t.text3))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.todo.remove_item(&id_remove);
                                        cx.notify();
                                    })),
                            )
                    })),
            )
            .into_any_element()
    }
}
