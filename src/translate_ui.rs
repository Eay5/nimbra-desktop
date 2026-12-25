//! Reading pane UI for zero-config Microsoft Edge email translation:
//! - Reading toolbar one-click Translate button
//! - Auto-detected foreign email prompt bar
//! - In-place HTML WebView translation (preserves images, layout, buttons, typography)
//!   with a sleek 1-line control bar above HTML emails, and a clean fallback card for
//!   plain-text-only emails.

use super::*;
use crate::translate::{TranslateMode, TranslatedMail};

impl Nimbra {
    /// Applies the current translation mode to the selected email's HTML WebView (if any).
    pub(super) fn apply_webview_translation(&self) {
        let Some(mail) = self.mails.get(self.selected) else {
            return;
        };
        if mail.html.is_none() || !self.original_on() {
            return;
        }
        let key = crate::translate::cache_key(self.account_of(mail), mail);
        let thread = self.original_thread(mail);
        let msg_key = crate::mail_views::message_key(&thread, &mail.row, 0);
        let pairs = self
            .translate
            .get(&key)
            .map(|tr| tr.pairs.as_slice())
            .unwrap_or(&[]);
        let script = crate::translate::dom_script(self.translate.mode, pairs);
        self.mail_views.run_translation_script(&msg_key, &script);
    }

    /// Toggles translation for the currently selected email (toolbar button).
    pub(super) fn toggle_translate_selected(&mut self, cx: &mut Context<Self>) {
        let Some(mail) = self.mails.get(self.selected) else {
            return;
        };
        let key = crate::translate::cache_key(self.account_of(mail), mail);
        if self.translate.get(&key).is_some() && self.translate.mode != TranslateMode::Hidden {
            self.translate.set_mode(TranslateMode::Hidden);
            self.apply_webview_translation();
            cx.notify();
            return;
        }
        if self.translate.mode == TranslateMode::Hidden {
            self.translate.set_mode(TranslateMode::Bilingual);
        }
        self.translate_selected_mail(false, cx);
    }

