//! UI for inline folded mail clusters (Way A) and the top aggregation/filter panel.

use super::*;
use crate::aggregate::{Cluster, FacetItem, FacetTab, GroupMode};

/// Height of an inline folded cluster row in the mail list.
pub(super) const CLUSTER_H: f32 = 58.;

/// Maximum threads submitted in one bulk click so slow IMAP servers aren't flooded offline.
const MAX_BULK_BATCH: usize = 100;

impl Nimbra {
    pub(super) fn toggle_aggregate_panel(&mut self, cx: &mut Context<Self>) {
        self.aggregate.draft.open = !self.aggregate.draft.open;
        cx.notify();
    }

    pub(super) fn mark_rows_read(&mut self, rows: Vec<usize>, cx: &mut Context<Self>) {
        if rows.is_empty() || self.in_scheduled() {
            return;
        }
        let unread_rows: Vec<usize> = rows
            .into_iter()
            .filter(|&i| self.mails.get(i).is_some_and(|m| m.unread))
            .collect();
        if unread_rows.is_empty() {
            return;
        }
        let remaining = unread_rows.len().saturating_sub(MAX_BULK_BATCH);
        let batch: Vec<usize> = unread_rows.into_iter().take(MAX_BULK_BATCH).collect();
        self.gather(cx, |this, cx| {
            for index in batch {
                this.set_unread(index, false, cx);
            }
        });
        if remaining > 0 {
            self.notice = Some(t!(
                "list-aggregate-batch-capped",
                limit = MAX_BULK_BATCH,
                rest = remaining
            ));
            cx.notify();
        }
    }

    pub(super) fn archive_rows(&mut self, rows: Vec<usize>, cx: &mut Context<Self>) {
        if rows.is_empty() || self.in_scheduled() {
            return;
        }
        let remaining = rows.len().saturating_sub(MAX_BULK_BATCH);
        self.picked = rows.into_iter().take(MAX_BULK_BATCH).collect();
        self.remove_picked(mail::Change::Archive, cx);
        if remaining > 0 {
            self.notice = Some(t!(
                "list-aggregate-batch-capped",
                limit = MAX_BULK_BATCH,
                rest = remaining
            ));
            cx.notify();
        }
    }

    pub(super) fn trash_rows(&mut self, rows: Vec<usize>, cx: &mut Context<Self>) {
        if rows.is_empty() || self.in_scheduled() {
            return;
        }
        let remaining = rows.len().saturating_sub(MAX_BULK_BATCH);
        self.picked = rows.into_iter().take(MAX_BULK_BATCH).collect();
        self.remove_picked(mail::Change::Trash, cx);
        if remaining > 0 {
            self.notice = Some(t!(
                "list-aggregate-batch-capped",
                limit = MAX_BULK_BATCH,
                rest = remaining
            ));
            cx.notify();
        }
    }

    pub(super) fn toggle_select_rows(&mut self, rows: Vec<usize>, cx: &mut Context<Self>) {
        if rows.is_empty() {
            return;
        }
        let all_picked = rows.iter().all(|i| self.picked.contains(i));
        if all_picked {
            for i in rows {
                self.picked.remove(&i);
            }
        } else {
            for i in rows {
                self.picked.insert(i);
            }
        }
        cx.notify();
    }

    pub(super) fn quick_aggregate_sender(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(mail) = self.mails.get(row) else {
            return;
        };
        let email = crate::aggregate::sender_email(mail);
        if email.is_empty() {
            return;
        }
        let name = if mail.names_someone() {
            mail.sender.trim().to_string()
        } else {
            email.clone()
        };
        self.aggregate.quick_add_sender(&email, &name);
        self.notice = Some(t!("list-aggregate-added-sender", name = name));
        cx.notify();
    }

    pub(super) fn quick_aggregate_domain(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(mail) = self.mails.get(row) else {
            return;
        };
        let email = crate::aggregate::sender_email(mail);
        let Some(domain) = crate::aggregate::sender_domain(&email) else {
            return;
        };
        self.aggregate.quick_add_domain(&domain);
        self.notice = Some(t!("list-aggregate-added-domain", domain = domain));
        cx.notify();
    }

