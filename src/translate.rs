//! Zero-config email translation powered by Microsoft Edge's public translator endpoint
//! (direct access from Mainland China, no API key required), with automatic foreign-email
//! detection, bilingual paragraph pairing, and persistent local caching (`translations.json`).

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::data::Mail;

const EDGE_TRANSLATE_URL: &str = "https://edge.microsoft.com/translate/translatetext?from=&to=";
const DEFAULT_TARGET_LANG: &str = "zh-Hans";
const MAX_PARAGRAPHS: usize = 80;
const MAX_CHARS_PER_REQUEST: usize = 16_000;
const MAX_CACHE_ENTRIES: usize = 200;

/// Display mode for a translated email in the reading pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranslateMode {
    #[default]
    Bilingual,
    TranslatedOnly,
    Hidden,
}

/// One translated email (subject + paragraph pairs) stored in memory and on disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslatedMail {
    pub target_lang: String,
    pub subject_orig: String,
    pub subject_translated: String,
    /// `(original_paragraph, translated_paragraph)` pairs.
    pub pairs: Vec<(String, String)>,
}

/// On-disk persistence format for `translations.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredTranslations {
    auto_translate: bool,
    mode: TranslateMode,
    entries: HashMap<String, TranslatedMail>,
    order: Vec<String>,
}

/// Runtime translation state held on `Nimbra`.
#[derive(Clone, Debug, Default)]
pub struct TranslateState {
    pub auto_translate: bool,
    pub mode: TranslateMode,
    pub cache: HashMap<String, TranslatedMail>,
    order: Vec<String>,
    /// Cache keys currently being translated in the background.
    pub inflight: HashSet<String>,
    /// Last error message per cache key.
    pub errors: HashMap<String, String>,
    /// Cache keys where the user dismissed the foreign-email prompt banner for this session.
    pub dismissed: HashSet<String>,
}

impl TranslateState {
    pub fn load() -> Self {
        let stored = load_stored();
        Self {
            auto_translate: stored.auto_translate,
            mode: if stored.mode == TranslateMode::Hidden {
                TranslateMode::Bilingual
            } else {
                stored.mode
            },
            cache: stored.entries,
            order: stored.order,
            inflight: HashSet::new(),
            errors: HashMap::new(),
            dismissed: HashSet::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&TranslatedMail> {
        self.cache.get(key)
    }

    pub fn insert(&mut self, key: String, translated: TranslatedMail) {
        self.errors.remove(&key);
        self.inflight.remove(&key);
        self.order.retain(|k| k != &key);
        self.order.push(key.clone());
        self.cache.insert(key, translated);
        while self.order.len() > MAX_CACHE_ENTRIES {
            let oldest = self.order.remove(0);
            self.cache.remove(&oldest);
        }
        self.save();
    }

    pub fn set_mode(&mut self, mode: TranslateMode) {
        self.mode = mode;
        self.save();
    }

    pub fn toggle_auto_translate(&mut self) {
        self.auto_translate = !self.auto_translate;
        self.save();
    }

    fn save(&self) {
        let stored = StoredTranslations {
            auto_translate: self.auto_translate,
            mode: self.mode,
            entries: self.cache.clone(),
            order: self.order.clone(),
        };
        save_stored(&stored);
    }
}

/// Translation service provider configurable in Settings › Translation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranslateProvider {
    /// OpenAI-compatible API (DeepSeek, SiliconFlow, Zhipu GLM, OpenAI, OpenRouter, Ollama).
    OpenAiCompat,
    /// DeepL API (Free `:fx` or Pro, or custom DeepLX endpoint).
    DeepL,
    /// Microsoft Edge free direct endpoint (no API key).
    #[default]
    EdgeFree,
}

impl TranslateProvider {
    pub fn id(self) -> &'static str {
        match self {
            TranslateProvider::OpenAiCompat => "openai",
            TranslateProvider::DeepL => "deepl",
            TranslateProvider::EdgeFree => "edge",
        }
    }
}

/// User-configurable translation backend settings stored in `translate_config.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranslateConfig {
    pub provider: TranslateProvider,
    /// Base URL for OpenAI-compatible API (e.g. `https://api.deepseek.com/v1`) or custom DeepL URL.
    pub endpoint: String,
    pub api_key: String,
    /// Model name for OpenAI-compatible API (e.g. `deepseek-chat`, `glm-4-flash`).
    pub model: String,
    /// Target language code (`zh-Hans`, `zh-Hant`, `en`, `ja`).
    pub target_lang: String,
}

