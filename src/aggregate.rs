//! Mail aggregation rules, inline cluster folding, and the top filter/aggregation panel.
//!
//! Rules are stored locally in `aggregations.json` in the app's data folder.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use gpui::SharedString;
use serde::{Deserialize, Serialize};

use crate::data::Mail;
use crate::when::Age;

/// A saved aggregation rule that folds matching threads into a single inline cluster row
/// in inbox-like views (Way A: inline folding in the mail list).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AggregationRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Lowercased exact sender email addresses.
    pub senders: Vec<String>,
    /// Lowercased sender domains without leading `@` (e.g. `github.com`).
    pub domains: Vec<String>,
    /// Case-insensitive subject keywords.
    pub keywords: Vec<String>,
    pub unread_only: bool,
    pub has_attachment: bool,
}

impl Default for AggregationRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            enabled: true,
            senders: Vec::new(),
            domains: Vec::new(),
            keywords: Vec::new(),
            unread_only: false,
            has_attachment: false,
        }
    }
}

impl AggregationRule {
    /// True when the rule has no matching criteria at all.
    pub fn is_empty(&self) -> bool {
        self.senders.is_empty()
            && self.domains.is_empty()
            && self.keywords.is_empty()
            && !self.unread_only
            && !self.has_attachment
    }

    /// Whether `mail` matches this rule.
    pub fn matches(&self, mail: &Mail) -> bool {
        if self.is_empty() {
            return false;
        }
        matches_criteria(
            mail,
            &self.senders,
            &self.domains,
            &self.keywords,
            self.unread_only,
            self.has_attachment,
        )
    }

    /// Short human-readable summary of the rule's conditions.
    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for d in self.domains.iter().take(2) {
            parts.push(format!("@{d}"));
        }
        if self.domains.len() > 2 {
            parts.push(format!("+{} domains", self.domains.len() - 2));
        }
        for s in self.senders.iter().take(2) {
            parts.push(s.clone());
        }
        if self.senders.len() > 2 {
            parts.push(format!("+{} senders", self.senders.len() - 2));
        }
        for k in self.keywords.iter().take(2) {
            parts.push(format!("\"{k}\""));
        }
        if self.keywords.len() > 2 {
            parts.push(format!("+{}", self.keywords.len() - 2));
        }
        if self.unread_only {
            parts.push("is:unread".to_string());
        }
        if self.has_attachment {
            parts.push("has:attachment".to_string());
        }
        parts.join(" · ")
    }
}

/// Active tab inside the top aggregation/filter panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FacetTab {
    #[default]
    Senders,
    Domains,
    Keywords,
    Rules,
}

/// Transient multi-select filter state in the top aggregation panel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterDraft {
    pub open: bool,
    pub tab: FacetTab,
    pub senders: Vec<String>,
    pub domains: Vec<String>,
    pub keywords: Vec<String>,
    pub unread_only: bool,
    pub has_attachment: bool,
}

impl FilterDraft {
    pub fn is_active(&self) -> bool {
        !self.senders.is_empty()
            || !self.domains.is_empty()
            || !self.keywords.is_empty()
            || self.unread_only
            || self.has_attachment
    }

    pub fn active_count(&self) -> usize {
        self.senders.len()
            + self.domains.len()
            + self.keywords.len()
            + usize::from(self.unread_only)
            + usize::from(self.has_attachment)
    }

    pub fn matches(&self, mail: &Mail) -> bool {
        if !self.is_active() {
            return true;
        }
        matches_criteria(
            mail,
            &self.senders,
            &self.domains,
            &self.keywords,
            self.unread_only,
            self.has_attachment,
        )
    }

    pub fn toggle_sender(&mut self, email: &str) {
        let key = normalize_email(email);
        if key.is_empty() {
            return;
        }
        toggle_vec(&mut self.senders, key);
    }

    pub fn toggle_domain(&mut self, domain: &str) {
        let key = normalize_domain(domain);
        if key.is_empty() {
            return;
        }
        toggle_vec(&mut self.domains, key);
    }