    /// Renders the clean subview header bar when the user clicks into a folded cluster
    /// (NetEase MailMaster style: back button + group title + Select All / Read / Archive / Delete / Ungroup).
    pub(super) fn cluster_subview_bar(
        &self,
        t: &Theme,
        cluster: &Cluster,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover = t.hover;
        let rows_select = cluster.rows.clone();
        let rows_read = cluster.rows.clone();
        let rows_archive = cluster.rows.clone();
        let rows_trash = cluster.rows.clone();
        let rule_id_ungroup = cluster.rule_id.clone();
        let is_custom = cluster.is_custom;
        let all_picked =
            !cluster.rows.is_empty() && cluster.rows.iter().all(|i| self.picked.contains(i));
        let total = cluster.rows.len();
        let unread = cluster.unread;

        div()
            .id("cluster-subview-bar")
            .flex()
            .flex_col()
            .flex_none()
            .bg(t.surface)
            .border_b_1()
            .border_color(t.border)
            .px(dp(LIST_LEFT))
            .py(dp(7.))
            .gap(dp(5.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(6.))
                    .min_w(dp(0.))
                    .child(
                        div()
                            .id("cluster-subview-back")
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(dp(4.))
                            .px(dp(7.))
                            .py(dp(3.))
                            .rounded(dp(6.))
                            .text_size(dp(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text2)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(icon("back", 14., t.text2))
                            .child(t!("list-aggregate-back"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.aggregate.close_cluster();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(cluster.name.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(dp(6.))
                            .py(dp(1.))
                            .rounded(dp(99.))
                            .bg(t.hover)
                            .text_size(dp(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if unread > 0 { t.violet } else { t.text3 })
                            .child(if unread > 0 {
                                format!("{unread}/{total}")
                            } else {
                                total.to_string()
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(6.))
                    .child(
                        div()
                            .id("cluster-subview-select")
                            .px(dp(7.))
                            .py(dp(3.))
                            .rounded(dp(6.))
                            .text_size(dp(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if all_picked { t.violet } else { t.text2 })
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(if all_picked {
                                t!("list-aggregate-deselect-all")
                            } else {
                                t!("list-aggregate-select-all")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_select_rows(rows_select.clone(), cx);
                            })),
                    )
                    .when(unread > 0, |d| {
                        d.child(
                            div()
                                .id("cluster-subview-read")
                                .px(dp(7.))
                                .py(dp(3.))
                                .rounded(dp(6.))
                                .text_size(dp(12.))
                                .text_color(t.text2)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .child(t!("list-aggregate-mark-read"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.mark_rows_read(rows_read.clone(), cx);
                                })),
                        )
                    })
                    .child(
                        div()
                            .id("cluster-subview-archive")
                            .px(dp(7.))
                            .py(dp(3.))
                            .rounded(dp(6.))
                            .text_size(dp(12.))
                            .text_color(t.text2)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(t!("list-aggregate-archive-all"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.archive_rows(rows_archive.clone(), cx);
                            })),
                    )
                    .child(
                        div()
                            .id("cluster-subview-trash")
                            .px(dp(7.))
                            .py(dp(3.))
                            .rounded(dp(6.))
                            .text_size(dp(12.))
                            .text_color(t.text2)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(t!("list-aggregate-delete-all"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trash_rows(rows_trash.clone(), cx);
                            })),
                    )
                    .child(div().flex_1())
                    .when(is_custom, |d| {
                        d.child(
                            div()
                                .id("cluster-subview-ungroup")
                                .px(dp(7.))
                                .py(dp(3.))
                                .rounded(dp(6.))
                                .text_size(dp(12.))
                                .text_color(t.rose)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .child(t!("list-aggregate-ungroup"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.aggregate.remove_rule(&rule_id_ungroup);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    /// Renders one inline folded cluster row inside the mail list.
    pub(super) fn cluster_row(
        &self,
        t: &Theme,
        idx: usize,
        cluster: &Cluster,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rule_id = cluster.rule_id.clone();
        let rule_id_ungroup = cluster.rule_id.clone();
        let is_custom = cluster.is_custom;
        let rows_for_select = cluster.rows.clone();
        let rows_for_read = cluster.rows.clone();
        let rows_for_archive = cluster.rows.clone();
        let rows_for_trash = cluster.rows.clone();
        let all_picked =
            !cluster.rows.is_empty() && cluster.rows.iter().all(|i| self.picked.contains(i));
        let total = cluster.rows.len();
        let unread = cluster.unread;
        let has_unread = unread > 0;
        let bg = t.hover;
        let hover = t.selected;
        let action_hover = t.surface;
        let preview = if cluster.latest_sender.is_empty() {
            cluster.latest_subject.to_string()
        } else {
            format!("{}: {}", cluster.latest_sender, cluster.latest_subject)
        };

        div()
            .id(("cluster-row", idx))
            .role(gpui::Role::Button)
            .aria_label(cluster.name.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(10.))
            .h(dp(CLUSTER_H))
            .px(dp(12.))
            .rounded(dp(ROW_RADIUS))
            .bg(bg)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.aggregate.open_cluster(rule_id.clone());
                cx.notify();
            }))
            // Left: select-all checkbox + layers/chevron badge
            .child(
                div()
                    .id(("cluster-select", idx))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(dp(22.))
                    .h(dp(22.))
                    .rounded(dp(5.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(action_hover))
                    .tooltip(tip(
                        t.dark,
                        if all_picked {
                            t!("list-aggregate-deselect-all")
                        } else {
                            t!("list-aggregate-select-all")
                        },
                        "",
                    ))
                    .child(checkbox_box(t, all_picked))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_select_rows(rows_for_select.clone(), cx);
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(dp(28.))
                    .h(dp(28.))
                    .rounded(dp(8.))
                    .bg(t.surface)
                    .child(icon("layers", 15., t.violet)),
            )
            // Middle: name + count + latest preview
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(dp(0.))
                    .gap(dp(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(6.))
                            .min_w(dp(0.))
                            .child(
                                div()
                                    .min_w(dp(0.))
                                    .truncate()
                                    .text_size(dp(13.5))
                                    .font_weight(if has_unread {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(t.text)
                                    .child(cluster.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .px(dp(6.))
                                    .py(dp(1.))
                                    .rounded(dp(99.))
                                    .bg(t.surface)
                                    .text_size(dp(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if has_unread { t.violet } else { t.text3 })
                                    .child(if has_unread {
                                        format!("{unread}/{total}")
                                    } else {
                                        total.to_string()
                                    }),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(dp(11.5))
                                    .text_color(t.text3)
                                    .child(cluster.latest_time.clone()),
                            ),
                    )
                    .child(
                        div()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(12.5))
                            .text_color(t.text2)
                            .child(preview),
                    ),
            )
            // Right: quick actions (mark all read, archive all)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(dp(2.))
                    .when(has_unread, |d| {
                        d.child(
                            div()
                                .id(("cluster-read", idx))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(dp(26.))
                                .h(dp(26.))
                                .rounded(dp(6.))
                                .cursor_pointer()
                                .hover(move |s| s.bg(action_hover))
                                .tooltip(tip(t.dark, t!("list-aggregate-mark-read"), ""))
                                .child(icon("check", 14., t.text2))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.mark_rows_read(rows_for_read.clone(), cx);
                                })),
                        )
                    })
                    .child(
                        div()
                            .id(("cluster-archive", idx))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(dp(26.))
                            .h(dp(26.))
                            .rounded(dp(6.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(action_hover))
                            .tooltip(tip(t.dark, t!("list-aggregate-archive-all"), ""))
                            .child(icon("archive", 14., t.text2))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.archive_rows(rows_for_archive.clone(), cx);
                            })),
                    )
                    .child(
                        div()
                            .id(("cluster-trash", idx))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(dp(26.))
                            .h(dp(26.))
                            .rounded(dp(6.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(action_hover))
                            .tooltip(tip(t.dark, t!("list-aggregate-delete-all"), ""))
                            .child(icon("trash", 14., t.text2))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.trash_rows(rows_for_trash.clone(), cx);
                            })),
                    )
                    .when(is_custom, |d| {
                        d.child(
                            div()
                                .id(("cluster-ungroup", idx))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(dp(26.))
                                .h(dp(26.))
                                .rounded(dp(6.))
                                .cursor_pointer()
                                .hover(move |s| s.bg(action_hover))
                                .tooltip(tip(t.dark, t!("list-aggregate-ungroup"), ""))
                                .child(icon("x", 13., t.text3))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.aggregate.remove_rule(&rule_id_ungroup);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    /// Renders the collapsible top aggregation & multi-select filter panel below `list-header`.
    pub(super) fn aggregate_panel(
        &self,
        t: &Theme,
        filtered_visible: &[usize],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let base_indices = self.visible_unfiltered_by_draft();
        let facets = self.aggregate.facets_for(&self.mails, &base_indices);
        let tab = self.aggregate.draft.tab;
        let active = self.aggregate.draft.is_active()
            || self.workspace.recent_only
            || self.workspace.attachments_only;
        let hover = t.hover;
        let selected_bg = t.selected;

        let tab_btn =
            |id: &'static str, label: String, target: FacetTab, cx: &mut Context<Self>| {
                let is_on = tab == target;
                div()
                    .id(id)
                    .flex_none()
                    .px(dp(8.))
                    .py(dp(4.))
                    .rounded(dp(6.))
                    .text_size(dp(12.))
                    .font_weight(if is_on {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if is_on { t.text } else { t.text2 })
                    .when(is_on, |d| d.bg(selected_bg))
                    .when(!is_on, |d| d.hover(move |s| s.bg(hover)))
                    .cursor_pointer()
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.aggregate.draft.tab = target;
                        cx.notify();
                    }))
            };

        let flag_pill =
            |id: &'static str, icon_name: &'static str, label: SharedString, on: bool| {
                div()
                    .id(id)
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(dp(4.))
                    .px(dp(7.))
                    .py(dp(3.))
                    .rounded(dp(6.))
                    .text_size(dp(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if on { t.violet } else { t.text2 })
                    .bg(if on { selected_bg } else { t.surface })
                    .hover(move |s| s.bg(hover))
                    .cursor_pointer()
                    .child(icon(icon_name, 13., if on { t.violet } else { t.text3 }))
                    .child(label)
            };

        let rules_count = self.aggregate.rules.len();
        let rules_label = if rules_count > 0 {
            format!("{} ({rules_count})", t!("list-aggregate-tab-rules"))
        } else {
            t!("list-aggregate-tab-rules").to_string()
        };

        let body: AnyElement = match tab {
            FacetTab::Senders => self.facet_checklist(
                t,
                &facets.senders,
                &self.aggregate.draft.senders,
                FacetTab::Senders,
                cx,
            ),
            FacetTab::Domains => self.facet_checklist(
                t,
                &facets.domains,
                &self.aggregate.draft.domains,
                FacetTab::Domains,
                cx,
            ),
            FacetTab::Keywords => self.facet_checklist(
                t,
                &facets.keywords,
                &self.aggregate.draft.keywords,
                FacetTab::Keywords,
                cx,
            ),
            FacetTab::Rules => self.rules_checklist(t, &base_indices, cx),
        };

        let matched_rows = filtered_visible.to_vec();
        let matched_for_select = matched_rows.clone();
        let matched_for_read = matched_rows.clone();
        let matched_for_archive = matched_rows.clone();
        let matched_for_trash = matched_rows.clone();
        let matched_all_picked =
            !matched_rows.is_empty() && matched_rows.iter().all(|i| self.picked.contains(i));
        let matched_unread = matched_rows
            .iter()
            .filter(|&&i| self.mails.get(i).is_some_and(|m| m.unread))
            .count();

        div()
            .id("aggregate-panel")
            .flex()
            .flex_col()
            .flex_none()
            .bg(t.surface)
            .border_b_1()
            .border_color(t.border)
            .px(dp(LIST_LEFT))
            .py(dp(8.))
            .gap(dp(6.))
            // Row 0: Inbox auto-aggregation mode switcher (Custom / Auto by Sender / Auto by Domain)
            .child({
                let cur_mode = self.aggregate.mode;
                let mode_pill = |id: &'static str,
                                 label: SharedString,
                                 target: GroupMode,
                                 cx: &mut Context<Self>| {
                    let on = cur_mode == target;
                    div()
                        .id(id)
                        .flex_none()
                        .px(dp(8.))
                        .py(dp(3.))
                        .rounded(dp(6.))
                        .text_size(dp(11.5))
                        .font_weight(if on {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if on { t.violet } else { t.text3 })
                        .when(on, |d| d.bg(selected_bg))
                        .when(!on, |d| d.hover(move |s| s.bg(hover)))
                        .cursor_pointer()
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.aggregate.set_mode(target);
                            cx.notify();
                        }))
                };
                div()
                    .flex()
                    .items_center()
                    .gap(dp(4.))
                    .pb(dp(4.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex_none()
                            .text_size(dp(11.5))
                            .text_color(t.text3)
                            .child(t!("list-aggregate-mode-label")),
                    )
                    .child(mode_pill(
                        "agg-mode-custom",
                        t!("list-aggregate-mode-custom"),
                        GroupMode::Custom,
                        cx,
                    ))
                    .child(mode_pill(
                        "agg-mode-sender",
                        t!("list-aggregate-mode-sender"),
                        GroupMode::AutoSender,
                        cx,
                    ))
                    .child(mode_pill(
                        "agg-mode-domain",
                        t!("list-aggregate-mode-domain"),
                        GroupMode::AutoDomain,
                        cx,
                    ))
            })
            // Row 1: Tabs + close
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(4.))
                    .child(tab_btn(
                        "agg-tab-senders",
                        t!("list-aggregate-tab-senders").to_string(),
                        FacetTab::Senders,
                        cx,
                    ))
                    .child(tab_btn(
                        "agg-tab-domains",
                        t!("list-aggregate-tab-domains").to_string(),
                        FacetTab::Domains,
                        cx,
                    ))
                    .child(tab_btn(
                        "agg-tab-keywords",
                        t!("list-aggregate-tab-keywords").to_string(),
                        FacetTab::Keywords,
                        cx,
                    ))
                    .child(tab_btn("agg-tab-rules", rules_label, FacetTab::Rules, cx))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("agg-panel-close")
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(dp(22.))
                            .h(dp(22.))
                            .rounded(dp(5.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(icon("x", 13., t.text3))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.aggregate.draft.open = false;
                                cx.notify();
                            })),
                    ),
            )
            // Row 2: Quick attribute toggles (Unread / Recently viewed / Has attachment)
            .when(tab != FacetTab::Rules, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(6.))
                        .child(
                            flag_pill(
                                "agg-flag-unread",
                                "mail-dot",
                                t!("list-aggregate-only-unread"),
                                self.aggregate.draft.unread_only,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.aggregate.draft.unread_only =
                                    !this.aggregate.draft.unread_only;
                                cx.notify();
                            })),
                        )
                        .child(
                            flag_pill(
                                "agg-flag-recent",
                                "clock",
                                t!("recent-filter-pill"),
                                self.workspace.recent_only,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.workspace.recent_only = !this.workspace.recent_only;
                                cx.notify();
                            })),
                        )
                        .child(
                            flag_pill(
                                "agg-flag-attach",
                                "attach",
                                t!("list-aggregate-has-attachment"),
                                self.workspace.attachments_only,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.workspace.attachments_only = !this.workspace.attachments_only;
                                cx.notify();
                            })),
                        ),
                )
            })
            // Row 3: Scrollable checklist
            .child(body)
            // Row 4: Active filter action bar (count, clear, bulk read/archive, save as cluster)
            .when(active, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(6.))
                        .pt(dp(6.))
                        .border_t_1()
                        .border_color(t.border)
                        .child(
                            div()
                                .text_size(dp(12.))
                                .text_color(t.text2)
                                .child(t!("list-aggregate-matched", n = matched_rows.len())),
                        )
                        .when(!matched_rows.is_empty(), |d| {
                            d.child(
                                div()
                                    .id("agg-draft-select")
                                    .px(dp(6.))
                                    .py(dp(3.))
                                    .rounded(dp(5.))
                                    .text_size(dp(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if matched_all_picked {
                                        t.violet
                                    } else {
                                        t.text2
                                    })
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .child(if matched_all_picked {
                                        t!("list-aggregate-deselect-all")
                                    } else {
                                        t!("list-aggregate-select-all")
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_select_rows(matched_for_select.clone(), cx);
                                    })),
                            )
                        })
                        .child(
                            div()
                                .id("agg-clear-draft")
                                .px(dp(6.))
                                .py(dp(3.))
                                .rounded(dp(5.))
                                .text_size(dp(12.))
                                .text_color(t.text3)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .child(t!("list-aggregate-clear"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.aggregate.draft.clear();
                                    this.workspace.recent_only = false;
                                    this.workspace.attachments_only = false;
                                    cx.notify();
                                })),
                        )
                        .child(div().flex_1())
                        .when(matched_unread > 0, |d| {
                            d.child(
                                div()
                                    .id("agg-draft-read")
                                    .px(dp(7.))
                                    .py(dp(3.))
                                    .rounded(dp(6.))
                                    .text_size(dp(12.))
                                    .text_color(t.text2)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .child(t!("list-aggregate-mark-read"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mark_rows_read(matched_for_read.clone(), cx);
                                    })),
                            )
                        })
                        .when(!matched_rows.is_empty(), |d| {
                            d.child(
                                div()
                                    .id("agg-draft-archive")
                                    .px(dp(7.))
                                    .py(dp(3.))
                                    .rounded(dp(6.))
                                    .text_size(dp(12.))
                                    .text_color(t.text2)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .child(t!("list-aggregate-archive-all"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.archive_rows(matched_for_archive.clone(), cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("agg-draft-trash")
                                    .px(dp(7.))
                                    .py(dp(3.))
                                    .rounded(dp(6.))
                                    .text_size(dp(12.))
                                    .text_color(t.text2)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .child(t!("list-aggregate-delete-all"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.trash_rows(matched_for_trash.clone(), cx);
                                    })),
                            )
                        })
                        .child(
                            div()
                                .id("agg-save-rule")
                                .px(dp(9.))
                                .py(dp(4.))
                                .rounded(dp(6.))
                                .bg(t.violet)
                                .text_size(dp(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(gpui::white())
                                .cursor_pointer()
                                .child(t!("list-aggregate-save"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let fallback = t!("list-aggregate-default-name").to_string();
                                    this.aggregate.save_draft_as_rule(&fallback);
                                    cx.notify();
                                })),
                        ),
                )
            })
            .into_any_element()
    }

    fn facet_checklist(
        &self,
        t: &Theme,
        items: &[FacetItem],
        checked: &[String],
        tab: FacetTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if items.is_empty() {
            return div()
                .py(dp(10.))
                .text_size(dp(12.))
                .text_color(t.text3)
                .child(t!("list-aggregate-empty-facets"))
                .into_any_element();
        }
        let hover = t.hover;
        div()
            .id(("agg-facets-scroll", tab as usize))
            .flex()
            .flex_col()
            .max_h(dp(180.))
            .overflow_y_scroll()
            .gap(dp(2.))
            .children(items.iter().take(60).enumerate().map(|(idx, item)| {
                let is_checked = checked.iter().any(|k| k == &item.key);
                let key = item.key.clone();
                let count_text = if item.unread > 0 {
                    format!("{}/{}", item.unread, item.total)
                } else {
                    item.total.to_string()
                };
                div()
                    .id(("agg-facet", (tab as usize) * 1000 + idx))
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .px(dp(6.))
                    .py(dp(4.))
                    .rounded(dp(6.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match tab {
                            FacetTab::Senders => this.aggregate.draft.toggle_sender(&key),
                            FacetTab::Domains => this.aggregate.draft.toggle_domain(&key),
                            FacetTab::Keywords => this.aggregate.draft.toggle_keyword(&key),
                            FacetTab::Rules => {}
                        }
                        cx.notify();
                    }))
                    // Checkbox square
                    .child(checkbox_box(t, is_checked))
                    // Label + optional detail
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(6.))
                            .flex_1()
                            .min_w(dp(0.))
                            .child(
                                div()
                                    .min_w(dp(0.))
                                    .truncate()
                                    .text_size(dp(12.5))
                                    .font_weight(if is_checked {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(t.text)
                                    .child(item.label.clone()),
                            )
                            .when_some(item.detail.clone(), |d, detail| {
                                d.child(
                                    div()
                                        .min_w(dp(0.))
                                        .truncate()
                                        .text_size(dp(11.5))
                                        .text_color(t.text3)
                                        .child(detail),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(dp(11.5))
                            .text_color(if item.unread > 0 { t.violet } else { t.text3 })
                            .child(count_text),
                    )
            }))
            .into_any_element()
    }

    fn rules_checklist(
        &self,
        t: &Theme,
        base_indices: &[usize],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.aggregate.rules.is_empty() {
            return div()
                .py(dp(10.))
                .text_size(dp(12.))
                .text_color(t.text3)
                .child(t!("list-aggregate-empty-rules"))
                .into_any_element();
        }
        let hover = t.hover;
        div()
            .id("agg-rules-scroll")
            .flex()
            .flex_col()
            .max_h(dp(180.))
            .overflow_y_scroll()
            .gap(dp(2.))
            .children(self.aggregate.rules.iter().enumerate().map(|(idx, rule)| {
                let id_toggle = rule.id.clone();
                let id_remove = rule.id.clone();
                let hits = base_indices
                    .iter()
                    .filter(|&&i| self.mails.get(i).is_some_and(|m| rule.matches(m)))
                    .count();
                div()
                    .id(("agg-rule", idx))
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .px(dp(6.))
                    .py(dp(5.))
                    .rounded(dp(6.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.aggregate.toggle_rule_enabled(&id_toggle);
                        cx.notify();
                    }))
                    .child(checkbox_box(t, rule.enabled))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(dp(0.))
                            .child(
                                div()
                                    .min_w(dp(0.))
                                    .truncate()
                                    .text_size(dp(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if rule.enabled { t.text } else { t.text3 })
                                    .child(rule.name.clone()),
                            )
                            .child(
                                div()
                                    .min_w(dp(0.))
                                    .truncate()
                                    .text_size(dp(11.))
                                    .text_color(t.text3)
                                    .child(rule.summary()),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(dp(11.5))
                            .text_color(t.text3)
                            .child(hits.to_string()),
                    )
                    .child(
                        div()
                            .id(("agg-rule-del", idx))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(dp(22.))
                            .h(dp(22.))
                            .rounded(dp(5.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(icon("x", 12., t.text3))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.aggregate.remove_rule(&id_remove);
                                cx.notify();
                            })),
                    )
            }))
            .into_any_element()
    }
}

fn checkbox_box(t: &Theme, checked: bool) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(dp(15.))
        .h(dp(15.))
        .rounded(dp(4.))
        .border_1()
        .border_color(if checked { t.violet } else { t.border })
        .bg(if checked { t.violet } else { t.surface })
        .when(checked, |d| d.child(icon("check", 11., gpui::white())))
}
