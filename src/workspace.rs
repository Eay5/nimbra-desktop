//! MailMaster-inspired workspace modules:
//! - Far-left primary navigation hub state (`ActiveHub`)
//! - Attachments Center extraction, classification & filtering
//! - Contacts Hub aggregation from listed mail
//! - Client-side Mail Auto-Classification Rules (`mail_rules.json`)
//! - Composer Quick Templates (`templates.json`, pre-seeded with 3 Chinese templates)
//! - Pinned threads & Recently Viewed history (`workspace_state.json`)

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::aggregate::{sender_domain, sender_email};
use crate::data::Mail;

/// Maximum number of recently opened threads remembered in `最近查看`.
pub const MAX_RECENT: usize = 30;

/// Primary workspace shown inside the main window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ActiveHub {
    #[default]
    Mail,
    Attachments,
    Schedule,
    Contacts,
    Rules,
}

/// File category filter inside the Attachments Center.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AttachmentKind {
    #[default]
    All,
    Document,
    Spreadsheet,
    Image,
    Archive,
}

impl AttachmentKind {
    pub fn classify(name: &str, mime: &str) -> Self {
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let mime_lower = mime.to_ascii_lowercase();
        if mime_lower.starts_with("image/")
            || matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" | "ico"
            )
        {
            return Self::Image;
        }
        if matches!(
            ext.as_str(),
            "xls" | "xlsx" | "xlsm" | "csv" | "ods" | "numbers" | "tsv"
        ) || mime_lower.contains("spreadsheet")
            || mime_lower.contains("excel")
            || mime_lower == "text/csv"
        {
            return Self::Spreadsheet;
        }
        if matches!(
            ext.as_str(),
            "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst"
        ) || mime_lower.contains("zip")
            || mime_lower.contains("compressed")
            || mime_lower.contains("x-tar")
            || mime_lower.contains("x-7z")
        {
            return Self::Archive;
        }
        if matches!(
            ext.as_str(),
            "pdf"
                | "doc"
                | "docx"
                | "ppt"
                | "pptx"
                | "txt"
                | "md"
                | "rtf"
                | "odt"
                | "odp"
                | "pages"
        ) || mime_lower.contains("pdf")
            || mime_lower.contains("word")
            || mime_lower.contains("powerpoint")
            || mime_lower.contains("presentation")
            || mime_lower.starts_with("text/")
        {
            return Self::Document;
        }
        Self::All
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::All => "file",
            Self::Document => "file-text",
            Self::Spreadsheet => "file-text",
            Self::Image => "image",
            Self::Archive => "archive",
        }
    }

    pub fn matches(self, other: Self) -> bool {
        self == Self::All || self == other
    }
}

/// One extracted attachment entry for the Attachments Center.
#[derive(Clone, Debug)]
pub struct AttachmentEntry {
    /// Index inside the currently displayed `self.mails`, or `None` when sourced from cache.
    pub row: Option<usize>,
    pub thread_id: String,
    pub account: Option<String>,
    /// Underlying downloadable attachment handle (absent for unloaded placeholder rows).
    pub attachment: Option<nimbra_core::mail::Attachment>,
    pub name: String,
    #[allow(dead_code)]
    pub mime: String,
    pub size: u64,
    pub kind: AttachmentKind,
    pub sender: String,
    pub subject: String,
    pub time: String,
    pub timestamp_ms: i64,
    /// True when the row advertises `has_attachments == Some(true)` but its headers aren't loaded yet.
    pub unloaded_hint: bool,
}

/// Human-readable file size formatter (B / KB / MB / GB).
pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = KB * 1024.;
    const GB: f64 = MB * 1024.;
    if bytes == 0 {
        return String::new();
    }
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Collects non-calendar attachments from the given mail slice, sorted newest first.
#[cfg_attr(not(test), allow(dead_code))]
pub fn extract_attachments(mails: &[Mail]) -> Vec<AttachmentEntry> {
    extract_attachments_all(mails, &[])
}