    pub fn toggle_keyword(&mut self, keyword: &str) {
        let key = keyword.trim().to_lowercase();
        if key.is_empty() {
            return;
        }
        toggle_vec(&mut self.keywords, key);
    }

    pub fn clear(&mut self) {
        self.senders.clear();
        self.domains.clear();
        self.keywords.clear();
        self.unread_only = false;
        self.has_attachment = false;
    }

    /// Converts the current active draft into a saved `AggregationRule`.
    pub fn to_rule(&self, id: String, fallback_name: &str) -> Option<AggregationRule> {
        if !self.is_active() {
            return None;
        }
        let name = self.suggested_name(fallback_name);
        Some(AggregationRule {
            id,
            name,
            enabled: true,
            senders: self.senders.clone(),
            domains: self.domains.clone(),
            keywords: self.keywords.clone(),
            unread_only: self.unread_only,
            has_attachment: self.has_attachment,
        })
    }

    fn suggested_name(&self, fallback: &str) -> String {
        if let Some(d) = self.domains.first() {
            if self.domains.len() == 1 && self.senders.is_empty() && self.keywords.is_empty() {
                return format!("@{d}");
            }
            return format!("@{d} +");
        }
        if let Some(s) = self.senders.first() {
            let local = s.split('@').next().unwrap_or(s);
            if self.senders.len() == 1 && self.keywords.is_empty() {
                return local.to_string();
            }
            return format!("{local} +");
        }
        if let Some(k) = self.keywords.first() {
            return k.clone();
        }
        fallback.to_string()
    }
}

/// Cached facet extraction key + result so opening the panel on a 10,000-thread mailbox
/// computes facets once instead of re-scanning on every mouse-hover frame.
#[derive(Clone, Debug)]
struct CachedFacets {
    key: (usize, usize, i64, i64),
    facets: Facets,
}

/// How the inbox folds emails into inline clusters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupMode {
    /// Only fold emails matching user-saved custom rules.
    #[default]
    Custom,
    /// Fold custom rules AND automatically fold any sender with 2+ emails.
    AutoSender,
    /// Fold custom rules AND automatically fold any sender domain with 2+ emails.
    AutoDomain,
}

/// Persisted format for `aggregations.json` (backward-compatible with bare `Vec<AggregationRule>`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredAggregate {
    mode: GroupMode,
    rules: Vec<AggregationRule>,
}

/// Top-level aggregation state held on `Nimbra`.
#[derive(Clone, Debug, Default)]
pub struct AggregateState {
    pub mode: GroupMode,
    pub rules: Vec<AggregationRule>,
    pub draft: FilterDraft,
    /// Rule IDs currently expanded inline (legacy fallback).
    pub expanded: HashSet<String>,
    /// Currently entered cluster subview (`rule_id`), like NetEase MailMaster's group view.
    pub active_cluster: Option<String>,
    facets_cache: RefCell<Option<CachedFacets>>,
}

impl AggregateState {
    pub fn load() -> Self {
        let stored = load_stored();
        Self {
            mode: stored.mode,
            rules: stored.rules,
            draft: FilterDraft::default(),
            expanded: HashSet::new(),
            active_cluster: None,
            facets_cache: RefCell::new(None),
        }
    }

    pub fn should_fold(&self) -> bool {
        self.mode != GroupMode::Custom || self.enabled_rules_count() > 0
    }

    pub fn set_mode(&mut self, mode: GroupMode) {
        self.mode = mode;
        self.active_cluster = None;
        self.save_rules();
    }

    pub fn save_rules(&self) {
        save_stored(&StoredAggregate {
            mode: self.mode,
            rules: self.rules.clone(),
        });
    }

    pub fn open_cluster(&mut self, rule_id: String) {
        self.active_cluster = Some(rule_id);
    }

    pub fn close_cluster(&mut self) {
        self.active_cluster = None;
    }