impl Default for TranslateConfig {
    fn default() -> Self {
        Self {
            provider: TranslateProvider::EdgeFree,
            endpoint: "https://api.deepseek.com/v1".to_string(),
            api_key: String::new(),
            model: "deepseek-chat".to_string(),
            target_lang: DEFAULT_TARGET_LANG.to_string(),
        }
    }
}

impl TranslateConfig {
    pub fn target_label(&self) -> &'static str {
        match self.target_lang.as_str() {
            "zh-Hant" => "Traditional Chinese",
            "en" => "English",
            "ja" => "Japanese",
            _ => "Simplified Chinese",
        }
    }

    pub fn deepl_target(&self) -> &'static str {
        match self.target_lang.as_str() {
            "zh-Hant" => "ZH-HANT",
            "en" => "EN",
            "ja" => "JA",
            _ => "ZH-HANS",
        }
    }
}

pub fn load_config() -> TranslateConfig {
    crate::window_frame::kept()
        .then(|| crate::folders::data_file("translate_config.json"))
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<TranslateConfig>(&bytes).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &TranslateConfig) {
    if !crate::window_frame::kept() {
        return;
    }
    let Some(path) = crate::folders::data_file("translate_config.json") else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}

/// Stable cache key for a mail thread's newest message, scoped by active provider & target language.
pub fn cache_key(account: &str, mail: &Mail) -> String {
    let cfg = load_config();
    let id = mail.id.as_deref().unwrap_or(mail.subject.as_str());
    format!(
        "{account}:{id}:{}:{}:{}",
        mail.timestamp_ms,
        cfg.provider.id(),
        cfg.target_lang
    )
}

/// Extracts `(subject, paragraphs)` from a mail's newest message.
/// For HTML emails, extracts clean leaf text blocks directly from the HTML DOM so
/// in-place WebView translation matches 1-to-1 without `[image]` placeholders.
pub fn extract_content(mail: &Mail) -> (String, Vec<String>) {
    let subject = mail.shown_subject().to_string();

    if let Some(html) = mail.html.as_deref().filter(|h| !h.trim().is_empty()) {
        let blocks = extract_html_blocks(html);
        if !blocks.is_empty() {
            return (subject, blocks);
        }
    }

    let thread = crate::ai::context::Thread::from_row(&mail.row);
    let raw_body = thread
        .messages
        .last()
        .map(|m| m.text.as_str())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| mail.preview());

    let paragraphs = split_paragraphs(raw_body);
    (subject, paragraphs)
}

/// Extracts clean, deduplicated leaf text blocks from an HTML email body.
pub fn extract_html_blocks(html: &str) -> Vec<String> {
    use scraper::{ElementRef, Html, Selector};

    let doc = Html::parse_document(html);
    let Ok(sel) = Selector::parse("h1, h2, h3, h4, h5, h6, p, li, blockquote, td, th, div, a")
    else {
        return Vec::new();
    };
    let Ok(nested_block) = Selector::parse("h1, h2, h3, h4, h5, h6, p, li, blockquote, table, div")
    else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut total_chars = 0usize;

    let is_skip_ancestor = |el: ElementRef<'_>| {
        el.ancestors().any(|a| {
            a.value()
                .as_element()
                .is_some_and(|e| matches!(e.name(), "script" | "style" | "head" | "noscript"))
        })
    };

    for el in doc.select(&sel) {
        if out.len() >= MAX_PARAGRAPHS {
            break;
        }
        if is_skip_ancestor(el) {
            continue;
        }
        let tag = el.value().name();
        // Skip container divs/tds/etc. that wrap inner block elements (we'll visit the inner ones).
        if matches!(tag, "div" | "td" | "th" | "li" | "blockquote")
            && el.select(&nested_block).next().is_some()
        {
            continue;
        }
        let norm = normalize_ws(&el.text().collect::<Vec<_>>().join(" "));
        let len = norm.chars().count();
        if len < 2 || !norm.chars().any(char::is_alphabetic) {
            continue;
        }
        if total_chars + len > MAX_CHARS_PER_REQUEST && !out.is_empty() {
            break;
        }
        if seen.insert(norm.clone()) {
            total_chars += len;
            out.push(norm);
        }
    }
    out
}

fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Builds a self-contained JS snippet that applies (or clears) in-place HTML translation
/// inside the email WebView, preserving all images, buttons, tables, and typography.
pub fn dom_script(mode: TranslateMode, pairs: &[(String, String)]) -> String {
    let mode_str = match mode {
        TranslateMode::Bilingual => "bilingual",
        TranslateMode::TranslatedOnly => "only",
        TranslateMode::Hidden => "hidden",
    };
    let map_json = serde_json::to_string(pairs).unwrap_or_else(|_| "[]".to_string());
    format!(
        r#"(function(){{
  var mode = "{mode_str}";
  var pairs = {map_json};
  document.querySelectorAll('.nimbra-tr-bi').forEach(function(n){{ n.remove(); }});
  document.querySelectorAll('[data-nimbra-orig]').forEach(function(el){{
    el.innerHTML = el.dataset.nimbraOrig;
    delete el.dataset.nimbraOrig;
  }});
  if (mode === 'hidden') return;
  var map = new Map();
  for (var i = 0; i < pairs.length; i++) {{
    var k = (pairs[i][0] || '').replace(/\s+/g, ' ').trim();
    var v = (pairs[i][1] || '').trim();
    if (k && v && k !== v) map.set(k, v);
  }}
  if (map.size === 0) return;
  var sel = 'h1,h2,h3,h4,h5,h6,p,li,blockquote,td,th,div,a';
  var nestedSel = 'h1,h2,h3,h4,h5,h6,p,li,blockquote,table,div';
  var nodes = document.querySelectorAll(sel);
  for (var j = 0; j < nodes.length; j++) {{
    var el = nodes[j];
    if (el.closest('script,style,noscript,.nimbra-tr-bi')) continue;
    var tag = el.tagName.toLowerCase();
    if ((tag === 'div' || tag === 'td' || tag === 'th' || tag === 'li' || tag === 'blockquote') && el.querySelector(nestedSel)) continue;
    var norm = (el.textContent || '').replace(/\s+/g, ' ').trim();
    var zh = map.get(norm);
    if (!zh) continue;
    if (mode === 'only') {{
      if (el.querySelector('img,svg,picture')) continue;
      el.dataset.nimbraOrig = el.innerHTML;
      el.textContent = zh;
    }} else if (mode === 'bilingual') {{
      var bi = document.createElement(tag === 'a' ? 'span' : 'div');
      bi.className = 'nimbra-tr-bi';
      bi.textContent = zh;
      if (tag === 'a') {{
        bi.style.cssText = 'margin-left:6px;opacity:0.85;font-weight:normal;';
        el.appendChild(bi);
      }} else {{
        bi.style.cssText = 'margin:4px 0 6px 0;padding-left:8px;border-left:2px solid #8b7cff;opacity:0.9;font-size:0.95em;line-height:1.55;font-weight:normal;';
        el.appendChild(bi);
      }}
    }}
  }}
}})();"#
    )
}

/// Splits cleaned message text into readable paragraphs capped for fast translation.
pub fn split_paragraphs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut total_chars = 0usize;

    let normalized = text.replace("\r\n", "\n");
    let raw_blocks: Vec<&str> = normalized
        .split("\n\n")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    let candidates: Vec<&str> = if raw_blocks.len() <= 1 {
        normalized
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        raw_blocks
    };

    for block in candidates {
        if out.len() >= MAX_PARAGRAPHS {
            break;
        }
        let len = block.chars().count();
        if total_chars + len > MAX_CHARS_PER_REQUEST && !out.is_empty() {
            break;
        }
        total_chars += len;
        out.push(block.to_string());
    }
    out
}

/// Fast zero-allocation check used during frame rendering to detect foreign emails
/// without parsing the full thread body.
pub fn is_foreign_preview(subject: &str, preview: &str) -> bool {
    let mut cjk = 0usize;
    let mut non_cjk_letters = 0usize;
    for ch in subject.chars().chain(preview.chars().take(400)) {
        if is_han(ch) {
            cjk += 1;
        } else if ch.is_alphabetic() {
            non_cjk_letters += 1;
        }
    }
    let total = cjk + non_cjk_letters;
    total >= 12 && cjk * 100 < total * 15
}

/// Returns true when the subject + paragraphs look predominantly non-Chinese (e.g. English,
/// Japanese, Korean, European languages) so we can surface the one-click translate banner.
#[cfg(test)]
pub fn is_foreign_email(subject: &str, paragraphs: &[String]) -> bool {
    let mut cjk = 0usize;
    let mut non_cjk_letters = 0usize;

    for ch in subject
        .chars()
        .chain(paragraphs.iter().take(6).flat_map(|p| p.chars()))
    {
        if is_han(ch) {
            cjk += 1;
        } else if ch.is_alphabetic() {
            non_cjk_letters += 1;
        }
    }

    let total = cjk + non_cjk_letters;
    if total < 12 {
        return false;
    }
    // Foreign when Chinese Han characters account for less than 15% of all letters.
    cjk * 100 < total * 15
}

