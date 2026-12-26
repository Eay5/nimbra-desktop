//! UI for MailMaster-inspired workspace hubs:
//! - Attachments Center (`attachments_hub_view`)
//! - Contacts Hub (`contacts_hub_view`)
//! - Rules & Composer Templates Hub (`rules_hub_view`)
//! - Composer quick-template picker popover (`template_picker_popover`)
//! - Shared hub navigation & row pinning / rule execution actions

use super::*;
use crate::workspace::{
    ActiveHub, AttachmentKind, RuleAction, RulesTab, WorkspaceBackup, extract_attachments_all,
    extract_contacts_all, format_size,
};

/// Maximum threads modified per manual "run mail rules now" click (protects slow IMAP servers).
const MAX_RULE_BATCH: usize = 100;
/// Maximum new unread threads auto-processed per inbox sync pass.
const MAX_AUTO_RULE_BATCH: usize = 20;
/// Maximum items rendered inside hub scroll views so 10k+ thread accounts stay responsive.
const MAX_ATT_RENDER: usize = 200;
const MAX_CONTACTS_RENDER: usize = 200;
const MAX_CONTACT_HISTORY_RENDER: usize = 100;

impl Nimbra {
    /// Switches the primary workspace inside the main window.
    pub(super) fn set_hub(&mut self, hub: ActiveHub, cx: &mut Context<Self>) {
        self.workspace.hub = hub;
        self.todo.open = hub == ActiveHub::Schedule;
        if hub != ActiveHub::Mail {
            self.mail_views.clear();
        }
        cx.notify();
    }

    /// Jumps from Attachments Center or Contacts Hub directly into a mail thread
    /// (falling back to `open_thread` for items sourced from another cached mailbox).
    pub(super) fn open_thread_from_hub(
        &mut self,
        row: Option<usize>,
        thread_id: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(r) = row.filter(|&r| r < self.mails.len()) {
            let demo_q = self.demo_query();
            if !self.shows(r, &demo_q) {
                self.unread_only = false;
                self.workspace.recent_only = false;
                self.workspace.attachments_only = false;
                self.aggregate.draft.clear();
            }
            self.set_hub(ActiveHub::Mail, cx);
            self.selected = r;
            self.picked.clear();
            self.open_selected(cx);
            cx.notify();
            return;
        }
        if !thread_id.is_empty() {
            self.set_hub(ActiveHub::Mail, cx);
            self.open_thread(thread_id, cx);
        }
    }

    /// Opens a fresh composer pre-addressed to `email` from the Contacts Hub.
    pub(super) fn compose_to_contact(&mut self, email: String, cx: &mut Context<Self>) {
        self.set_hub(ActiveHub::Mail, cx);
        let link = format!("mailto:{email}");
        self.open_mailto(&link, None, None, cx);
    }