    pub fn quick_add_sender(&mut self, email: &str, display_name: &str) {
        let norm = normalize_email(email);
        if norm.is_empty() {
            return;
        }
        if let Some(existing) = self
            .rules
            .iter_mut()
            .find(|r| r.senders.len() == 1 && r.senders[0] == norm && r.domains.is_empty())
        {
            existing.enabled = true;
            save_stored(&StoredAggregate {
                mode: self.mode,
                rules: self.rules.clone(),
            });
            return;
        }
        let name = if display_name.trim().is_empty() {
            norm.split('@').next().unwrap_or(&norm).to_string()
        } else {
            display_name.trim().to_string()
        };
        let id = next_rule_id(&self.rules);
        self.rules.push(AggregationRule {
            id,
            name,
            enabled: true,
            senders: vec![norm],
            ..Default::default()
        });
        save_stored(&StoredAggregate {
            mode: self.mode,
            rules: self.rules.clone(),
        });
    }

    pub fn quick_add_domain(&mut self, domain: &str) {
        let norm = normalize_domain(domain);
        if norm.is_empty() {
            return;
        }
        if let Some(existing) = self
            .rules
            .iter_mut()
            .find(|r| r.domains.len() == 1 && r.domains[0] == norm && r.senders.is_empty())
        {
            existing.enabled = true;
            save_stored(&StoredAggregate {
                mode: self.mode,
                rules: self.rules.clone(),
            });
            return;
        }
        let id = next_rule_id(&self.rules);
        self.rules.push(AggregationRule {
            id,
            name: format!("@{norm}"),
            enabled: true,
            domains: vec![norm],
            ..Default::default()
        });
        save_stored(&StoredAggregate {
            mode: self.mode,
            rules: self.rules.clone(),
        });
    }

    /// Returns cached facets for `(mails, indices)`, recomputing only when the mailbox
    /// listing actually changes.
    pub fn facets_for(&self, mails: &[Mail], indices: &[usize]) -> Facets {
        let first_ts = indices
            .first()
            .and_then(|&i| mails.get(i))
            .map_or(0, |m| m.timestamp_ms);
        let last_ts = indices
            .last()
            .and_then(|&i| mails.get(i))
            .map_or(0, |m| m.timestamp_ms);
        let key = (mails.len(), indices.len(), first_ts, last_ts);
        if let Some(cached) = self.facets_cache.borrow().as_ref()
            && cached.key == key
        {
            return cached.facets.clone();
        }
        let facets = extract_facets(mails, indices);
        *self.facets_cache.borrow_mut() = Some(CachedFacets {
            key,
            facets: facets.clone(),
        });
        facets
    }

    pub fn enabled_rules_count(&self) -> usize {
        self.rules
            .iter()
            .filter(|r| r.enabled && !r.is_empty())
            .count()
    }

    pub fn is_expanded(&self, rule_id: &str) -> bool {
        self.expanded.contains(rule_id)
    }

    pub fn save_draft_as_rule(&mut self, fallback_name: &str) -> bool {
        let id = next_rule_id(&self.rules);
        let Some(rule) = self.draft.to_rule(id, fallback_name) else {
            return false;
        };
        self.rules.push(rule);
        self.draft.clear();
        self.draft.tab = FacetTab::Rules;
        save_stored(&StoredAggregate {
            mode: self.mode,
            rules: self.rules.clone(),
        });
        true
    }

    pub fn toggle_rule_enabled(&mut self, rule_id: &str) {
        if let Some(rule) = self.rules.iter_mut().find(|r| r.id == rule_id) {
            rule.enabled = !rule.enabled;
            save_stored(&StoredAggregate {
                mode: self.mode,
                rules: self.rules.clone(),
            });
        }
    }

    pub fn remove_rule(&mut self, rule_id: &str) {
        let before = self.rules.len();
        self.rules.retain(|r| r.id != rule_id);
        self.expanded.remove(rule_id);
        if self.active_cluster.as_deref() == Some(rule_id) {
            self.active_cluster = None;
        }
        if self.rules.len() != before {
            save_stored(&StoredAggregate {
                mode: self.mode,
                rules: self.rules.clone(),
            });
        }
    }
}