fn is_han(ch: char) -> bool {
    matches!(
        ch as u32,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x20000..=0x2A6DF | 0xF900..=0xFAFF
    )
}

/// Translates `subject` and `paragraphs` using the saved `TranslateConfig`
/// (OpenAI-compatible API, DeepL API, or Microsoft Edge free endpoint).
pub fn translate_mail(subject: &str, paragraphs: &[String]) -> Result<TranslatedMail, String> {
    let cfg = load_config();
    translate_mail_with(&cfg, subject, paragraphs)
}

/// Quick connectivity test used by Settings › Translation › Test connection.
pub fn test_config(cfg: &TranslateConfig) -> Result<String, String> {
    let res = translate_mail_with(cfg, "Hello, Nimbra mail!", &["This is a test.".to_string()])?;
    Ok(res.subject_translated)
}

pub fn translate_mail_with(
    cfg: &TranslateConfig,
    subject: &str,
    paragraphs: &[String],
) -> Result<TranslatedMail, String> {
    let mut batch: Vec<String> = Vec::with_capacity(1 + paragraphs.len());
    batch.push(subject.to_string());
    batch.extend(paragraphs.iter().cloned());

    let translated = match cfg.provider {
        TranslateProvider::OpenAiCompat => translate_openai_batch(cfg, &batch)?,
        TranslateProvider::DeepL => translate_deepl_batch(cfg, &batch)?,
        TranslateProvider::EdgeFree => translate_edge_batch(&batch, &cfg.target_lang)?,
    };
    let subject_translated = translated
        .first()
        .cloned()
        .unwrap_or_else(|| subject.to_string());

    let pairs = paragraphs
        .iter()
        .enumerate()
        .map(|(i, orig)| {
            let tr = translated
                .get(i + 1)
                .cloned()
                .unwrap_or_else(|| orig.clone());
            (orig.clone(), tr)
        })
        .collect();

    Ok(TranslatedMail {
        target_lang: cfg.target_lang.clone(),
        subject_orig: subject.to_string(),
        subject_translated,
        pairs,
    })
}

fn translate_openai_batch(cfg: &TranslateConfig, texts: &[String]) -> Result<Vec<String>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let base = cfg.endpoint.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("请先在「设置 › 翻译」中填写 API 地址".to_string());
    }
    let model = cfg.model.trim();
    if model.is_empty() {
        return Err("请先在「设置 › 翻译」中填写模型名称".to_string());
    }
    let url = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };

    let agent = crate::http::agent(
        crate::http::settings()
            .timeout_global(Some(Duration::from_secs(60)))
            .user_agent(concat!("Nimbra/", env!("CARGO_PKG_VERSION")))
            .build(),
    );

    let input_json = serde_json::to_string(texts).unwrap_or_else(|_| "[]".to_string());
    let prompt = format!(
        "Translate each string in the following JSON array into {}. Return ONLY a valid JSON array of translated strings of the exact same length and order. Do not add markdown fences or explanations.",
        cfg.target_label()
    );
    let payload = serde_json::json!({
        "model": model,
        "temperature": 0.1,
        "messages": [
            { "role": "system", "content": prompt },
            { "role": "user", "content": input_json }
        ]
    });

    let mut req = agent.post(&url);
    let key = cfg.api_key.trim();
    if !key.is_empty() {
        req = req.header("Authorization", &format!("Bearer {key}"));
    }
    let mut resp = req
        .send_json(&payload)
        .map_err(|e| format!("外部翻译 API 请求失败：{e}"))?;
    let raw = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("读取翻译响应失败：{e}"))?;

    let v: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("解析翻译响应 JSON 失败：{e}"))?;
    let content = v
        .pointer("/choices/0/message/content")
        .and_then(|c| c.as_str())
        .ok_or_else(|| "翻译响应缺少 choices[0].message.content".to_string())?;

    let cleaned = strip_code_fences(content);
    let arr: Vec<String> =
        serde_json::from_str(cleaned).map_err(|e| format!("模型未返回有效 JSON 数组：{e}"))?;
    Ok(arr)
}

