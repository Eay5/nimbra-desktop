//! Settings › Translation: configure dedicated machine translation APIs (Baidu Translate,
//! Youdao Zhiyun, DeepL / DeepLX, Google Translate / proxy) or optional OpenAI-compatible AI,
//! with live connection testing.

use super::*;
use crate::translate::{TranslateConfig, TranslateProvider};

pub(super) struct TranslatePane {
    pub(super) config: TranslateConfig,
    pub(super) app_id: Entity<TextInput>,
    pub(super) endpoint: Entity<TextInput>,
    pub(super) api_key: Entity<TextInput>,
    pub(super) model: Entity<TextInput>,
    pub(super) testing: bool,
    pub(super) status: Option<Result<String, String>>,
    pub(super) saved_notice: bool,
}

impl TranslatePane {
    pub(super) fn new(t: &Theme, cx: &mut Context<SettingsWindow>) -> Self {
        let config = crate::translate::load_config();
        let init_app_id = config.app_id.clone();
        let init_endpoint = config.endpoint.clone();
        let init_key = config.api_key.clone();
        let init_model = config.model.clone();

        let app_id = cx.new(|cx| {
            let mut input = TextInput::new(cx, "APP ID / appKey", t.faint, t.violet);
            input.set(init_app_id, usize::MAX, cx);
            input
        });
        let endpoint = cx.new(|cx| {
            let mut input = TextInput::new(cx, "https://...", t.faint, t.violet);
            input.set(init_endpoint, usize::MAX, cx);
            input
        });
        let api_key = cx.new(|cx| {
            let mut input = TextInput::new(cx, "Secret Key / API Key", t.faint, t.violet);
            input.set_secret(true);
            input.set(init_key, usize::MAX, cx);
            input
        });
        let model = cx.new(|cx| {
            let mut input = TextInput::new(cx, "deepseek-chat", t.faint, t.violet);
            input.set(init_model, usize::MAX, cx);
            input
        });

        Self {
            config,
            app_id,
            endpoint,
            api_key,
            model,
            testing: false,
            status: None,
            saved_notice: false,
        }
    }
}

impl SettingsWindow {
    fn sync_translate_inputs_into_config(&mut self, cx: &App) {
        self.translate.config.app_id = self.translate.app_id.read(cx).text().trim().to_string();
        self.translate.config.endpoint = self.translate.endpoint.read(cx).text().trim().to_string();
        self.translate.config.api_key = self.translate.api_key.read(cx).text().trim().to_string();
        self.translate.config.model = self.translate.model.read(cx).text().trim().to_string();
    }

    fn save_translate_config(&mut self, cx: &mut Context<Self>) {
        self.sync_translate_inputs_into_config(cx);
        crate::translate::save_config(&self.translate.config);
        self.translate.saved_notice = true;
        self.translate.status = None;
        cx.notify();
    }

    fn apply_translate_preset(&mut self, url: &str, model: &str, cx: &mut Context<Self>) {
        self.translate.config.provider = TranslateProvider::OpenAiCompat;
        self.translate.config.endpoint = url.to_string();
        self.translate.config.model = model.to_string();
        self.translate
            .endpoint
            .update(cx, |i, cx| i.set(url.to_string(), usize::MAX, cx));
        self.translate
            .model
            .update(cx, |i, cx| i.set(model.to_string(), usize::MAX, cx));
        self.translate.saved_notice = false;
        cx.notify();
    }