/// One selectable option in the top filter panel (sender, domain, or extracted keyword).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FacetItem {
    pub key: String,
    pub label: String,
    pub detail: Option<String>,
    pub total: usize,
    pub unread: usize,
}

/// Extracted facets from the current mailbox's threads.
#[derive(Clone, Debug, Default)]
pub struct Facets {
    pub senders: Vec<FacetItem>,
    pub domains: Vec<FacetItem>,
    pub keywords: Vec<FacetItem>,
}

/// A folded inline cluster of threads matching one enabled rule or auto-group bucket.
#[derive(Clone, Debug)]
pub struct Cluster {
    pub rule_id: String,
    pub name: SharedString,
    pub is_custom: bool,
    pub rows: Vec<usize>,
    pub unread: usize,
    pub latest_ts: i64,
    pub latest_age: Age,
    pub latest_time: SharedString,
    pub latest_sender: SharedString,
    pub latest_subject: SharedString,
}

/// Result of partitioning visible rows into inline clusters and ungrouped rows.
#[derive(Clone, Debug, Default)]
pub struct ClusteredRows {
    pub clusters: Vec<Cluster>,
    pub ungrouped: Vec<usize>,
}

/// Extracts the normalized email address of a mail row's sender.
pub fn sender_email(mail: &Mail) -> String {
    let raw = mail.sender_address.trim();
    if !raw.is_empty() {
        return normalize_email(raw);
    }
    let sender = mail.sender.trim();
    if sender.contains('@') {
        return normalize_email(sender);
    }
    String::new()
}

/// Extracts the normalized lowercase domain from an email address (without `@`).
pub fn sender_domain(email: &str) -> Option<String> {
    let norm = normalize_email(email);
    let (_, domain) = norm.split_once('@')?;
    let domain = domain.trim().trim_end_matches('>');
    if domain.is_empty() || !domain.contains('.') {
        return None;
    }
    Some(domain.to_string())
}

fn normalize_email(raw: &str) -> String {
    let s = raw.trim();
    if let (Some(open), Some(close)) = (s.rfind('<'), s.rfind('>'))
        && open < close
    {
        return s[open + 1..close].trim().to_lowercase();
    }
    s.to_lowercase()
}

fn normalize_domain(raw: &str) -> String {
    raw.trim().trim_start_matches('@').to_lowercase()
}

fn toggle_vec(vec: &mut Vec<String>, key: String) {
    if let Some(pos) = vec.iter().position(|x| x == &key) {
        vec.remove(pos);
    } else {
        vec.push(key);
    }
}

/// Zero-allocation slice view of a mail row's sender email address (trimmed, without `<...>`).
pub fn sender_email_slice(mail: &Mail) -> &str {
    let raw = mail.sender_address.trim();
    let candidate = if !raw.is_empty() {
        raw
    } else {
        let sender = mail.sender.trim();
        if sender.contains('@') { sender } else { "" }
    };
    if let (Some(open), Some(close)) = (candidate.rfind('<'), candidate.rfind('>'))
        && open < close
    {
        return candidate[open + 1..close].trim();
    }
    candidate
}

/// Zero-allocation slice view of the domain portion of `email`.
fn domain_slice(email: &str) -> Option<&str> {
    let (_, domain) = email.split_once('@')?;
    let domain = domain.trim().trim_end_matches('>');
    if domain.is_empty() || !domain.contains('.') {
        return None;
    }
    Some(domain)
}

fn matches_criteria(
    mail: &Mail,
    senders: &[String],
    domains: &[String],
    keywords: &[String],
    unread_only: bool,
    has_attachment: bool,
) -> bool {
    if unread_only && !mail.unread {
        return false;
    }
    if has_attachment && mail.has_attachments != Some(true) {
        return false;
    }
    let has_who = !senders.is_empty() || !domains.is_empty();
    if has_who {
        let email = sender_email_slice(mail);
        let domain = domain_slice(email);
        let sender_hit = !email.is_empty() && senders.iter().any(|s| email.eq_ignore_ascii_case(s));
        let domain_hit =
            domain.is_some_and(|d| domains.iter().any(|rule_d| d.eq_ignore_ascii_case(rule_d)));
        if !sender_hit && !domain_hit {
            return false;
        }
    }
    if !keywords.is_empty() {
        let subject_lower = mail.subject.to_lowercase();
        if !keywords.iter().any(|k| subject_lower.contains(k.as_str())) {
            return false;
        }
    }
    true
}