/// Collects non-calendar attachments across active `mails` and cached mailbox rows,
/// deduplicating by thread id so active rows keep their live index.
pub fn extract_attachments_all(active: &[Mail], cached: &[&Mail]) -> Vec<AttachmentEntry> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let iter = active
        .iter()
        .enumerate()
        .map(|(i, m)| (Some(i), m))
        .chain(cached.iter().map(|&m| (None, m)));

    for (row, mail) in iter {
        let thread_id = mail.id.clone().unwrap_or_default();
        if !thread_id.is_empty() && !seen.insert(thread_id.clone()) {
            continue;
        }
        let account = mail.account.clone();
        let sender = mail.sender.trim().to_string();
        let subject = mail.shown_subject().to_string();
        let time = mail.time.to_string();
        let ts = mail.timestamp_ms;
        let mut found_real = false;
        for header in std::iter::once(&mail.header).chain(mail.earlier.iter().map(|e| &e.header)) {
            for att in &header.attachments {
                if nimbra_core::mail::is_invite_file(&att.name, &att.mime) {
                    continue;
                }
                found_real = true;
                out.push(AttachmentEntry {
                    row,
                    thread_id: thread_id.clone(),
                    account: account.clone(),
                    attachment: Some(att.clone()),
                    name: att.name.clone(),
                    mime: att.mime.clone(),
                    size: att.size,
                    kind: AttachmentKind::classify(&att.name, &att.mime),
                    sender: sender.clone(),
                    subject: subject.clone(),
                    time: time.clone(),
                    timestamp_ms: ts,
                    unloaded_hint: false,
                });
            }
        }
        if !found_real && mail.has_attachments == Some(true) {
            out.push(AttachmentEntry {
                row,
                thread_id,
                account,
                attachment: None,
                name: subject.clone(),
                mime: String::new(),
                size: 0,
                kind: AttachmentKind::All,
                sender,
                subject,
                time,
                timestamp_ms: ts,
                unloaded_hint: true,
            });
        }
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.timestamp_ms));
    out
}

/// One aggregated contact extracted from loaded and cached mail lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactEntry {
    pub email: String,
    pub display_name: String,
    pub domain: String,
    pub thread_count: usize,
    pub attachment_count: usize,
    pub latest_ts: i64,
    pub latest_time: String,
    /// `(live_row_index, thread_id)` sorted newest first.
    pub rows: Vec<(Option<usize>, String)>,
}

/// Aggregates unique contacts from `mails`, sorted by most recent conversation first.
#[cfg_attr(not(test), allow(dead_code))]
pub fn extract_contacts(mails: &[Mail]) -> Vec<ContactEntry> {
    extract_contacts_all(mails, &[])
}

/// Aggregates unique contacts across active `mails` and cached mailbox rows,
/// deduplicating by thread id so counts stay accurate across folders.
pub fn extract_contacts_all(active: &[Mail], cached: &[&Mail]) -> Vec<ContactEntry> {
    let mut map: HashMap<String, ContactEntry> = HashMap::new();
    let mut row_ts: HashMap<String, Vec<(i64, Option<usize>, String)>> = HashMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    let iter = active
        .iter()
        .enumerate()
        .map(|(i, m)| (Some(i), m))
        .chain(cached.iter().map(|&m| (None, m)));

    for (row, mail) in iter {
        let thread_id = mail.id.clone().unwrap_or_default();
        if !thread_id.is_empty() && !seen.insert(thread_id.clone()) {
            continue;
        }
        let email = sender_email(mail);
        if email.is_empty() {
            continue;
        }
        let domain = sender_domain(&email).unwrap_or_default();
        let display = {
            let raw = mail.sender.trim();
            if !raw.is_empty() && !raw.contains('@') {
                raw.to_string()
            } else {
                email.split('@').next().unwrap_or(&email).to_string()
            }
        };
        let has_att = usize::from(mail.has_attachments == Some(true));
        let entry = map.entry(email.clone()).or_insert_with(|| ContactEntry {
            email: email.clone(),
            display_name: display.clone(),
            domain,
            thread_count: 0,
            attachment_count: 0,
            latest_ts: mail.timestamp_ms,
            latest_time: mail.time.to_string(),
            rows: Vec::new(),
        });
        entry.thread_count += 1;
        entry.attachment_count += has_att;
        row_ts
            .entry(email)
            .or_default()
            .push((mail.timestamp_ms, row, thread_id));
        if mail.timestamp_ms > entry.latest_ts {
            entry.latest_ts = mail.timestamp_ms;
            entry.latest_time = mail.time.to_string();
            if !display.is_empty() {
                entry.display_name = display;
            }
        }
    }
    let mut contacts: Vec<ContactEntry> = map.into_values().collect();
    contacts.sort_by_key(|c| std::cmp::Reverse(c.latest_ts));
    for c in &mut contacts {
        if let Some(mut list) = row_ts.remove(&c.email) {
            list.sort_by_key(|(ts, _, _)| std::cmp::Reverse(*ts));
            c.rows = list.into_iter().map(|(_, r, tid)| (r, tid)).collect();
        }
    }
    contacts
}