fn strip_code_fences(s: &str) -> &str {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let after_lang = rest.find('\n').map_or(rest, |idx| &rest[idx + 1..]);
        if let Some(body) = after_lang.strip_suffix("```") {
            return body.trim();
        }
    }
    t
}

fn translate_deepl_batch(cfg: &TranslateConfig, texts: &[String]) -> Result<Vec<String>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let key = cfg.api_key.trim();
    let custom = cfg.endpoint.trim();
    let url = if !custom.is_empty() && custom != "https://api.deepseek.com/v1" {
        custom.to_string()
    } else if key.ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate".to_string()
    } else {
        "https://api.deepl.com/v2/translate".to_string()
    };

    let agent = crate::http::agent(
        crate::http::settings()
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent(concat!("Nimbra/", env!("CARGO_PKG_VERSION")))
            .build(),
    );

    let payload = serde_json::json!({
        "text": texts,
        "target_lang": cfg.deepl_target()
    });
    let mut req = agent.post(&url);
    if !key.is_empty() {
        req = req.header("Authorization", &format!("DeepL-Auth-Key {key}"));
    }
    let mut resp = req
        .send_json(&payload)
        .map_err(|e| format!("DeepL 翻译请求失败：{e}"))?;
    let raw = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("读取 DeepL 响应失败：{e}"))?;

    #[derive(Deserialize)]
    struct DeepLResp {
        translations: Vec<DeepLItem>,
    }
    #[derive(Deserialize)]
    struct DeepLItem {
        text: String,
    }
    let parsed: DeepLResp =
        serde_json::from_str(&raw).map_err(|e| format!("解析 DeepL 响应失败：{e}"))?;
    Ok(parsed.translations.into_iter().map(|t| t.text).collect())
}

fn translate_edge_batch(texts: &[String], to: &str) -> Result<Vec<String>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let agent = crate::http::agent(
        crate::http::settings()
            .timeout_global(Some(Duration::from_secs(15)))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .build(),
    );

    let url = format!("{EDGE_TRANSLATE_URL}{to}");
    let mut response = agent
        .post(&url)
        .send_json(texts)
        .map_err(|e| format!("翻译请求失败：{e}"))?;

    let raw = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("读取翻译结果失败：{e}"))?;

    parse_edge_response(&raw)
}

#[derive(Deserialize)]
struct EdgeItem {
    translations: Vec<EdgeTranslation>,
}

#[derive(Deserialize)]
struct EdgeTranslation {
    text: String,
}

fn parse_edge_response(raw: &str) -> Result<Vec<String>, String> {
    let items: Vec<EdgeItem> =
        serde_json::from_str(raw).map_err(|e| format!("解析翻译结果失败：{e}"))?;
    Ok(items
        .into_iter()
        .map(|item| {
            item.translations
                .into_iter()
                .next()
                .map(|t| t.text)
                .unwrap_or_default()
        })
        .collect())
}

fn cache_path() -> Option<std::path::PathBuf> {
    crate::folders::data_file("translations.json")
}

fn load_stored() -> StoredTranslations {
    crate::window_frame::kept()
        .then(cache_path)
        .flatten()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<StoredTranslations>(&bytes).ok())
        .unwrap_or_default()
}

fn save_stored(stored: &StoredTranslations) {
    if !crate::window_frame::kept() {
        return;
    }
    let Some(path) = cache_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_vec(stored) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_foreign_vs_chinese_email() {
        assert!(is_foreign_email(
            "Your GitHub security alert",
            &["We noticed a new sign-in to your account from Windows.".into()]
        ));
        assert!(!is_foreign_email(
            "本周项目进度周报",
            &["各位同事大家好，附件是本周的进展汇报。".into()]
        ));
        // Short text does not trigger false positives.
        assert!(!is_foreign_email("Hi", &["OK".into()]));
    }

    #[test]
    fn splits_paragraphs_cleanly() {
        let text = "First paragraph.\n\nSecond paragraph.\n\n\nThird paragraph.";
        assert_eq!(
            split_paragraphs(text),
            vec!["First paragraph.", "Second paragraph.", "Third paragraph."]
        );
    }

    #[test]
    fn parses_edge_translate_json() {
        let raw = r#"[
            {"translations":[{"text":"欢迎使用 Nimbra","to":"zh-Hans"}]},
            {"translations":[{"text":"这是一封测试邮件。","to":"zh-Hans"}]}
        ]"#;
        let out = parse_edge_response(raw).unwrap();
        assert_eq!(out, vec!["欢迎使用 Nimbra", "这是一封测试邮件。"]);
    }
}