/// Collects sender, domain, and bracket-tag keyword facets from `indices` in `mails`,
/// sorted by frequency descending (then unread descending, then alphabetically).
pub fn extract_facets(mails: &[Mail], indices: &[usize]) -> Facets {
    let mut sender_map: HashMap<String, (String, usize, usize)> = HashMap::new();
    let mut domain_map: HashMap<String, (usize, usize)> = HashMap::new();
    let mut keyword_map: HashMap<String, (String, usize, usize)> = HashMap::new();

    for &i in indices {
        let Some(mail) = mails.get(i) else { continue };
        let unread_inc = usize::from(mail.unread);
        let email = sender_email(mail);
        if !email.is_empty() {
            let display = if mail.names_someone() {
                mail.sender.trim().to_string()
            } else {
                email.clone()
            };
            let entry = sender_map
                .entry(email.clone())
                .or_insert_with(|| (display, 0, 0));
            entry.1 += 1;
            entry.2 += unread_inc;

            if let Some(domain) = sender_domain(&email) {
                let d_entry = domain_map.entry(domain).or_insert((0, 0));
                d_entry.0 += 1;
                d_entry.1 += unread_inc;
            }
        }
        for tag in extract_subject_tags(&mail.subject) {
            let key = tag.to_lowercase();
            let entry = keyword_map.entry(key).or_insert_with(|| (tag, 0, 0));
            entry.1 += 1;
            entry.2 += unread_inc;
        }
    }

    let mut senders: Vec<FacetItem> = sender_map
        .into_iter()
        .map(|(email, (display, total, unread))| {
            let detail = (!display.eq_ignore_ascii_case(&email)).then_some(email.clone());
            FacetItem {
                key: email,
                label: display,
                detail,
                total,
                unread,
            }
        })
        .collect();
    sort_facets(&mut senders);

    let mut domains: Vec<FacetItem> = domain_map
        .into_iter()
        .map(|(domain, (total, unread))| FacetItem {
            label: format!("@{domain}"),
            key: domain,
            detail: None,
            total,
            unread,
        })
        .collect();
    sort_facets(&mut domains);

    let mut keywords: Vec<FacetItem> = keyword_map
        .into_iter()
        .map(|(key, (label, total, unread))| FacetItem {
            key,
            label,
            detail: None,
            total,
            unread,
        })
        .collect();
    sort_facets(&mut keywords);

    Facets {
        senders,
        domains,
        keywords,
    }
}

fn sort_facets(items: &mut [FacetItem]) {
    items.sort_by(|a, b| {
        b.total
            .cmp(&a.total)
            .then_with(|| b.unread.cmp(&a.unread))
            .then_with(|| a.key.cmp(&b.key))
    });
}

/// Extracts short bracketed tags (e.g. `[GitHub]`, `【账单】`) and common notification terms
/// from a subject line to offer one-click keyword checkboxes without typing.
fn extract_subject_tags(subject: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (open, close) in [('[', ']'), ('【', '】')] {
        let mut rest = subject;
        while let Some(start) = rest.find(open) {
            let after = &rest[start + open.len_utf8()..];
            let Some(end) = after.find(close) else {
                break;
            };
            let tag = after[..end].trim();
            let chars = tag.chars().count();
            if (2..=24).contains(&chars)
                && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(tag))
            {
                out.push(tag.to_string());
            }
            rest = &after[end + close.len_utf8()..];
        }
    }
    out
}