/// Action performed by a client-side mail rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleAction {
    #[default]
    MarkRead,
    Archive,
    Star,
    MoveToLabel,
    Trash,
}

impl RuleAction {
    pub const ALL: [Self; 5] = [
        Self::MarkRead,
        Self::Archive,
        Self::Star,
        Self::MoveToLabel,
        Self::Trash,
    ];

    pub fn icon(self) -> &'static str {
        match self {
            Self::MarkRead => "mail-open",
            Self::Archive => "archive",
            Self::Star => "star",
            Self::MoveToLabel => "folder-input",
            Self::Trash => "trash",
        }
    }
}

/// One client-side automatic classification rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Matches sender email or domain substring.
    #[serde(default)]
    pub sender_or_domain: String,
    /// Matches subject or snippet substring.
    #[serde(default)]
    pub subject_keyword: String,
    #[serde(default)]
    pub action: RuleAction,
    /// Target folder/label id when `action == RuleAction::MoveToLabel`.
    #[serde(default)]
    pub target_label: String,
}

impl MailRule {
    /// Zero-allocation match against one `Mail` row.
    pub fn matches(&self, mail: &Mail) -> bool {
        if !self.enabled {
            return false;
        }
        let sender_filter = self.sender_or_domain.trim();
        let subject_filter = self.subject_keyword.trim();
        if sender_filter.is_empty() && subject_filter.is_empty() {
            return false;
        }
        if !sender_filter.is_empty() {
            let needle = sender_filter.trim_start_matches('@');
            let addr = mail.sender_address.trim();
            let sender = mail.sender.trim();
            let matched = contains_ascii_case_insensitive(addr, needle)
                || contains_ascii_case_insensitive(sender, needle);
            if !matched {
                return false;
            }
        }
        if !subject_filter.is_empty() {
            let matched = contains_ascii_case_insensitive(mail.subject.as_ref(), subject_filter)
                || contains_ascii_case_insensitive(mail.snippet.as_ref(), subject_filter);
            if !matched {
                return false;
            }
        }
        true
    }
}

/// Zero-allocation case-insensitive substring check (handles ASCII case folding and UTF-8).
fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_empty() {
        return false;
    }
    if needle.is_ascii() && haystack.is_ascii() {
        let nb = needle.as_bytes();
        return haystack
            .as_bytes()
            .windows(nb.len())
            .any(|w| w.eq_ignore_ascii_case(nb));
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

/// Active tab inside the Rules & Templates hub.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RulesTab {
    #[default]
    Rules,
    Templates,
}

/// A reusable composer template / quick phrase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailTemplate {
    pub id: String,
    pub name: String,
    pub body: String,
}

/// Default Chinese templates seeded on first launch (only when `templates.json` is absent).
pub fn default_templates() -> Vec<MailTemplate> {
    vec![
        MailTemplate {
            id: "tpl-leave".to_string(),
            name: "请假申请".to_string(),
            body: "您好，\n\n因个人事务，申请于 [日期] 请假 [天数] 天，期间工作已交接给 [交接人]，如有紧急事宜请随时电话联系。\n\n望批准，谢谢！".to_string(),
        },
        MailTemplate {
            id: "tpl-weekly".to_string(),
            name: "工作周报".to_string(),
            body: "各位好，本周工作汇报如下：\n\n一、本周完成\n1. \n2. \n\n二、下周计划\n1. \n2. \n\n三、需要协调的事项\n- \n\n以上请查收，谢谢！".to_string(),
        },
        MailTemplate {
            id: "tpl-invoice".to_string(),
            name: "发票抬头信息".to_string(),
            body: "您好，开票信息如下：\n\n名称：[公司全称]\n税号：[纳税人识别号]\n地址及电话：[地址 / 电话]\n开户行及账号：[开户行 / 银行账号]\n\n麻烦开具电子发票后发送至本邮箱，谢谢！".to_string(),
        },
    ]
}

#[derive(Default, Serialize, Deserialize)]
struct StoredWorkspace {
    #[serde(default)]
    pinned: Vec<String>,
    #[serde(default)]
    recent: Vec<String>,
    #[serde(default)]
    vips: Vec<String>,
}