    /// Toggles pinned state for a mail list row.
    pub(super) fn toggle_pin_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(mail) = self.mails.get(row) else {
            return;
        };
        let (tid, acct) = self.thread_key(mail);
        let pinned = self.workspace.toggle_pin(&acct, &tid);
        self.notice = Some(if pinned {
            t!("pin-notice-pinned")
        } else {
            t!("pin-notice-unpinned")
        });
        cx.notify();
    }

    /// Opens the Rules Hub pre-filled with the sender of `row`.
    pub(super) fn quick_create_rule_from_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(mail) = self.mails.get(row) else {
            return;
        };
        let email = crate::aggregate::sender_email(mail);
        let display = mail.sender.trim().to_string();
        let rule_name = if !display.is_empty() && !display.contains('@') {
            display
        } else {
            email.split('@').next().unwrap_or(&email).to_string()
        };
        self.rule_name_input
            .update(cx, |input, cx| input.set(rule_name, usize::MAX, cx));
        self.rule_sender_input
            .update(cx, |input, cx| input.set(email, usize::MAX, cx));
        self.rule_subject_input
            .update(cx, |input, cx| input.set(String::new(), 0, cx));
        self.workspace.rules_tab = RulesTab::Rules;
        self.set_hub(ActiveHub::Rules, cx);
    }

    /// Exports rules, templates, pins, VIPs, aggregation rules, and todos to a JSON file.
    pub(super) fn export_workspace_backup(&mut self, cx: &mut Context<Self>) {
        let mut pinned: Vec<String> = self.workspace.pinned.iter().cloned().collect();
        pinned.sort();
        let mut vips: Vec<String> = self.workspace.vips.iter().cloned().collect();
        vips.sort();
        let backup = WorkspaceBackup {
            version: 1,
            rules: self.workspace.rules.clone(),
            templates: self.workspace.templates.clone(),
            pinned,
            vips,
            aggregate_rules: self.aggregate.rules.clone(),
            todos: self.todo.items.clone(),
        };
        let Ok(bytes) = serde_json::to_vec_pretty(&backup) else {
            return;
        };
        let dir = crate::folders::downloads()
            .or_else(|| std::env::var_os("HOME").map(std::path::PathBuf::from))
            .unwrap_or_default();
        let asked = cx.prompt_for_new_path(&dir, Some("nimbra-workspace-backup.json"));
        cx.spawn(async move |this, cx| {
            let path = match crate::picker::answer(asked.await) {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(said) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(said.into());
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let written = cx
                .background_executor()
                .spawn(async move { std::fs::write(&path, bytes) })
                .await;
            this.update(cx, |this, cx| {
                this.notice = Some(match written {
                    Ok(()) => t!("backup-export-ok"),
                    Err(e) => t!("backup-export-err", err = e.to_string()),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Imports rules, templates, pins, VIPs, aggregation rules, and todos from a JSON backup.
    pub(super) fn import_workspace_backup(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("backup-import-prompt")),
        });
        cx.spawn(async move |this, cx| {
            let paths = match crate::picker::answer(picked.await) {
                Ok(Some(paths)) => paths,
                Ok(None) => return,
                Err(said) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(said.into());
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let parsed = cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                    serde_json::from_slice::<WorkspaceBackup>(&bytes).map_err(|e| e.to_string())
                })
                .await;
            this.update(cx, |this, cx| match parsed {
                Ok(backup) => {
                    this.workspace.rules = backup.rules;
                    this.workspace.templates = backup.templates;
                    this.workspace.pinned = backup.pinned.into_iter().collect();
                    this.workspace.vips =
                        backup.vips.into_iter().map(|s| s.to_lowercase()).collect();
                    this.aggregate.rules = backup.aggregate_rules;
                    this.todo.items = backup.todos;
                    this.workspace.save_workspace();
                    this.workspace.save_rules();
                    this.workspace.save_templates();
                    this.aggregate.save_rules();
                    this.todo.save();
                    this.notice = Some(t!("backup-import-ok"));
                    cx.notify();
                }
                Err(e) => {
                    this.notice = Some(t!("backup-import-err", err = e));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Submits a new client-side mail rule from the Rules Hub inputs.
    pub(super) fn submit_new_rule(&mut self, cx: &mut Context<Self>) {
        let name = self.rule_name_input.read(cx).text();
        let sender = self.rule_sender_input.read(cx).text();
        let subject = self.rule_subject_input.read(cx).text();
        let action = self.workspace.new_rule_action;
        let label = self.workspace.new_rule_label.clone();
        if self
            .workspace
            .add_rule(&name, &sender, &subject, action, &label)
        {
            self.rule_name_input
                .update(cx, |input, cx| input.set(String::new(), 0, cx));
            self.rule_sender_input
                .update(cx, |input, cx| input.set(String::new(), 0, cx));
            self.rule_subject_input
                .update(cx, |input, cx| input.set(String::new(), 0, cx));
            cx.notify();
        }
    }

    /// Submits a new composer template from the Templates tab inputs.
    pub(super) fn submit_new_template(&mut self, cx: &mut Context<Self>) {
        let name = self.tpl_name_input.read(cx).text();
        let body = self.tpl_body_input.read(cx).text();
        if self.workspace.add_template(&name, &body) {
            self.tpl_name_input
                .update(cx, |input, cx| input.set(String::new(), 0, cx));
            self.tpl_body_input
                .update(cx, |input, cx| input.set(String::new(), 0, cx));
            cx.notify();
        }
    }

    /// Imports a multi-line template body directly from the system clipboard.
    pub(super) fn import_template_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .filter(|s| !s.trim().is_empty())
        else {
            self.notice = Some(t!("tpl-clipboard-empty"));
            cx.notify();
            return;
        };
        let typed_name = self.tpl_name_input.read(cx).text();
        let name = if !typed_name.trim().is_empty() {
            typed_name
        } else {
            text.lines()
                .find(|l| !l.trim().is_empty())
                .map(|l| short(l.trim(), 20).to_string())
                .unwrap_or_else(|| t!("tpl-default-name").to_string())
        };
        if self.workspace.add_template(&name, &text) {
            self.tpl_name_input
                .update(cx, |input, cx| input.set(String::new(), 0, cx));
            self.tpl_body_input
                .update(cx, |input, cx| input.set(String::new(), 0, cx));
            cx.notify();
        }
    }

    /// Saves the active composer's body as a reusable template.
    pub(super) fn save_composer_as_template(&mut self, cx: &mut Context<Self>) {
        let Some(composer) = self.compose.as_ref() else {
            return;
        };
        let body = if composer.rich {
            composer.text.clone()
        } else {
            composer
                .lines
                .iter()
                .map(|l| l.read(cx).text())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let subject = composer.subject.read(cx).text();
        let name = if !subject.trim().is_empty() {
            short(subject.trim(), 24).to_string()
        } else {
            t!("tpl-default-name").to_string()
        };
        if self.workspace.add_template(&name, &body) {
            self.notice = Some(t!("tpl-saved-from-compose"));
            cx.notify();
        }
    }

    /// Silently runs enabled client-side mail rules against newly arrived unread inbox mail.
    pub(super) fn auto_apply_mail_rules(&mut self, cx: &mut Context<Self>) {
        if !inbox_like(self.mailbox)
            || self.is_demo()
            || self.in_scheduled()
            || !self.picked.is_empty()
        {
            return;
        }
        let enabled: Vec<_> = self
            .workspace
            .rules
            .iter()
            .filter(|r| r.enabled)
            .cloned()
            .collect();
        if enabled.is_empty() {
            return;
        }
        let mut candidates = Vec::new();
        for (i, mail) in self.mails.iter().enumerate() {
            if !mail.unread || self.done.get(i).copied().unwrap_or(false) {
                continue;
            }
            let Some(rule) = enabled.iter().find(|r| r.matches(mail)) else {
                continue;
            };
            let (tid, acct) = self.thread_key(mail);
            let seen_key = format!("{}:{acct}:{tid}", rule.id);
            if self.workspace.auto_applied_rules.insert(seen_key) {
                candidates.push(i);
            }
        }
        if !candidates.is_empty() {
            self.apply_rules_to_rows(candidates, true, cx);
        }
    }

    /// Runs all enabled client-side mail rules across the current loaded mailbox (capped at 100).
    pub(super) fn run_mail_rules_now(&mut self, cx: &mut Context<Self>) {
        let rows: Vec<usize> = (0..self.mails.len())
            .filter(|&i| !self.done.get(i).copied().unwrap_or(false))
            .collect();
        self.apply_rules_to_rows(rows, false, cx);
    }

    fn apply_rules_to_rows(&mut self, rows: Vec<usize>, auto: bool, cx: &mut Context<Self>) {
        let enabled: Vec<_> = self
            .workspace
            .rules
            .iter()
            .filter(|r| r.enabled)
            .cloned()
            .collect();
        if enabled.is_empty() {
            if !auto {
                self.notice = Some(t!("rules-run-none-enabled"));
                cx.notify();
            }
            return;
        }
        let limit = if auto {
            MAX_AUTO_RULE_BATCH
        } else {
            MAX_RULE_BATCH
        };
        let mut to_read = Vec::new();
        let mut to_star = Vec::new();
        let mut to_archive = Vec::new();
        let mut to_trash = Vec::new();
        let mut to_move: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();
        let mut total_matched = 0usize;

        for i in rows {
            let Some(mail) = self.mails.get(i) else {
                continue;
            };
            if self.done.get(i).copied().unwrap_or(false) {
                continue;
            }
            let Some(rule) = enabled.iter().find(|r| r.matches(mail)) else {
                continue;
            };
            match rule.action {
                RuleAction::MarkRead if mail.unread => {
                    total_matched += 1;
                    if total_matched <= limit {
                        to_read.push(i);
                    }
                }
                RuleAction::Star if !mail.starred => {
                    total_matched += 1;
                    if total_matched <= limit {
                        to_star.push(i);
                    }
                }
                RuleAction::Archive => {
                    total_matched += 1;
                    if total_matched <= limit {
                        to_archive.push(i);
                    }
                }
                RuleAction::MoveToLabel if !rule.target_label.is_empty() => {
                    let valid = self.labels.iter().any(|l| l.id == rule.target_label);
                    if valid {
                        total_matched += 1;
                        if total_matched <= limit {
                            to_move
                                .entry(rule.target_label.clone())
                                .or_default()
                                .push(i);
                        }
                    }
                }
                RuleAction::Trash => {
                    total_matched += 1;
                    if total_matched <= limit {
                        to_trash.push(i);
                    }
                }
                RuleAction::MarkRead | RuleAction::Star | RuleAction::MoveToLabel => {}
            }
        }

        if total_matched == 0 {
            if !auto {
                self.notice = Some(t!("rules-run-zero"));
                cx.notify();
            }
            return;
        }

        let moved_count: usize = to_move.values().map(Vec::len).sum();
        let applied =
            to_read.len() + to_star.len() + to_archive.len() + to_trash.len() + moved_count;
        self.gather(cx, |this, cx| {
            for row in to_read {
                this.set_unread(row, false, cx);
            }
            for row in to_star {
                this.set_row_starred(row, true, cx);
            }
        });
        if !to_move.is_empty() && !self.in_scheduled() {
            for (label_id, batch) in to_move {
                self.picked = batch.into_iter().collect();
                self.move_selected(MoveTarget::Label(label_id), cx);
            }
        }
        if !to_archive.is_empty() && !self.in_scheduled() {
            self.picked = to_archive.into_iter().collect();
            self.remove_picked(mail::Change::Archive, cx);
        }
        if !to_trash.is_empty() && !self.in_scheduled() {
            self.picked = to_trash.into_iter().collect();
            self.remove_picked(mail::Change::Trash, cx);
        }
        let rest = total_matched.saturating_sub(applied);
        self.notice = Some(if auto {
            t!("rules-run-auto-done", n = applied)
        } else if rest > 0 {
            t!("rules-run-capped", done = applied, rest = rest)
        } else {
            t!("rules-run-done", n = applied)
        });
        cx.notify();
    }

    /// Inserts a template body into the active composer (rich HTML editor or plain line inputs).
    pub(super) fn insert_template_into_composer(&mut self, body: String, cx: &mut Context<Self>) {
        self.workspace.template_picker_open = false;
        let rich = self.compose.as_ref().is_some_and(|c| c.rich);
        if rich {
            let html = crate::editor::text_to_html(&body);
            if let Some(editor) = &self.editor {
                editor.replace_selection(&html);
            }
            cx.notify();
            return;
        }
        let lines: Vec<String> = body.lines().take(200).map(str::to_string).collect();
        let mut fields = Vec::new();
        for n in 1..lines.len() {
            fields.push(self.new_field(Field::Line(n), "", cx));
        }
        let Some(composer) = self.compose.as_mut() else {
            cx.notify();
            return;
        };
        composer.lines.truncate(1);
        let first = lines.first().cloned().unwrap_or_default();
        composer.lines[0].update(cx, |input, cx| input.set(first, usize::MAX, cx));
        for ((line, subscription), text) in fields.into_iter().zip(lines.into_iter().skip(1)) {
            line.update(cx, |input, cx| input.set(text, usize::MAX, cx));
            composer.lines.push(line);
            composer._subscriptions.push(subscription);
        }
        self.composer_changed(cx);
        cx.notify();
    }

    fn rule_action_label(action: RuleAction) -> SharedString {
        match action {
            RuleAction::MarkRead => t!("rules-action-read"),
            RuleAction::Archive => t!("rules-action-archive"),
            RuleAction::Star => t!("rules-action-star"),
            RuleAction::MoveToLabel => t!("rules-action-move"),
            RuleAction::Trash => t!("rules-action-trash"),
        }
    }

    fn attachment_kind_label(kind: AttachmentKind) -> SharedString {
        match kind {
            AttachmentKind::All => t!("att-cat-all"),
            AttachmentKind::Document => t!("att-cat-doc"),
            AttachmentKind::Spreadsheet => t!("att-cat-sheet"),
            AttachmentKind::Image => t!("att-cat-image"),
            AttachmentKind::Archive => t!("att-cat-archive"),
        }
    }

    /// Attachments Center workspace view.
    pub(super) fn attachments_hub_view(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let cached: Vec<&Mail> = self.cache.values().flat_map(|v| v.iter()).collect();
        let all = extract_attachments_all(&self.mails, &cached);
        let q = self.workspace.att_query.trim().to_lowercase();
        let kind_filter = self.workspace.att_kind;
        let filtered: Vec<_> = all
            .iter()
            .filter(|a| {
                if !kind_filter.matches(a.kind) {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                a.name.to_lowercase().contains(&q)
                    || a.sender.to_lowercase().contains(&q)
                    || a.subject.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        let hover = t.hover;
        let selected_bg = t.selected;
        let kinds = [
            AttachmentKind::All,
            AttachmentKind::Document,
            AttachmentKind::Spreadsheet,
            AttachmentKind::Image,
            AttachmentKind::Archive,
        ];

        div()
            .id("attachments-hub")
            .flex()
            .flex_col()
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .bg(t.surface)
            // Header
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(12.))
                    .px(dp(20.))
                    .py(dp(14.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(icon("attach", 18., t.violet))
                    .child(
                        div()
                            .text_size(dp(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(t!("att-hub-title")),
                    )
                    .child(
                        div()
                            .px(dp(7.))
                            .py(dp(1.))
                            .rounded(dp(99.))
                            .bg(t.raised)
                            .text_size(dp(11.5))
                            .text_color(t.text2)
                            .child(t!("att-hub-count", n = filtered.len())),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(6.))
                            .w(dp(240.))
                            .px(dp(10.))
                            .py(dp(5.))
                            .rounded(dp(8.))
                            .bg(t.raised)
                            .border_1()
                            .border_color(t.border)
                            .child(icon("search", 13., t.text3))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(dp(0.))
                                    .child(self.att_search_input.clone()),
                            ),
                    ),
            )
            // Category pills
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(6.))
                    .px(dp(20.))
                    .py(dp(10.))
                    .border_b_1()
                    .border_color(t.border)
                    .children(kinds.into_iter().map(|kind| {
                        let active = kind_filter == kind;
                        div()
                            .id(("att-kind", kind as usize))
                            .flex()
                            .items_center()
                            .gap(dp(5.))
                            .px(dp(10.))
                            .py(dp(4.))
                            .rounded(dp(99.))
                            .cursor_pointer()
                            .bg(if active { selected_bg } else { t.raised })
                            .border_1()
                            .border_color(if active { t.violet } else { t.border })
                            .text_size(dp(12.))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active { t.violet } else { t.text2 })
                            .hover(move |s| s.bg(hover))
                            .child(icon(
                                kind.icon(),
                                12.5,
                                if active { t.violet } else { t.text3 },
                            ))
                            .child(Self::attachment_kind_label(kind))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.workspace.att_kind = kind;
                                cx.notify();
                            }))
                    })),
            )
            // List body
            .child(if filtered.is_empty() {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(dp(8.))
                    .text_color(t.text3)
                    .child(icon("attach", 28., t.text3))
                    .child(div().text_size(dp(13.)).child(t!("att-hub-empty")))
                    .into_any_element()
            } else {
                let total = filtered.len();
                let shown = total.min(MAX_ATT_RENDER);
                div()
                    .id("att-hub-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px(dp(20.))
                    .py(dp(10.))
                    .flex()
                    .flex_col()
                    .gap(dp(6.))
                    .children(filtered.into_iter().take(MAX_ATT_RENDER).enumerate().map(
                        |(idx, att)| {
                            let row = att.row;
                            let tid = att.thread_id.clone();
                            let size_text = format_size(att.size);
                            div()
                                .id(("att-item", idx))
                                .flex()
                                .items_center()
                                .gap(dp(12.))
                                .px(dp(14.))
                                .py(dp(10.))
                                .rounded(dp(10.))
                                .bg(t.raised)
                                .border_1()
                                .border_color(t.border)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .child(
                                    div()
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .w(dp(34.))
                                        .h(dp(34.))
                                        .rounded(dp(8.))
                                        .bg(selected_bg)
                                        .child(icon(att.kind.icon(), 16., t.violet)),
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
                                                .flex()
                                                .items_center()
                                                .gap(dp(6.))
                                                .min_w(dp(0.))
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(dp(13.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(t.text)
                                                        .child(att.name.clone()),
                                                )
                                                .when(att.unloaded_hint, |d| {
                                                    d.child(
                                                        div()
                                                            .flex_none()
                                                            .px(dp(5.))
                                                            .py(dp(1.))
                                                            .rounded(dp(4.))
                                                            .bg(t.hover)
                                                            .text_size(dp(10.5))
                                                            .text_color(t.text3)
                                                            .child(t!("att-hub-unloaded")),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(dp(11.5))
                                                .text_color(t.text3)
                                                .child(format!(
                                                    "{} · {}",
                                                    att.sender,
                                                    if att.subject.is_empty() {
                                                        "（无主题）".to_string()
                                                    } else {
                                                        att.subject
                                                    }
                                                )),
                                        ),
                                )
                                .when(!size_text.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .text_size(dp(11.5))
                                            .text_color(t.text2)
                                            .child(size_text),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_none()
                                        .w(dp(64.))
                                        .text_right()
                                        .text_size(dp(11.5))
                                        .text_color(t.text3)
                                        .child(att.time),
                                )
                                .when_some(att.attachment.clone(), |d, file| {
                                    let file_dl = file.clone();
                                    let acct_dl = att.account.clone();
                                    let acct_open = att.account.clone();
                                    d.child(
                                        div()
                                            .id(("att-dl", idx))
                                            .flex_none()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(dp(26.))
                                            .h(dp(26.))
                                            .rounded(dp(6.))
                                            .bg(t.surface)
                                            .border_1()
                                            .border_color(t.border)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .tooltip(tip(t.dark, t!("att-hub-download"), ""))
                                            .child(icon("download", 13., t.text2))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                let acct = acct_dl
                                                    .as_deref()
                                                    .unwrap_or(this.account_id.as_str())
                                                    .to_string();
                                                this.fetch_attachment(
                                                    file_dl.clone(),
                                                    Some(acct.as_str()),
                                                    crate::app::reading::Fetch::Show,
                                                    None,
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(("att-open", idx))
                                            .flex_none()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(dp(26.))
                                            .h(dp(26.))
                                            .rounded(dp(6.))
                                            .bg(t.surface)
                                            .border_1()
                                            .border_color(t.border)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .tooltip(tip(t.dark, t!("att-hub-open-file"), ""))
                                            .child(icon("external", 13., t.text2))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                let acct = acct_open
                                                    .as_deref()
                                                    .unwrap_or(this.account_id.as_str())
                                                    .to_string();
                                                this.fetch_attachment(
                                                    file.clone(),
                                                    Some(acct.as_str()),
                                                    crate::app::reading::Fetch::Open,
                                                    None,
                                                    cx,
                                                );
                                            })),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_none()
                                        .px(dp(8.))
                                        .py(dp(4.))
                                        .rounded(dp(6.))
                                        .bg(t.surface)
                                        .border_1()
                                        .border_color(t.border)
                                        .text_size(dp(11.5))
                                        .text_color(t.violet)
                                        .child(t!("att-hub-open-mail")),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_thread_from_hub(row, tid.clone(), cx);
                                }))
                        },
                    ))
                    .when(total > shown, |d| {
                        d.child(
                            div()
                                .py(dp(8.))
                                .text_center()
                                .text_size(dp(11.5))
                                .text_color(t.text3)
                                .child(t!("hub-truncated-hint", shown = shown, total = total)),
                        )
                    })
                    .into_any_element()
            })
            .into_any_element()
    }

    /// Contacts Hub workspace view.
    pub(super) fn contacts_hub_view(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let cached: Vec<&Mail> = self.cache.values().flat_map(|v| v.iter()).collect();
        let cached_by_id: HashMap<&str, &Mail> = cached
            .iter()
            .filter_map(|&m| Some((m.id.as_deref()?, m)))
            .collect();
        let contacts = extract_contacts_all(&self.mails, &cached);
        let q = self.workspace.contact_query.trim().to_lowercase();
        let vip_only = self.workspace.contacts_vip_only;
        let filtered: Vec<_> = contacts
            .iter()
            .filter(|c| {
                if vip_only && !self.workspace.is_vip(&c.email) {
                    return false;
                }
                q.is_empty()
                    || c.display_name.to_lowercase().contains(&q)
                    || c.email.to_lowercase().contains(&q)
                    || c.domain.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        let active_contact = self
            .workspace
            .selected_contact
            .as_deref()
            .and_then(|sel| filtered.iter().find(|c| c.email == sel))
            .or_else(|| filtered.first())
            .cloned();

        let hover = t.hover;
        let selected_bg = t.selected;

        div()
            .id("contacts-hub")
            .flex()
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .bg(t.surface)
            // Left list
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w(dp(300.))
                    .h_full()
                    .border_r_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(8.))
                            .px(dp(14.))
                            .py(dp(12.))
                            .border_b_1()
                            .border_color(t.border)
                            .child(icon("users", 16., t.violet))
                            .child(
                                div()
                                    .text_size(dp(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text)
                                    .child(t!("contacts-hub-title")),
                            )
                            .child(
                                div()
                                    .text_size(dp(11.5))
                                    .text_color(t.text3)
                                    .child(filtered.len().to_string()),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id("contacts-vip-toggle")
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(dp(3.))
                                    .px(dp(7.))
                                    .py(dp(3.))
                                    .rounded(dp(99.))
                                    .cursor_pointer()
                                    .bg(if vip_only {
                                        t.amber.opacity(0.18)
                                    } else {
                                        t.raised
                                    })
                                    .border_1()
                                    .border_color(if vip_only { t.amber } else { t.border })
                                    .text_size(dp(11.))
                                    .font_weight(if vip_only {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if vip_only { t.amber } else { t.text2 })
                                    .child(icon(
                                        if vip_only { "star-fill" } else { "star" },
                                        11.,
                                        if vip_only { t.amber } else { t.text3 },
                                    ))
                                    .child("VIP")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.workspace.contacts_vip_only =
                                            !this.workspace.contacts_vip_only;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div().px(dp(12.)).py(dp(8.)).child(
                            div()
                                .flex()
                                .items_center()
                                .gap(dp(6.))
                                .px(dp(9.))
                                .py(dp(5.))
                                .rounded(dp(8.))
                                .bg(t.raised)
                                .border_1()
                                .border_color(t.border)
                                .child(icon("search", 13., t.text3))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(dp(0.))
                                        .child(self.contact_search_input.clone()),
                                ),
                        ),
                    )
                    .child({
                        let total_contacts = filtered.len();
                        let shown_contacts = total_contacts.min(MAX_CONTACTS_RENDER);
                        div()
                            .id("contacts-list-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .px(dp(8.))
                            .pb(dp(10.))
                            .flex()
                            .flex_col()
                            .gap(dp(2.))
                            .children(
                                filtered
                                    .into_iter()
                                    .take(MAX_CONTACTS_RENDER)
                                    .enumerate()
                                    .map(|(idx, c)| {
                                        let is_sel = active_contact
                                            .as_ref()
                                            .is_some_and(|a| a.email == c.email);
                                        let initials: String = c
                                            .display_name
                                            .chars()
                                            .take(2)
                                            .collect::<String>()
                                            .to_uppercase();
                                        let email = c.email.clone();
                                        div()
                                            .id(("contact-row", idx))
                                            .flex()
                                            .items_center()
                                            .gap(dp(10.))
                                            .px(dp(10.))
                                            .py(dp(8.))
                                            .rounded(dp(8.))
                                            .cursor_pointer()
                                            .when(is_sel, |d| d.bg(selected_bg))
                                            .when(!is_sel, |d| d.hover(move |s| s.bg(hover)))
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .w(dp(30.))
                                                    .h(dp(30.))
                                                    .rounded_full()
                                                    .bg(t.raised)
                                                    .border_1()
                                                    .border_color(t.border)
                                                    .text_size(dp(11.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(t.violet)
                                                    .child(initials),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .flex_1()
                                                    .min_w(dp(0.))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(dp(4.))
                                                            .min_w(dp(0.))
                                                            .child(
                                                                div()
                                                                    .truncate()
                                                                    .text_size(dp(12.5))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(t.text)
                                                                    .child(c.display_name),
                                                            )
                                                            .when(
                                                                self.workspace.is_vip(&c.email),
                                                                |d| {
                                                                    d.child(icon(
                                                                        "star-fill",
                                                                        11.,
                                                                        t.amber,
                                                                    ))
                                                                },
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .text_size(dp(11.))
                                                            .text_color(t.text3)
                                                            .child(c.email),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .px(dp(6.))
                                                    .py(dp(1.))
                                                    .rounded(dp(99.))
                                                    .bg(t.raised)
                                                    .text_size(dp(10.5))
                                                    .text_color(t.text2)
                                                    .child(c.thread_count.to_string()),
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.workspace.selected_contact =
                                                    Some(email.clone());
                                                cx.notify();
                                            }))
                                    }),
                            )
                            .when(total_contacts > shown_contacts, |d| {
                                d.child(
                                    div()
                                        .py(dp(8.))
                                        .text_center()
                                        .text_size(dp(11.))
                                        .text_color(t.text3)
                                        .child(t!(
                                            "hub-truncated-hint",
                                            shown = shown_contacts,
                                            total = total_contacts
                                        )),
                                )
                            })
                    }),
            )
            // Right detail pane
            .child(if let Some(c) = active_contact {
                let compose_email = c.email.clone();
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(dp(0.))
                    .h_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(14.))
                            .px(dp(24.))
                            .py(dp(20.))
                            .border_b_1()
                            .border_color(t.border)
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(dp(46.))
                                    .h(dp(46.))
                                    .rounded_full()
                                    .bg(selected_bg)
                                    .text_size(dp(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.violet)
                                    .child(
                                        c.display_name
                                            .chars()
                                            .take(2)
                                            .collect::<String>()
                                            .to_uppercase(),
                                    ),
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
                                            .text_size(dp(16.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.text)
                                            .child(c.display_name),
                                    )
                                    .child(
                                        div()
                                            .text_size(dp(12.5))
                                            .text_color(t.text2)
                                            .child(c.email.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(dp(10.))
                                            .pt(dp(2.))
                                            .text_size(dp(11.5))
                                            .text_color(t.text3)
                                            .child(t!("contacts-hub-threads", n = c.thread_count))
                                            .child(t!(
                                                "contacts-hub-attachments",
                                                n = c.attachment_count
                                            )),
                                    ),
                            )
                            .child({
                                let vip_email = c.email.clone();
                                let is_vip = self.workspace.is_vip(&vip_email);
                                div()
                                    .id("contact-vip-btn")
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(dp(5.))
                                    .px(dp(10.))
                                    .py(dp(7.))
                                    .rounded(dp(8.))
                                    .bg(if is_vip {
                                        t.amber.opacity(0.16)
                                    } else {
                                        t.raised
                                    })
                                    .border_1()
                                    .border_color(if is_vip { t.amber } else { t.border })
                                    .text_size(dp(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if is_vip { t.amber } else { t.text2 })
                                    .cursor_pointer()
                                    .child(icon(
                                        if is_vip { "star-fill" } else { "star" },
                                        13.,
                                        if is_vip { t.amber } else { t.text3 },
                                    ))
                                    .child(if is_vip {
                                        t!("contacts-vip-remove")
                                    } else {
                                        t!("contacts-vip-add")
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let now = this.workspace.toggle_vip(&vip_email);
                                        this.notice = Some(if now {
                                            t!("contacts-vip-added")
                                        } else {
                                            t!("contacts-vip-removed")
                                        });
                                        cx.notify();
                                    }))
                            })
                            .child(
                                div()
                                    .id("contact-compose-btn")
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(dp(6.))
                                    .px(dp(14.))
                                    .py(dp(7.))
                                    .rounded(dp(8.))
                                    .bg(t.violet)
                                    .text_size(dp(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(gpui::white())
                                    .cursor_pointer()
                                    .child(icon("mail", 13.5, gpui::white()))
                                    .child(t!("contacts-hub-compose"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.compose_to_contact(compose_email.clone(), cx);
                                    })),
                            ),
                    )
                    .child({
                        let total_hist = c.rows.len();
                        let shown_hist = total_hist.min(MAX_CONTACT_HISTORY_RENDER);
                        div()
                            .id("contacts-history-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .px(dp(24.))
                            .py(dp(14.))
                            .flex()
                            .flex_col()
                            .gap(dp(6.))
                            .child(
                                div()
                                    .pb(dp(4.))
                                    .text_size(dp(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text2)
                                    .child(t!("contacts-hub-history")),
                            )
                            .children(
                                c.rows
                                    .into_iter()
                                    .take(MAX_CONTACT_HISTORY_RENDER)
                                    .enumerate()
                                    .filter_map(|(hidx, (row, tid))| {
                                        let m = match row {
                                            Some(r) => self.mails.get(r),
                                            None => cached_by_id.get(tid.as_str()).copied(),
                                        }?;
                                        let has_att = m.has_attachments == Some(true);
                                        let subject = m.shown_subject().to_string();
                                        let snippet = m.snippet.clone();
                                        let time = m.time.clone();
                                        Some(
                                            div()
                                                .id(("contact-mail", hidx))
                                                .flex()
                                                .items_center()
                                                .gap(dp(10.))
                                                .px(dp(12.))
                                                .py(dp(9.))
                                                .rounded(dp(8.))
                                                .bg(t.raised)
                                                .border_1()
                                                .border_color(t.border)
                                                .cursor_pointer()
                                                .hover(move |s| s.bg(hover))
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
                                                                .gap(dp(5.))
                                                                .child(
                                                                    div()
                                                                        .truncate()
                                                                        .text_size(dp(13.))
                                                                        .font_weight(if m.unread {
                                                                            FontWeight::SEMIBOLD
                                                                        } else {
                                                                            FontWeight::NORMAL
                                                                        })
                                                                        .text_color(t.text)
                                                                        .child(subject),
                                                                )
                                                                .when(has_att, |d| {
                                                                    d.child(icon(
                                                                        "attach", 12., t.text3,
                                                                    ))
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .truncate()
                                                                .text_size(dp(11.5))
                                                                .text_color(t.text3)
                                                                .child(snippet),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_none()
                                                        .text_size(dp(11.5))
                                                        .text_color(t.text3)
                                                        .child(time),
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.open_thread_from_hub(row, tid.clone(), cx);
                                                })),
                                        )
                                    }),
                            )
                            .when(total_hist > shown_hist, |d| {
                                d.child(
                                    div()
                                        .py(dp(8.))
                                        .text_center()
                                        .text_size(dp(11.5))
                                        .text_color(t.text3)
                                        .child(t!(
                                            "hub-truncated-hint",
                                            shown = shown_hist,
                                            total = total_hist
                                        )),
                                )
                            })
                    })
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(dp(8.))
                    .text_color(t.text3)
                    .child(icon("users", 28., t.text3))
                    .child(div().text_size(dp(13.)).child(t!("contacts-hub-empty")))
                    .into_any_element()
            })
            .into_any_element()
    }

    /// Rules & Composer Templates Hub workspace view.
    pub(super) fn rules_hub_view(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.workspace.rules_tab;
        let hover = t.hover;
        let selected_bg = t.selected;

        let tab_btn = |id: &'static str, label: SharedString, target: RulesTab| {
            let active = tab == target;
            div()
                .id(id)
                .px(dp(12.))
                .py(dp(5.))
                .rounded(dp(7.))
                .cursor_pointer()
                .bg(if active { selected_bg } else { t.surface })
                .text_size(dp(12.5))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { t.violet } else { t.text2 })
                .hover(move |s| s.bg(hover))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.workspace.rules_tab = target;
                    cx.notify();
                }))
        };

        div()
            .id("rules-hub")
            .flex()
            .flex_col()
            .flex_1()
            .min_w(dp(0.))
            .h_full()
            .bg(t.surface)
            // Top bar
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .px(dp(20.))
                    .py(dp(14.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(icon("zap", 18., t.violet))
                    .child(tab_btn(
                        "rules-tab-rules",
                        t!("rules-tab-rules"),
                        RulesTab::Rules,
                    ))
                    .child(tab_btn(
                        "rules-tab-tpl",
                        t!("rules-tab-templates"),
                        RulesTab::Templates,
                    ))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("workspace-backup-export")
                            .flex()
                            .items_center()
                            .gap(dp(4.))
                            .px(dp(9.))
                            .py(dp(5.))
                            .rounded(dp(7.))
                            .bg(t.raised)
                            .border_1()
                            .border_color(t.border)
                            .text_size(dp(11.5))
                            .text_color(t.text2)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(icon("download", 12., t.text3))
                            .child(t!("backup-export-btn"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_workspace_backup(cx);
                            })),
                    )
                    .child(
                        div()
                            .id("workspace-backup-import")
                            .flex()
                            .items_center()
                            .gap(dp(4.))
                            .px(dp(9.))
                            .py(dp(5.))
                            .rounded(dp(7.))
                            .bg(t.raised)
                            .border_1()
                            .border_color(t.border)
                            .text_size(dp(11.5))
                            .text_color(t.text2)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(icon("folder-input", 12., t.text3))
                            .child(t!("backup-import-btn"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.import_workspace_backup(cx);
                            })),
                    )
                    .when(tab == RulesTab::Rules, |d| {
                        d.child(
                            div()
                                .id("rules-run-now")
                                .flex()
                                .items_center()
                                .gap(dp(5.))
                                .px(dp(12.))
                                .py(dp(6.))
                                .rounded(dp(7.))
                                .bg(t.violet)
                                .text_size(dp(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(gpui::white())
                                .cursor_pointer()
                                .child(icon("zap", 12.5, gpui::white()))
                                .child(t!("rules-run-now"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_mail_rules_now(cx);
                                })),
                        )
                    }),
            )
            // Body
            .child(match tab {
                RulesTab::Rules => self.rules_tab_body(t, cx),
                RulesTab::Templates => self.templates_tab_body(t, cx),
            })
            .into_any_element()
    }

    fn rules_tab_body(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let hover = t.hover;
        let selected_bg = t.selected;
        let current_action = self.workspace.new_rule_action;

        div()
            .id("rules-scroll")
            .flex_1()
            .overflow_y_scroll()
            .px(dp(20.))
            .py(dp(16.))
            .flex()
            .flex_col()
            .gap(dp(14.))
            // New rule builder card
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(10.))
                    .p(dp(14.))
                    .rounded(dp(10.))
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .text_size(dp(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(t!("rules-new-title")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(8.))
                            .child(
                                div()
                                    .w(dp(180.))
                                    .px(dp(10.))
                                    .py(dp(6.))
                                    .rounded(dp(7.))
                                    .bg(t.surface)
                                    .border_1()
                                    .border_color(t.border)
                                    .child(self.rule_name_input.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(dp(0.))
                                    .px(dp(10.))
                                    .py(dp(6.))
                                    .rounded(dp(7.))
                                    .bg(t.surface)
                                    .border_1()
                                    .border_color(t.border)
                                    .child(self.rule_sender_input.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(dp(0.))
                                    .px(dp(10.))
                                    .py(dp(6.))
                                    .rounded(dp(7.))
                                    .bg(t.surface)
                                    .border_1()
                                    .border_color(t.border)
                                    .child(self.rule_subject_input.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(dp(6.))
                            .children(RuleAction::ALL.into_iter().map(|action| {
                                let active = current_action == action;
                                div()
                                    .id(("rule-act", action as usize))
                                    .flex()
                                    .items_center()
                                    .gap(dp(4.))
                                    .px(dp(9.))
                                    .py(dp(4.))
                                    .rounded(dp(6.))
                                    .cursor_pointer()
                                    .bg(if active { selected_bg } else { t.surface })
                                    .border_1()
                                    .border_color(if active { t.violet } else { t.border })
                                    .text_size(dp(11.5))
                                    .text_color(if active { t.violet } else { t.text2 })
                                    .hover(move |s| s.bg(hover))
                                    .child(icon(
                                        action.icon(),
                                        12.,
                                        if active { t.violet } else { t.text3 },
                                    ))
                                    .child(Self::rule_action_label(action))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.workspace.new_rule_action = action;
                                        if action == RuleAction::MoveToLabel
                                            && this.workspace.new_rule_label.is_empty()
                                            && let Some(first) = this.labels.first()
                                        {
                                            this.workspace.new_rule_label = first.id.clone();
                                        }
                                        cx.notify();
                                    }))
                            }))
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id("rule-add-btn")
                                    .px(dp(12.))
                                    .py(dp(5.))
                                    .rounded(dp(7.))
                                    .bg(t.violet)
                                    .text_size(dp(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(gpui::white())
                                    .cursor_pointer()
                                    .child(t!("rules-add-btn"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_new_rule(cx);
                                    })),
                            ),
                    )
                    .when(current_action == RuleAction::MoveToLabel, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(dp(6.))
                                .pt(dp(2.))
                                .child(
                                    div()
                                        .text_size(dp(11.5))
                                        .text_color(t.text3)
                                        .child(t!("rules-target-label-hint")),
                                )
                                .when(self.labels.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .text_size(dp(11.5))
                                            .text_color(t.text3)
                                            .child(t!("rules-no-labels")),
                                    )
                                })
                                .children(self.labels.iter().enumerate().map(|(lidx, lbl)| {
                                    let active = self.workspace.new_rule_label == lbl.id;
                                    let lid = lbl.id.clone();
                                    div()
                                        .id(("rule-label-pick", lidx))
                                        .px(dp(8.))
                                        .py(dp(3.))
                                        .rounded(dp(6.))
                                        .cursor_pointer()
                                        .bg(if active { selected_bg } else { t.surface })
                                        .border_1()
                                        .border_color(if active { t.violet } else { t.border })
                                        .text_size(dp(11.5))
                                        .text_color(if active { t.violet } else { t.text2 })
                                        .hover(move |s| s.bg(hover))
                                        .child(lbl.name.clone())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.workspace.new_rule_label = lid.clone();
                                            cx.notify();
                                        }))
                                })),
                        )
                    }),
            )
            // Rules list
            .child(if self.workspace.rules.is_empty() {
                div()
                    .py(dp(30.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(dp(6.))
                    .text_color(t.text3)
                    .child(icon("zap", 24., t.text3))
                    .child(div().text_size(dp(12.5)).child(t!("rules-empty")))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(6.))
                    .children(self.workspace.rules.iter().enumerate().map(|(idx, rule)| {
                        let toggle_id = rule.id.clone();
                        let delete_id = rule.id.clone();
                        let desc = if !rule.sender_or_domain.is_empty()
                            && !rule.subject_keyword.is_empty()
                        {
                            format!("{} · {}", rule.sender_or_domain, rule.subject_keyword)
                        } else if !rule.sender_or_domain.is_empty() {
                            rule.sender_or_domain.clone()
                        } else {
                            rule.subject_keyword.clone()
                        };
                        div()
                            .id(("rule-row", idx))
                            .flex()
                            .items_center()
                            .gap(dp(12.))
                            .px(dp(14.))
                            .py(dp(10.))
                            .rounded(dp(10.))
                            .bg(t.raised)
                            .border_1()
                            .border_color(t.border)
                            .child(
                                div()
                                    .id(("rule-toggle", idx))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(dp(18.))
                                    .h(dp(18.))
                                    .rounded(dp(4.))
                                    .cursor_pointer()
                                    .bg(if rule.enabled { t.violet } else { t.surface })
                                    .border_1()
                                    .border_color(if rule.enabled { t.violet } else { t.border })
                                    .when(rule.enabled, |d| {
                                        d.child(icon("check", 12., gpui::white()))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.workspace.toggle_rule(&toggle_id);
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
                                            .truncate()
                                            .text_size(dp(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if rule.enabled { t.text } else { t.text3 })
                                            .child(rule.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(dp(11.5))
                                            .text_color(t.text3)
                                            .child(desc),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(dp(4.))
                                    .px(dp(8.))
                                    .py(dp(3.))
                                    .rounded(dp(6.))
                                    .bg(t.surface)
                                    .border_1()
                                    .border_color(t.border)
                                    .text_size(dp(11.5))
                                    .text_color(t.text2)
                                    .child(icon(rule.action.icon(), 12., t.text3))
                                    .child(if rule.action == RuleAction::MoveToLabel {
                                        let label_name = self
                                            .labels
                                            .iter()
                                            .find(|l| l.id == rule.target_label)
                                            .map(|l| l.name.as_str())
                                            .unwrap_or(rule.target_label.as_str());
                                        SharedString::from(format!(
                                            "{}: {label_name}",
                                            Self::rule_action_label(rule.action)
                                        ))
                                    } else {
                                        Self::rule_action_label(rule.action)
                                    }),
                            )
                            .child(
                                div()
                                    .id(("rule-del", idx))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(dp(26.))
                                    .h(dp(26.))
                                    .rounded(dp(6.))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .child(icon("trash", 13., t.text3))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.workspace.delete_rule(&delete_id);
                                        cx.notify();
                                    })),
                            )
                    }))
                    .into_any_element()
            })
            .into_any_element()
    }

    fn templates_tab_body(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let hover = t.hover;
        div()
            .id("templates-scroll")
            .flex_1()
            .overflow_y_scroll()
            .px(dp(20.))
            .py(dp(16.))
            .flex()
            .flex_col()
            .gap(dp(14.))
            // New template card
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(10.))
                    .p(dp(14.))
                    .rounded(dp(10.))
                    .bg(t.raised)
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .text_size(dp(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(t!("tpl-new-title")),
                    )
                    .child(
                        div()
                            .px(dp(10.))
                            .py(dp(6.))
                            .rounded(dp(7.))
                            .bg(t.surface)
                            .border_1()
                            .border_color(t.border)
                            .child(self.tpl_name_input.clone()),
                    )
                    .child(
                        div()
                            .px(dp(10.))
                            .py(dp(8.))
                            .rounded(dp(7.))
                            .bg(t.surface)
                            .border_1()
                            .border_color(t.border)
                            .child(self.tpl_body_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(dp(8.))
                            .child(
                                div()
                                    .id("tpl-import-clip")
                                    .flex()
                                    .items_center()
                                    .gap(dp(5.))
                                    .px(dp(10.))
                                    .py(dp(5.))
                                    .rounded(dp(7.))
                                    .bg(t.surface)
                                    .border_1()
                                    .border_color(t.border)
                                    .text_size(dp(12.))
                                    .text_color(t.text2)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .child(icon("clipboard-paste", 12.5, t.text3))
                                    .child(t!("tpl-import-clipboard"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.import_template_from_clipboard(cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("tpl-add-btn")
                                    .px(dp(12.))
                                    .py(dp(5.))
                                    .rounded(dp(7.))
                                    .bg(t.violet)
                                    .text_size(dp(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(gpui::white())
                                    .cursor_pointer()
                                    .child(t!("tpl-add-btn"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_new_template(cx);
                                    })),
                            ),
                    ),
            )
            // Templates list
            .child(if self.workspace.templates.is_empty() {
                div()
                    .py(dp(30.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(dp(6.))
                    .text_color(t.text3)
                    .child(icon("file-text", 24., t.text3))
                    .child(div().text_size(dp(12.5)).child(t!("tpl-empty")))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(8.))
                    .children(
                        self.workspace
                            .templates
                            .iter()
                            .enumerate()
                            .map(|(idx, tpl)| {
                                let delete_id = tpl.id.clone();
                                div()
                                    .id(("tpl-row", idx))
                                    .flex()
                                    .flex_col()
                                    .gap(dp(6.))
                                    .p(dp(14.))
                                    .rounded(dp(10.))
                                    .bg(t.raised)
                                    .border_1()
                                    .border_color(t.border)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(dp(8.))
                                            .child(icon("file-text", 14., t.violet))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .text_size(dp(13.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(t.text)
                                                    .child(tpl.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .id(("tpl-del", idx))
                                                    .flex_none()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .w(dp(26.))
                                                    .h(dp(26.))
                                                    .rounded(dp(6.))
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover))
                                                    .child(icon("trash", 13., t.text3))
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.workspace
                                                                .delete_template(&delete_id);
                                                            cx.notify();
                                                        },
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(dp(12.))
                                            .text_color(t.text2)
                                            .whitespace_normal()
                                            .child(tpl.body.clone()),
                                    )
                            }),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }

    /// Popover listing reusable templates above the composer footer bar.
    pub(super) fn template_picker_popover(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let hover = t.hover;
        div()
            .id("compose-tpl-popover")
            .flex()
            .flex_col()
            .w_full()
            .max_h(dp(180.))
            .overflow_y_scroll()
            .p(dp(6.))
            .gap(dp(2.))
            .rounded(dp(10.))
            .bg(t.raised)
            .border_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(dp(8.))
                    .py(dp(4.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(dp(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text3)
                            .child(t!("tpl-picker-title")),
                    )
                    .child(
                        div()
                            .id("compose-tpl-save")
                            .flex()
                            .items_center()
                            .gap(dp(3.))
                            .px(dp(6.))
                            .py(dp(2.))
                            .mr(dp(6.))
                            .rounded(dp(5.))
                            .cursor_pointer()
                            .text_size(dp(11.))
                            .text_color(t.violet)
                            .hover(move |s| s.bg(hover))
                            .child(icon("plus", 11., t.violet))
                            .child(t!("tpl-save-from-compose"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_composer_as_template(cx);
                            })),
                    )
                    .child(
                        div()
                            .id("compose-tpl-close")
                            .cursor_pointer()
                            .p(dp(2.))
                            .rounded(dp(4.))
                            .hover(move |s| s.bg(hover))
                            .child(icon("x", 12., t.text3))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.workspace.template_picker_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .when(self.workspace.templates.is_empty(), |d| {
                d.child(
                    div()
                        .px(dp(8.))
                        .py(dp(10.))
                        .text_size(dp(12.))
                        .text_color(t.text3)
                        .child(t!("tpl-empty")),
                )
            })
            .children(
                self.workspace
                    .templates
                    .iter()
                    .enumerate()
                    .map(|(idx, tpl)| {
                        let body = tpl.body.clone();
                        let preview = tpl
                            .body
                            .lines()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("")
                            .to_string();
                        div()
                            .id(("compose-tpl-item", idx))
                            .flex()
                            .flex_col()
                            .gap(dp(1.))
                            .px(dp(8.))
                            .py(dp(6.))
                            .rounded(dp(6.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(
                                div()
                                    .text_size(dp(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.text)
                                    .child(tpl.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(dp(11.))
                                    .text_color(t.text3)
                                    .child(preview),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.insert_template_into_composer(body.clone(), cx);
                            }))
                    }),
            )
            .into_any_element()
    }
}