/// Partitions `visible` rows into inline clusters (custom rules + optional auto-sender/domain
/// grouping) and ungrouped rows.
pub fn cluster_rows(
    mails: &[Mail],
    visible: &[usize],
    mode: GroupMode,
    rules: &[AggregationRule],
) -> ClusteredRows {
    let enabled: Vec<&AggregationRule> = rules
        .iter()
        .filter(|r| r.enabled && !r.is_empty())
        .collect();
    if enabled.is_empty() && mode == GroupMode::Custom {
        return ClusteredRows {
            clusters: Vec::new(),
            ungrouped: visible.to_vec(),
        };
    }

    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); enabled.len()];
    let mut remaining = Vec::new();

    for &i in visible {
        let Some(mail) = mails.get(i) else { continue };
        if let Some(rule_idx) = enabled.iter().position(|r| r.matches(mail)) {
            buckets[rule_idx].push(i);
        } else {
            remaining.push(i);
        }
    }

    let mut clusters = Vec::new();
    for (rule, rows) in enabled.into_iter().zip(buckets) {
        if let Some(c) = build_cluster(mails, rule.id.clone(), rule.name.clone(), true, rows) {
            clusters.push(c);
        }
    }

    let ungrouped = match mode {
        GroupMode::Custom => remaining,
        GroupMode::AutoSender | GroupMode::AutoDomain => {
            let mut auto_map: HashMap<String, (String, Vec<usize>)> = HashMap::new();
            let mut singletons = Vec::new();
            for i in remaining {
                let Some(mail) = mails.get(i) else { continue };
                let email = sender_email_slice(mail);
                let key_and_name = match mode {
                    GroupMode::AutoSender if !email.is_empty() => {
                        let key = email.to_ascii_lowercase();
                        let name = if mail.names_someone() {
                            mail.sender.trim().to_string()
                        } else {
                            key.clone()
                        };
                        Some((format!("auto-sender:{key}"), name))
                    }
                    GroupMode::AutoDomain => domain_slice(email).map(|d| {
                        let d_low = d.to_ascii_lowercase();
                        (format!("auto-domain:{d_low}"), format!("@{d_low}"))
                    }),
                    _ => None,
                };
                if let Some((rule_id, name)) = key_and_name {
                    auto_map
                        .entry(rule_id)
                        .or_insert_with(|| (name, Vec::new()))
                        .1
                        .push(i);
                } else {
                    singletons.push(i);
                }
            }
            for (rule_id, (name, rows)) in auto_map {
                if rows.len() >= 2 {
                    if let Some(c) = build_cluster(mails, rule_id, name, false, rows) {
                        clusters.push(c);
                    }
                } else {
                    singletons.extend(rows);
                }
            }
            singletons
        }
    };

    clusters.sort_by_key(|c| std::cmp::Reverse(c.latest_ts));

    ClusteredRows {
        clusters,
        ungrouped,
    }
}

fn build_cluster(
    mails: &[Mail],
    rule_id: String,
    name: String,
    is_custom: bool,
    mut rows: Vec<usize>,
) -> Option<Cluster> {
    if rows.is_empty() {
        return None;
    }
    rows.sort_by_key(|&i| std::cmp::Reverse(mails[i].timestamp_ms));
    let newest = &mails[rows[0]];
    let unread = rows.iter().filter(|&&i| mails[i].unread).count();
    Some(Cluster {
        rule_id,
        name: name.into(),
        is_custom,
        rows,
        unread,
        latest_ts: newest.timestamp_ms,
        latest_age: newest.age,
        latest_time: newest.time.clone(),
        latest_sender: newest.shown_sender(false),
        latest_subject: newest.shown_subject(),
    })
}