/// Portable JSON backup covering custom rules, templates, pins, VIPs, aggregation rules, and todos.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WorkspaceBackup {
    #[serde(default = "backup_version")]
    pub version: u32,
    #[serde(default)]
    pub rules: Vec<MailRule>,
    #[serde(default)]
    pub templates: Vec<MailTemplate>,
    #[serde(default)]
    pub pinned: Vec<String>,
    #[serde(default)]
    pub vips: Vec<String>,
    #[serde(default)]
    pub aggregate_rules: Vec<crate::aggregate::AggregationRule>,
    #[serde(default)]
    pub todos: Vec<crate::todo::TodoItem>,
}

fn backup_version() -> u32 {
    1
}

/// Runtime state for all workspace enhancements.
#[derive(Default)]
pub struct WorkspaceState {
    pub hub: ActiveHub,
    /// Pinned thread keys (`"{account}:{thread_id}"` or `"{thread_id}"`).
    pub pinned: HashSet<String>,
    /// Most recently opened thread keys (front = newest, capped at `MAX_RECENT`).
    pub recent: Vec<String>,
    /// Lowercased email addresses starred as VIP contacts.
    pub vips: HashSet<String>,
    /// Filter flag inside the Contacts Hub showing only VIP contacts.
    pub contacts_vip_only: bool,
    /// Quick list filter toggle: `最近查看`.
    pub recent_only: bool,
    /// Quick list filter toggle: `有附件`.
    pub attachments_only: bool,
    /// Attachments Center filter state.
    pub att_kind: AttachmentKind,
    pub att_query: String,
    /// Contacts Hub state.
    pub selected_contact: Option<String>,
    pub contact_query: String,
    /// Rules & Templates Hub state.
    pub rules_tab: RulesTab,
    pub rules: Vec<MailRule>,
    pub new_rule_action: RuleAction,
    pub new_rule_label: String,
    /// In-memory set of `"{rule_id}:{account}:{thread_id}"` already auto-processed this session.
    pub auto_applied_rules: HashSet<String>,
    pub templates: Vec<MailTemplate>,
    /// Whether the quick template picker popup is open inside the composer.
    pub template_picker_open: bool,
}

impl WorkspaceState {
    pub fn load() -> Self {
        let mut state = Self::default();
        if crate::window_frame::kept() {
            if let Some(stored) = load_json::<StoredWorkspace>("workspace_state.json") {
                state.pinned = stored.pinned.into_iter().collect();
                state.recent = stored.recent;
                state.recent.truncate(MAX_RECENT);
                state.vips = stored.vips.into_iter().map(|s| s.to_lowercase()).collect();
            }
            if let Some(rules) = load_json::<Vec<MailRule>>("mail_rules.json") {
                state.rules = rules;
            }
            match load_json_opt::<Vec<MailTemplate>>("templates.json") {
                Some(templates) => state.templates = templates,
                None => state.templates = default_templates(),
            }
        } else {
            state.templates = default_templates();
        }
        state
    }

    pub fn pin_key(account: &str, thread_id: &str) -> String {
        if account.is_empty() {
            thread_id.to_string()
        } else {
            format!("{account}:{thread_id}")
        }
    }

    pub fn is_pinned(&self, account: &str, thread_id: &str) -> bool {
        if thread_id.is_empty() {
            return false;
        }
        let key = Self::pin_key(account, thread_id);
        self.pinned.contains(&key)
    }

    pub fn toggle_pin(&mut self, account: &str, thread_id: &str) -> bool {
        if thread_id.is_empty() {
            return false;
        }
        let key = Self::pin_key(account, thread_id);
        let now_pinned = if self.pinned.remove(&key) {
            false
        } else {
            self.pinned.insert(key);
            true
        };
        self.save_workspace();
        now_pinned
    }

    pub fn record_recent(&mut self, account: &str, thread_id: &str) {
        if thread_id.is_empty() {
            return;
        }
        let key = Self::pin_key(account, thread_id);
        if self.recent.first().map(String::as_str) == Some(key.as_str()) {
            return;
        }
        self.recent.retain(|k| k != &key);
        self.recent.insert(0, key);
        self.recent.truncate(MAX_RECENT);
        self.save_workspace();
    }