    /// Starts (or reveals cached) Microsoft Edge translation for the selected email.
    pub(super) fn translate_selected_mail(&mut self, force: bool, cx: &mut Context<Self>) {
        let Some(mail) = self.mails.get(self.selected) else {
            return;
        };
        let key = crate::translate::cache_key(self.account_of(mail), mail);
        self.translate.dismissed.remove(&key);
        if self.translate.mode == TranslateMode::Hidden {
            self.translate.set_mode(TranslateMode::Bilingual);
        }
        if !force && self.translate.get(&key).is_some() {
            self.apply_webview_translation();
            cx.notify();
            return;
        }
        if !self.translate.inflight.insert(key.clone()) {
            return;
        }
        self.translate.errors.remove(&key);
        let (subject, paragraphs) = crate::translate::extract_content(mail);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::translate::translate_mail(&subject, &paragraphs) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.translate.inflight.remove(&key);
                match result {
                    Ok(translated) => {
                        this.translate.insert(key, translated);
                        this.apply_webview_translation();
                    }
                    Err(err) => {
                        this.translate.errors.insert(key, err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether the currently selected email has an active (visible) translation.
    pub(super) fn translate_active_for(&self, mail: &Mail) -> bool {
        let key = crate::translate::cache_key(self.account_of(mail), mail);
        self.translate.inflight.contains(&key)
            || (self.translate.get(&key).is_some() && self.translate.mode != TranslateMode::Hidden)
    }

    /// Builds the translation banner (for HTML WebView emails) or card (for plain-text emails)
    /// shown under the subject in `reading()`.
    pub(super) fn translate_banner_view(
        &self,
        t: &Theme,
        mail: &Mail,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let key = crate::translate::cache_key(self.account_of(mail), mail);
        let hover = t.hover;

        // 1. In-flight loading state
        if self.translate.inflight.contains(&key) {
            return Some(
                div()
                    .id("translate-loading")
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .px(dp(12.))
                    .py(dp(7.))
                    .rounded(dp(10.))
                    .bg(t.hover)
                    .border_1()
                    .border_color(t.border)
                    .child(icon("languages", 15., t.violet))
                    .child(
                        div()
                            .text_size(dp(12.5))
                            .text_color(t.text2)
                            .child(t!("reading-translate-loading")),
                    )
                    .into_any_element(),
            );
        }

        // 2. Error state
        if let Some(err) = self.translate.errors.get(&key) {
            let key_dismiss = key.clone();
            return Some(
                div()
                    .id("translate-error")
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .px(dp(12.))
                    .py(dp(7.))
                    .rounded(dp(10.))
                    .bg(t.hover)
                    .border_1()
                    .border_color(t.border)
                    .child(icon("alert", 15., t.rose))
                    .child(
                        div()
                            .flex_1()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(12.5))
                            .text_color(t.text2)
                            .child(err.clone()),
                    )
                    .child(
                        div()
                            .id("translate-retry")
                            .px(dp(8.))
                            .py(dp(3.))
                            .rounded(dp(6.))
                            .bg(t.selected)
                            .text_size(dp(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text)
                            .cursor_pointer()
                            .child(t!("reading-translate-retry"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.translate_selected_mail(true, cx);
                            })),
                    )
                    .child(
                        div()
                            .id("translate-err-close")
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
                                this.translate.errors.remove(&key_dismiss);
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        }

        // 3. Translated state: sleek 1-line bar for HTML WebView emails (in-place DOM translation),
        // or clean fallback card for plain-text-only / native reader emails.
        if let Some(translated) = self.translate.get(&key)
            && self.translate.mode != TranslateMode::Hidden
        {
            let in_webview = mail.html.is_some() && self.original_on();
            return Some(self.translated_view(t, translated, in_webview, cx));
        }

        // 4. Foreign email auto-prompt banner (only when not dismissed and not already cached)
        if self.translate.dismissed.contains(&key) || self.translate.get(&key).is_some() {
            return None;
        }
        if !crate::translate::is_foreign_preview(&mail.subject, mail.preview()) {
            return None;
        }

        if self.translate.auto_translate {
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.translate_selected_mail(false, cx);
                });
            })
            .detach();
            return None;
        }

        let key_dismiss = key.clone();
        Some(
            div()
                .id("translate-prompt")
                .flex()
                .items_center()
                .gap(dp(8.))
                .px(dp(12.))
                .py(dp(7.))
                .rounded(dp(10.))
                .bg(t.hover)
                .border_1()
                .border_color(t.border)
                .child(icon("languages", 15., t.violet))
                .child(
                    div()
                        .text_size(dp(12.5))
                        .text_color(t.text2)
                        .child(t!("reading-translate-detected")),
                )
                .child(
                    div()
                        .id("translate-now")
                        .px(dp(9.))
                        .py(dp(3.))
                        .rounded(dp(6.))
                        .bg(t.violet)
                        .text_size(dp(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(gpui::white())
                        .cursor_pointer()
                        .child(t!("reading-translate-action"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.translate_selected_mail(false, cx);
                        })),
                )
                .child(
                    div()
                        .id("translate-always")
                        .px(dp(7.))
                        .py(dp(3.))
                        .rounded(dp(6.))
                        .text_size(dp(12.))
                        .text_color(t.text3)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .child(t!("reading-translate-auto"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.translate.toggle_auto_translate();
                            this.translate_selected_mail(false, cx);
                        })),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .id("translate-dismiss")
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
                            this.translate.dismissed.insert(key_dismiss.clone());
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }

    fn translated_view(
        &self,
        t: &Theme,
        tr: &TranslatedMail,
        in_webview: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.translate.mode;
        let hover = t.hover;
        let selected_bg = t.selected;

        let mode_pill = |id: &'static str,
                         label: SharedString,
                         target: TranslateMode,
                         cx: &mut Context<Self>| {
            let active = mode == target;
            div()
                .id(id)
                .px(dp(7.))
                .py(dp(2.))
                .rounded(dp(6.))
                .text_size(dp(11.5))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if active { t.text } else { t.text3 })
                .when(active, |d| d.bg(selected_bg))
                .when(!active, |d| d.hover(move |s| s.bg(hover)))
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.translate.set_mode(target);
                    this.apply_webview_translation();
                    cx.notify();
                }))
        };