fn next_rule_id(rules: &[AggregationRule]) -> String {
    let mut n = rules.len() + 1;
    loop {
        let candidate = format!("agg-{n}");
        if !rules.iter().any(|r| r.id == candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn rules_path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("aggregations.json")
}

fn load_stored() -> StoredAggregate {
    let Some(bytes) = crate::window_frame::kept()
        .then(rules_path)
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
    else {
        return StoredAggregate::default();
    };
    if let Ok(stored) = serde_json::from_slice::<StoredAggregate>(&bytes) {
        return stored;
    }
    if let Ok(rules) = serde_json::from_slice::<Vec<AggregationRule>>(&bytes) {
        return StoredAggregate {
            mode: GroupMode::Custom,
            rules,
        };
    }
    StoredAggregate::default()
}

fn save_stored(stored: &StoredAggregate) {
    if !crate::window_frame::kept() {
        return;
    }
    let Some(path) = rules_path() else {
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
    use crate::data::Row;

    fn sample_mail(sender: &str, email: &str, subject: &str, unread: bool, ts: i64) -> Mail {
        let row = Row {
            sender: sender.to_string(),
            sender_address: email.to_string(),
            subject: subject.to_string(),
            unread,
            timestamp_ms: ts,
            ..Row::default()
        };
        Mail::from(row)
    }

    #[test]
    fn sender_and_domain_extraction() {
        assert_eq!(
            sender_domain("Notifications <noreply@GitHub.COM>"),
            Some("github.com".to_string())
        );
        assert_eq!(
            sender_domain("plain@example.org"),
            Some("example.org".to_string())
        );
        assert_eq!(sender_domain("invalid"), None);
    }

    #[test]
    fn rule_matching_sender_domain_keyword_and_flags() {
        let m1 = sample_mail(
            "GitHub",
            "noreply@github.com",
            "[GitHub] PR merged",
            true,
            3000,
        );
        let mut m2 = sample_mail(
            "Billing",
            "billing@github.com",
            "Monthly invoice",
            false,
            2000,
        );
        m2.has_attachments = Some(true);
        let m3 = sample_mail("Alice", "alice@company.com", "Lunch?", true, 1000);

        let domain_rule = AggregationRule {
            id: "r1".into(),
            name: "GitHub".into(),
            enabled: true,
            domains: vec!["github.com".into()],
            ..Default::default()
        };
        assert!(domain_rule.matches(&m1));
        assert!(domain_rule.matches(&m2));
        assert!(!domain_rule.matches(&m3));

        let narrow_rule = AggregationRule {
            id: "r2".into(),
            name: "GitHub Invoices".into(),
            enabled: true,
            domains: vec!["github.com".into()],
            keywords: vec!["invoice".into()],
            has_attachment: true,
            ..Default::default()
        };
        assert!(!narrow_rule.matches(&m1));
        assert!(narrow_rule.matches(&m2));
    }

    #[test]
    fn facets_and_clustering_group_and_order_newest_first() {
        let mails = vec![
            sample_mail(
                "GitHub",
                "noreply@github.com",
                "[GitHub] Issue #1",
                true,
                1000,
            ),
            sample_mail(
                "GitHub",
                "noreply@github.com",
                "[GitHub] Issue #2",
                false,
                5000,
            ),
            sample_mail("Alice", "alice@company.com", "Hello", true, 3000),
        ];
        let visible = vec![0, 1, 2];

        let facets = extract_facets(&mails, &visible);
        assert_eq!(facets.senders[0].key, "noreply@github.com");
        assert_eq!(facets.senders[0].total, 2);
        assert_eq!(facets.senders[0].unread, 1);
        assert_eq!(facets.domains[0].key, "github.com");
        assert_eq!(facets.keywords[0].key, "github");

        let rules = vec![AggregationRule {
            id: "agg-1".into(),
            name: "@github.com".into(),
            enabled: true,
            domains: vec!["github.com".into()],
            ..Default::default()
        }];
        let clustered = cluster_rows(&mails, &visible, GroupMode::Custom, &rules);
        assert_eq!(clustered.clusters.len(), 1);
        assert_eq!(clustered.clusters[0].rows, vec![1, 0]);
        assert_eq!(clustered.clusters[0].unread, 1);
        assert_eq!(clustered.clusters[0].latest_ts, 5000);
        assert_eq!(clustered.ungrouped, vec![2]);
    }
}