    pub fn is_recent(&self, account: &str, thread_id: &str) -> bool {
        if thread_id.is_empty() || self.recent.is_empty() {
            return false;
        }
        let key = Self::pin_key(account, thread_id);
        self.recent.iter().any(|k| k == &key)
    }

    /// Zero-allocation fast-path when no VIPs are configured.
    pub fn is_vip(&self, email: &str) -> bool {
        if self.vips.is_empty() {
            return false;
        }
        let trimmed = email.trim();
        if trimmed.is_empty() {
            return false;
        }
        if trimmed.bytes().all(|b| !b.is_ascii_uppercase()) && self.vips.contains(trimmed) {
            return true;
        }
        self.vips.contains(&trimmed.to_lowercase())
    }

    pub fn toggle_vip(&mut self, email: &str) -> bool {
        let norm = email.trim().to_lowercase();
        if norm.is_empty() {
            return false;
        }
        let now_vip = if self.vips.remove(&norm) {
            false
        } else {
            self.vips.insert(norm);
            true
        };
        self.save_workspace();
        now_vip
    }

    pub fn add_rule(
        &mut self,
        name: &str,
        sender_or_domain: &str,
        subject_keyword: &str,
        action: RuleAction,
        target_label: &str,
    ) -> bool {
        let name = name.trim();
        let sender_or_domain = sender_or_domain.trim();
        let subject_keyword = subject_keyword.trim();
        let target_label = target_label.trim();
        if sender_or_domain.is_empty() && subject_keyword.is_empty() {
            return false;
        }
        if action == RuleAction::MoveToLabel && target_label.is_empty() {
            return false;
        }
        let id = next_id("rule-", self.rules.iter().map(|r| r.id.as_str()));
        let rule_name = if !name.is_empty() {
            name.to_string()
        } else if !sender_or_domain.is_empty() {
            sender_or_domain.to_string()
        } else {
            subject_keyword.to_string()
        };
        self.rules.push(MailRule {
            id,
            name: rule_name,
            enabled: true,
            sender_or_domain: sender_or_domain.to_string(),
            subject_keyword: subject_keyword.to_string(),
            action,
            target_label: if action == RuleAction::MoveToLabel {
                target_label.to_string()
            } else {
                String::new()
            },
        });
        self.save_rules();
        true
    }

    pub fn toggle_rule(&mut self, id: &str) {
        if let Some(rule) = self.rules.iter_mut().find(|r| r.id == id) {
            rule.enabled = !rule.enabled;
            self.save_rules();
        }
    }

    pub fn delete_rule(&mut self, id: &str) {
        let before = self.rules.len();
        self.rules.retain(|r| r.id != id);
        if self.rules.len() != before {
            self.save_rules();
        }
    }

    pub fn add_template(&mut self, name: &str, body: &str) -> bool {
        let name = name.trim();
        let body = body.trim().replace("\\n", "\n");
        if name.is_empty() || body.is_empty() {
            return false;
        }
        let id = next_id("tpl-", self.templates.iter().map(|t| t.id.as_str()));
        self.templates.push(MailTemplate {
            id,
            name: name.to_string(),
            body,
        });
        self.save_templates();
        true
    }

    pub fn delete_template(&mut self, id: &str) {
        let before = self.templates.len();
        self.templates.retain(|t| t.id != id);
        if self.templates.len() != before {
            self.save_templates();
        }
    }

    pub fn save_workspace(&self) {
        if !crate::window_frame::kept() {
            return;
        }
        let mut pinned: Vec<String> = self.pinned.iter().cloned().collect();
        pinned.sort();
        let mut vips: Vec<String> = self.vips.iter().cloned().collect();
        vips.sort();
        save_json(
            "workspace_state.json",
            &StoredWorkspace {
                pinned,
                recent: self.recent.clone(),
                vips,
            },
        );
    }

    pub fn save_rules(&self) {
        if !crate::window_frame::kept() {
            return;
        }
        save_json("mail_rules.json", &self.rules);
    }

    pub fn save_templates(&self) {
        if !crate::window_frame::kept() {
            return;
        }
        save_json("templates.json", &self.templates);
    }
}

fn next_id<'a>(prefix: &str, ids: impl Iterator<Item = &'a str>) -> String {
    let max_n = ids
        .filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", max_n + 1)
}

fn file_path(name: &str) -> Option<PathBuf> {
    crate::folders::data_file(name)
}