        let header = div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .min_w(dp(0.))
            .child(icon("languages", 15., t.violet))
            .child(
                div()
                    .flex_none()
                    .text_size(dp(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text3)
                    .child(t!("reading-translate-badge")),
            )
            .when(
                in_webview && !tr.subject_translated.trim().is_empty(),
                |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w(dp(0.))
                            .truncate()
                            .text_size(dp(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child(tr.subject_translated.clone()),
                    )
                },
            )
            .when(
                !in_webview || tr.subject_translated.trim().is_empty(),
                |d| d.child(div().flex_1()),
            )
            .child(mode_pill(
                "tr-mode-bilingual",
                t!("reading-translate-bilingual"),
                TranslateMode::Bilingual,
                cx,
            ))
            .child(mode_pill(
                "tr-mode-zh",
                t!("reading-translate-only"),
                TranslateMode::TranslatedOnly,
                cx,
            ))
            .child(
                div()
                    .id("tr-auto-toggle")
                    .px(dp(7.))
                    .py(dp(2.))
                    .rounded(dp(6.))
                    .text_size(dp(11.5))
                    .text_color(if self.translate.auto_translate {
                        t.violet
                    } else {
                        t.text3
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(t!("reading-translate-auto-short"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.translate.toggle_auto_translate();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("tr-hide")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(dp(22.))
                    .h(dp(22.))
                    .rounded(dp(5.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .tooltip(tip(t.dark, t!("reading-translate-hide"), ""))
                    .child(icon("x", 12., t.text3))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.translate.set_mode(TranslateMode::Hidden);
                        this.apply_webview_translation();
                        cx.notify();
                    })),
            );

        // For HTML emails rendered in WebView: only show the sleek 1-line control bar!
        // The body itself is translated in-place inside the HTML WebView with all images & layout intact.
        if in_webview {
            return div()
                .id("translate-bar")
                .flex()
                .flex_col()
                .px(dp(12.))
                .py(dp(7.))
                .rounded(dp(10.))
                .bg(t.hover)
                .border_1()
                .border_color(t.border)
                .child(header)
                .into_any_element();
        }

        // Fallback card for plain-text-only emails (no HTML WebView).
        div()
            .id("translate-card")
            .flex()
            .flex_col()
            .gap(dp(12.))
            .px(dp(16.))
            .py(dp(14.))
            .rounded(dp(12.))
            .bg(t.hover)
            .border_1()
            .border_color(t.border)
            .child(header)
            .when(!tr.subject_translated.trim().is_empty(), |d| {
                d.child(
                    div()
                        .text_size(dp(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text)
                        .child(tr.subject_translated.clone()),
                )
            })
            .child(
                div().flex().flex_col().gap(dp(12.)).children(
                    tr.pairs
                        .iter()
                        .filter(|(orig, _)| {
                            let s = orig.trim();
                            !s.is_empty() && s != "[image]" && s != "[图片]"
                        })
                        .map(|(orig, zh)| {
                            div()
                                .flex()
                                .flex_col()
                                .gap(dp(4.))
                                .when(mode == TranslateMode::Bilingual, |d| {
                                    d.child(
                                        div()
                                            .text_size(dp(13.))
                                            .text_color(t.text3)
                                            .child(orig.clone()),
                                    )
                                })
                                .child(
                                    div()
                                        .when(mode == TranslateMode::Bilingual, |d| {
                                            d.pl(dp(10.)).border_l_2().border_color(t.violet)
                                        })
                                        .text_size(dp(14.))
                                        .text_color(t.text)
                                        .child(zh.clone()),
                                )
                        }),
                ),
            )
            .into_any_element()
    }
}