    fn test_translate_connection(&mut self, cx: &mut Context<Self>) {
        if self.translate.testing {
            return;
        }
        self.sync_translate_inputs_into_config(cx);
        crate::translate::save_config(&self.translate.config);
        let cfg = self.translate.config.clone();
        self.translate.testing = true;
        self.translate.saved_notice = false;
        self.translate.status = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { crate::translate::test_config(&cfg) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.translate.testing = false;
                this.translate.status = Some(res);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn translation(&mut self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let provider = self.translate.config.provider;
        let target_lang = self.translate.config.target_lang.clone();
        let hover = t.hover;
        let selected_bg = t.selected;

        let provider_card = |id: &'static str,
                             title: SharedString,
                             desc: SharedString,
                             target: TranslateProvider,
                             cx: &mut Context<Self>| {
            let on = provider == target;
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(dp(10.))
                .px(dp(12.))
                .py(dp(10.))
                .rounded(dp(10.))
                .border_1()
                .border_color(if on { t.violet } else { t.border })
                .bg(if on { selected_bg } else { t.surface })
                .cursor_pointer()
                .when(!on, |d| d.hover(move |s| s.bg(hover)))
                .child(
                    div()
                        .flex_none()
                        .w(dp(14.))
                        .h(dp(14.))
                        .rounded(dp(99.))
                        .border_1()
                        .border_color(if on { t.violet } else { t.border })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(on, |d| {
                            d.child(div().w(dp(8.)).h(dp(8.)).rounded(dp(99.)).bg(t.violet))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(dp(2.))
                        .child(
                            div()
                                .text_size(dp(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text)
                                .child(title),
                        )
                        .child(div().text_size(dp(12.)).text_color(t.text3).child(desc)),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.translate.config.provider = target;
                    this.translate.saved_notice = false;
                    this.translate.status = None;
                    cx.notify();
                }))
        };

        let field_box = |label: SharedString, hint: SharedString, input: Entity<TextInput>| {
            div()
                .flex()
                .flex_col()
                .gap(dp(5.))
                .child(
                    div()
                        .text_size(dp(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text2)
                        .child(label),
                )
                .child(
                    div()
                        .px(dp(10.))
                        .py(dp(7.))
                        .rounded(dp(8.))
                        .bg(t.surface)
                        .border_1()
                        .border_color(t.border)
                        .child(input),
                )
                .when(!hint.is_empty(), |d| {
                    d.child(div().text_size(dp(11.5)).text_color(t.text3).child(hint))
                })
        };

        let preset_btn = |id: &'static str,
                          label: &'static str,
                          url: &'static str,
                          model: &'static str,
                          cx: &mut Context<Self>| {
            div()
                .id(id)
                .px(dp(8.))
                .py(dp(4.))
                .rounded(dp(6.))
                .border_1()
                .border_color(t.border)
                .bg(t.surface)
                .text_size(dp(12.))
                .text_color(t.text2)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.apply_translate_preset(url, model, cx);
                }))
        };

        let lang_pill =
            |id: &'static str, code: &'static str, label: &'static str, cx: &mut Context<Self>| {
                let on = target_lang == code;
                div()
                    .id(id)
                    .px(dp(10.))
                    .py(dp(5.))
                    .rounded(dp(7.))
                    .border_1()
                    .border_color(if on { t.violet } else { t.border })
                    .bg(if on { selected_bg } else { t.surface })
                    .text_size(dp(12.5))
                    .font_weight(if on {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if on { t.text } else { t.text2 })
                    .cursor_pointer()
                    .when(!on, |d| d.hover(move |s| s.bg(hover)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.translate.config.target_lang = code.to_string();
                        this.translate.saved_notice = false;
                        cx.notify();
                    }))
            };

        let show_app_id = matches!(
            provider,
            TranslateProvider::Baidu | TranslateProvider::Youdao
        );
        let show_endpoint = matches!(
            provider,
            TranslateProvider::DeepL | TranslateProvider::Google | TranslateProvider::OpenAiCompat
        );
        let show_key = matches!(
            provider,
            TranslateProvider::Baidu
                | TranslateProvider::Youdao
                | TranslateProvider::DeepL
                | TranslateProvider::OpenAiCompat
        );
        let show_model = provider == TranslateProvider::OpenAiCompat;

        let mut elements: Vec<AnyElement> = Vec::new();

        // Section 1: Dedicated machine translation APIs (+ optional AI)
        elements.push(
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(
                    div()
                        .text_size(dp(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text)
                        .child(t!("settings-translate-provider")),
                )
                .child(provider_card(
                    "tr-prov-baidu",
                    t!("settings-translate-baidu-title"),
                    t!("settings-translate-baidu-desc"),
                    TranslateProvider::Baidu,
                    cx,
                ))
                .child(provider_card(
                    "tr-prov-youdao",
                    t!("settings-translate-youdao-title"),
                    t!("settings-translate-youdao-desc"),
                    TranslateProvider::Youdao,
                    cx,
                ))
                .child(provider_card(
                    "tr-prov-deepl",
                    t!("settings-translate-deepl-title"),
                    t!("settings-translate-deepl-desc"),
                    TranslateProvider::DeepL,
                    cx,
                ))
                .child(provider_card(
                    "tr-prov-google",
                    t!("settings-translate-google-title"),
                    t!("settings-translate-google-desc"),
                    TranslateProvider::Google,
                    cx,
                ))
                .child(provider_card(
                    "tr-prov-openai",
                    t!("settings-translate-openai-title"),
                    t!("settings-translate-openai-desc"),
                    TranslateProvider::OpenAiCompat,
                    cx,
                ))
                .into_any_element(),
        );

        // Section 2: Credentials & endpoint configuration
        if show_app_id || show_endpoint || show_key || show_model {
            let mut card = div()
                .flex()
                .flex_col()
                .gap(dp(12.))
                .p(dp(14.))
                .rounded(dp(12.))
                .bg(t.hover)
                .border_1()
                .border_color(t.border);

            if provider == TranslateProvider::OpenAiCompat {
                card = card.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(dp(6.))
                        .child(
                            div()
                                .text_size(dp(12.))
                                .text_color(t.text3)
                                .child(t!("settings-translate-presets")),
                        )
                        .child(preset_btn(
                            "tr-pre-deepseek",
                            "DeepSeek",
                            "https://api.deepseek.com/v1",
                            "deepseek-chat",
                            cx,
                        ))
                        .child(preset_btn(
                            "tr-pre-silicon",
                            "硅基流动",
                            "https://api.siliconflow.cn/v1",
                            "Qwen/Qwen2.5-7B-Instruct",
                            cx,
                        ))
                        .child(preset_btn(
                            "tr-pre-zhipu",
                            "智谱 GLM",
                            "https://open.bigmodel.cn/api/paas/v4",
                            "glm-4-flash",
                            cx,
                        ))
                        .child(preset_btn(
                            "tr-pre-ollama",
                            "本地 Ollama",
                            "http://127.0.0.1:11434/v1",
                            "qwen2.5:7b",
                            cx,
                        )),
                );
            }

            if show_app_id {
                card = card.child(field_box(
                    t!("settings-translate-appid"),
                    if provider == TranslateProvider::Baidu {
                        t!("settings-translate-appid-baidu-hint")
                    } else {
                        t!("settings-translate-appid-youdao-hint")
                    },
                    self.translate.app_id.clone(),
                ));
            }
            if show_endpoint {
                let hint = match provider {
                    TranslateProvider::DeepL => t!("settings-translate-deepl-endpoint-hint"),
                    TranslateProvider::Google => t!("settings-translate-google-endpoint-hint"),
                    _ => t!("settings-translate-openai-endpoint-hint"),
                };
                card = card.child(field_box(
                    t!("settings-translate-endpoint"),
                    hint,
                    self.translate.endpoint.clone(),
                ));
            }
            if show_key {
                let key_label = if show_app_id {
                    t!("settings-translate-secret")
                } else {
                    t!("settings-translate-apikey")
                };
                card = card.child(field_box(
                    key_label,
                    t!("settings-translate-apikey-hint"),
                    self.translate.api_key.clone(),
                ));
            }
            if show_model {
                card = card.child(field_box(
                    t!("settings-translate-model"),
                    SharedString::default(),
                    self.translate.model.clone(),
                ));
            }

            elements.push(card.into_any_element());
        }

        // Section 3: Target language
        elements.push(
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(
                    div()
                        .text_size(dp(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text)
                        .child(t!("settings-translate-target")),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(dp(8.))
                        .child(lang_pill("tr-lang-zh", "zh-Hans", "简体中文", cx))
                        .child(lang_pill("tr-lang-zht", "zh-Hant", "繁體中文", cx))
                        .child(lang_pill("tr-lang-en", "en", "English", cx))
                        .child(lang_pill("tr-lang-ja", "ja", "日本語", cx)),
                )
                .into_any_element(),
        );

        // Section 4: Save & Test buttons + live status
        let testing = self.translate.testing;
        elements.push(
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(8.))
                        .child(
                            button(t, ButtonKind::Primary, &t!("settings-translate-save"), None)
                                .id("tr-save-btn")
                                .press_soft()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_translate_config(cx);
                                })),
                        )
                        .child(
                            button(
                                t,
                                ButtonKind::Secondary,
                                &if testing {
                                    t!("settings-translate-testing")
                                } else {
                                    t!("settings-translate-test")
                                },
                                None,
                            )
                            .id("tr-test-btn")
                            .press_soft()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.test_translate_connection(cx);
                            })),
                        )
                        .when(self.translate.saved_notice, |d| {
                            d.child(
                                div()
                                    .text_size(dp(12.5))
                                    .text_color(t.mint)
                                    .child(t!("settings-translate-saved")),
                            )
                        }),
                )
                .when_some(self.translate.status.as_ref(), |d, res| match res {
                    Ok(sample) => d.child(
                        div()
                            .px(dp(10.))
                            .py(dp(8.))
                            .rounded(dp(8.))
                            .bg(t.hover)
                            .text_size(dp(12.5))
                            .text_color(t.mint)
                            .child(t!("settings-translate-test-ok", sample = sample.clone())),
                    ),
                    Err(err) => d.child(
                        div()
                            .px(dp(10.))
                            .py(dp(8.))
                            .rounded(dp(8.))
                            .bg(t.hover)
                            .text_size(dp(12.5))
                            .text_color(t.error)
                            .child(err.clone()),
                    ),
                })
                .into_any_element(),
        );

        elements
    }
}