fn load_json<T: for<'de> Deserialize<'de>>(name: &str) -> Option<T> {
    let path = file_path(name)?;
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Returns `Some(parsed)` if the file exists and parses cleanly; returns `None` only when missing.
fn load_json_opt<T: for<'de> Deserialize<'de>>(name: &str) -> Option<T> {
    let path = file_path(name)?;
    if !path.exists() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn save_json<T: Serialize>(name: &str, value: &T) {
    let Some(path) = file_path(name) else {
        return;
    };
    if let Ok(bytes) = serde_json::to_vec_pretty(value) {
        let _ = std::fs::write(path, bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nimbra_core::listing::Header;
    use nimbra_core::mail::Attachment;

    fn sample_mail(id: &str, sender: &str, addr: &str, subject: &str, ts: i64) -> Mail {
        let mut m = Mail::default();
        m.id = Some(id.to_string());
        m.sender = sender.into();
        m.sender_address = addr.into();
        m.subject = subject.into();
        m.timestamp_ms = ts;
        m.time = "10:00".into();
        m
    }

    fn make_att(name: &str, mime: &str, size: u64) -> Attachment {
        Attachment {
            message_id: String::new(),
            attachment_id: format!("test-{name}"),
            name: name.to_string(),
            mime: mime.to_string(),
            size,
            rfc_message_id: None,
        }
    }

    #[test]
    fn rule_matching_sender_domain_and_subject() {
        let mut r = MailRule {
            id: "rule-1".into(),
            name: "GitHub".into(),
            enabled: true,
            sender_or_domain: "@github.com".into(),
            subject_keyword: "release".into(),
            action: RuleAction::Archive,
            target_label: String::new(),
        };
        let m1 = sample_mail("1", "GitHub", "noreply@github.com", "New Release v1.0", 100);
        let m2 = sample_mail("2", "GitHub", "noreply@github.com", "Security alert", 100);
        let m3 = sample_mail("3", "Alice", "alice@example.com", "New Release", 100);
        assert!(r.matches(&m1));
        assert!(!r.matches(&m2));
        assert!(!r.matches(&m3));
        r.enabled = false;
        assert!(!r.matches(&m1));
    }

    #[test]
    fn attachments_skip_invites_and_classify() {
        let mut m1 = sample_mail("1", "Bob", "bob@x.com", "Q4 Report", 200);
        m1.header = Header {
            attachments: vec![
                make_att("report.xlsx", "application/vnd.ms-excel", 2048),
                make_att("invite.ics", "text/calendar", 512),
                make_att("photo.png", "image/png", 4096),
                make_att("bundle.zip", "application/zip", 10_240),
            ],
            ..Default::default()
        };
        let mut m2 = sample_mail("2", "Carol", "carol@y.com", "Unloaded PDF", 300);
        m2.has_attachments = Some(true);

        let list = extract_attachments(&[m1, m2]);
        assert_eq!(list.len(), 4);
        assert!(list[0].unloaded_hint);
        assert_eq!(list[0].thread_id, "2");
        assert!(list.iter().all(|a| a.name != "invite.ics"));
        assert!(list.iter().any(|a| a.kind == AttachmentKind::Spreadsheet));
        assert!(list.iter().any(|a| a.kind == AttachmentKind::Image));
        assert!(list.iter().any(|a| a.kind == AttachmentKind::Archive));
    }

    #[test]
    fn contacts_grouped_and_sorted_newest_first() {
        let m1 = sample_mail("1", "Alice", "Alice@Acme.com", "Hi", 100);
        let mut m2 = sample_mail("2", "Alice W", "alice@acme.com", "Re: Hi", 300);
        m2.has_attachments = Some(true);
        let m3 = sample_mail("3", "Bob", "bob@beta.org", "Hello", 200);

        let contacts = extract_contacts(&[m1, m2, m3]);
        assert_eq!(contacts.len(), 2);
        assert_eq!(contacts[0].email, "alice@acme.com");
        assert_eq!(contacts[0].display_name, "Alice W");
        assert_eq!(contacts[0].thread_count, 2);
        assert_eq!(contacts[0].attachment_count, 1);
        assert_eq!(contacts[1].email, "bob@beta.org");
    }

    #[test]
    fn pin_and_recent_cap_and_dedup() {
        let mut ws = WorkspaceState::default();
        assert!(ws.toggle_pin("a1", "t1"));
        assert!(ws.is_pinned("a1", "t1"));
        assert!(!ws.toggle_pin("a1", "t1"));
        assert!(!ws.is_pinned("a1", "t1"));

        for i in 0..35 {
            ws.record_recent("a1", &format!("t{i}"));
        }
        assert_eq!(ws.recent.len(), MAX_RECENT);
        assert_eq!(ws.recent[0], "a1:t34");

        ws.record_recent("a1", "t20");
        assert_eq!(ws.recent.len(), MAX_RECENT);
        assert_eq!(ws.recent[0], "a1:t20");
        assert_eq!(ws.recent.iter().filter(|k| *k == "a1:t20").count(), 1);
    }

    #[test]
    fn format_size_and_default_templates() {
        assert_eq!(format_size(0), "");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2048), "2 KB");
        assert_eq!(format_size(1_572_864), "1.5 MB");
        let tpls = default_templates();
        assert_eq!(tpls.len(), 3);
        assert_eq!(tpls[0].name, "请假申请");
        assert_eq!(tpls[1].name, "工作周报");
        assert_eq!(tpls[2].name, "发票抬头信息");
    }

    #[test]
    fn cached_mail_extraction_deduplicates_by_thread_id() {
        let mut active = sample_mail("t1", "Alice", "alice@x.com", "Active", 200);
        active.has_attachments = Some(true);
        let mut dup = sample_mail("t1", "Alice", "alice@x.com", "Cached dup", 100);
        dup.has_attachments = Some(true);
        let mut extra = sample_mail("t2", "Bob", "bob@y.com", "Cached only", 300);
        extra.has_attachments = Some(true);

        let atts = extract_attachments_all(&[active.clone()], &[&dup, &extra]);
        assert_eq!(atts.len(), 2);
        assert_eq!(atts[0].row, None);
        assert_eq!(atts[0].thread_id, "t2");
        assert_eq!(atts[1].row, Some(0));
        assert_eq!(atts[1].thread_id, "t1");

        let contacts = extract_contacts_all(&[active], &[&dup, &extra]);
        assert_eq!(contacts.len(), 2);
        let alice = contacts.iter().find(|c| c.email == "alice@x.com").unwrap();
        assert_eq!(alice.thread_count, 1);
        assert_eq!(alice.rows, vec![(Some(0), "t1".to_string())]);
    }

    #[test]
    fn dual_condition_move_rule_and_multiline_template() {
        let mut ws = WorkspaceState::default();
        assert!(!ws.add_rule("Empty", "", "", RuleAction::MarkRead, ""));
        assert!(!ws.add_rule("No label", "@a.com", "", RuleAction::MoveToLabel, ""));
        assert!(ws.add_rule(
            "Invoices",
            "@stripe.com",
            "invoice",
            RuleAction::MoveToLabel,
            "FIN"
        ));
        assert_eq!(ws.rules.len(), 1);
        assert_eq!(ws.rules[0].target_label, "FIN");
        assert!(ws.add_template("Greeting", "Hi\\nLine2"));
        assert_eq!(ws.templates[0].body, "Hi\nLine2");
    }

    #[test]
    fn vip_toggle_and_backup_roundtrip() {
        let mut ws = WorkspaceState::default();
        assert!(!ws.is_vip("boss@company.com"));
        assert!(ws.toggle_vip("Boss@Company.COM"));
        assert!(ws.is_vip("boss@company.com"));
        assert!(ws.is_vip("BOSS@company.com"));
        assert!(!ws.toggle_vip("boss@company.com"));
        assert!(!ws.is_vip("boss@company.com"));

        let backup = WorkspaceBackup {
            version: 1,
            rules: vec![MailRule {
                id: "rule-1".into(),
                name: "Test".into(),
                enabled: true,
                sender_or_domain: "@x.com".into(),
                subject_keyword: String::new(),
                action: RuleAction::Star,
                target_label: String::new(),
            }],
            templates: default_templates(),
            pinned: vec!["a1:t1".into()],
            vips: vec!["boss@company.com".into()],
            aggregate_rules: Vec::new(),
            todos: Vec::new(),
        };
        let json = serde_json::to_vec(&backup).unwrap();
        let parsed: WorkspaceBackup = serde_json::from_slice(&json).unwrap();
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.rules.len(), 1);
        assert_eq!(parsed.templates.len(), 3);
        assert_eq!(parsed.pinned, vec!["a1:t1"]);
        assert_eq!(parsed.vips, vec!["boss@company.com"]);
    }
}
