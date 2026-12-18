use crate::theme::{apply_theme, badge, ACCENT_AMBER, ACCENT_BLUE, ACCENT_EMERALD, ACCENT_RED};
use arboard::Clipboard;
use chrono::Utc;
use eframe::egui::{self, ColorImage, RichText, ScrollArea, TextureHandle, TextureOptions};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use vision_translate_core::{
    capture_screen, run_ocr, run_translation, vision_translate_one_shot, AppConfig, CaptureRegion,
    HistoryEntry, HistoryStore, Language, OcrBackendChoice, OpenAiVoice, PreparedImage,
    SystemDiagnostics, TranslationDomain, TranslationRequest, TranslatorChoice, TtsBackendChoice,
    TtsController,
};

enum WorkerMessage {
    Completed {
        extracted_text: String,
        translated_text: String,
        ocr_badge: Option<String>,
        translator_badge: String,
        source_lang: Language,
        target_lang: Language,
        ocr_used_name: String,
        translator_used_name: String,
        auto_copy: bool,
    },
    Failed(String),
}

pub struct VisionTranslateApp {
    config: AppConfig,
    history: HistoryStore,
    tts: TtsController,

    source_text: String,
    translated_text: String,
    ocr_badge: Option<String>,
    translator_badge: Option<String>,
    status_text: String,
    status_is_error: bool,

    is_busy: bool,
    worker_rx: Option<Receiver<WorkerMessage>>,

    preview_texture: Option<TextureHandle>,
    preview_dimensions: Option<(u32, u32)>,
    show_preview: bool,

    show_settings: bool,
    show_history: bool,
    history_query: String,
    diagnostics: Option<SystemDiagnostics>,
}

impl VisionTranslateApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load();
        apply_theme(&cc.egui_ctx, config.dark_mode);
        let history = HistoryStore::load();

        Self {
            config,
            history,
            tts: TtsController::new(),
            source_text: String::new(),
            translated_text: String::new(),
            ocr_badge: None,
            translator_badge: None,
            status_text: "Ready — Press Ctrl+V to paste a screenshot, drop an image, or type text."
                .to_string(),
            status_is_error: false,
            is_busy: false,
            worker_rx: None,
            preview_texture: None,
            preview_dimensions: None,
            show_preview: true,
            show_settings: false,
            show_history: false,
            history_query: String::new(),
            diagnostics: None,
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_text = msg.into();
        self.status_is_error = is_error;
    }

    fn update_preview(&mut self, ctx: &egui::Context, img: &PreparedImage) {
        let color_img = ColorImage::from_rgba_unmultiplied(
            [img.width as usize, img.height as usize],
            &img.rgba_bytes,
        );
        self.preview_texture =
            Some(ctx.load_texture("ocr_preview", color_img, TextureOptions::LINEAR));
        self.preview_dimensions = Some((img.width, img.height));
        self.show_preview = true;
    }

    fn poll_worker(&mut self) {
        let msg = if let Some(rx) = &self.worker_rx {
            rx.try_recv().ok()
        } else {
            None
        };

        if let Some(msg) = msg {
            self.is_busy = false;
            self.worker_rx = None;
            match msg {
                WorkerMessage::Completed {
                    extracted_text,
                    translated_text,
                    ocr_badge,
                    translator_badge,
                    source_lang,
                    target_lang,
                    ocr_used_name,
                    translator_used_name,
                    auto_copy,
                } => {
                    self.source_text = extracted_text.clone();
                    self.translated_text = translated_text.clone();
                    if ocr_badge.is_some() {
                        self.ocr_badge = ocr_badge;
                    }
                    self.translator_badge = Some(translator_badge);

                    if auto_copy && !translated_text.is_empty() {
                        if let Ok(mut cb) = Clipboard::new() {
                            let _ = cb.set_text(translated_text.clone());
                        }
                    }

                    self.history.push(HistoryEntry {
                        timestamp: Utc::now(),
                        source_lang,
                        target_lang,
                        source_text: extracted_text,
                        translated_text,
                        ocr_backend: ocr_used_name,
                        translator: translator_used_name,
                    });
                    let _ = self.history.save();
                    self.set_status("Completed successfully.", false);
                }
                WorkerMessage::Failed(err) => {
                    self.set_status(err, true);
                }
            }
        }
    }

    fn dispatch_image_pipeline(&mut self, ctx: &egui::Context, img: PreparedImage) {
        if self.is_busy {
            return;
        }
        self.update_preview(ctx, &img);
        self.is_busy = true;
        self.set_status("Running OCR and translation...", false);

        let cfg = self.config.clone();
        let ctx_clone = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let result = execute_image_job(&img, &cfg);
            let _ = tx.send(result);
            ctx_clone.request_repaint();
        });
    }

    fn dispatch_text_translation(&mut self, ctx: &egui::Context) {
        if self.is_busy {
            return;
        }
        let text = self.source_text.trim().to_string();
        if text.is_empty() {
            self.set_status("Enter or extract some text first.", true);
            return;
        }

        self.is_busy = true;
        self.set_status("Translating text...", false);

        let cfg = self.config.clone();
        let ctx_clone = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let msg = match run_translation(
                &TranslationRequest {
                    text: text.clone(),
                    source: cfg.source_lang,
                    target: cfg.target_lang,
                    domain: cfg.domain,
                },
                &cfg,
            ) {
                Ok(res) => WorkerMessage::Completed {
                    extracted_text: text,
                    translated_text: res.translated_text,
                    ocr_badge: None,
                    translator_badge: format!("{} ({} ms)", res.provider_used, res.duration_ms),
                    source_lang: cfg.source_lang,
                    target_lang: cfg.target_lang,
                    ocr_used_name: "Manual Text".to_string(),
                    translator_used_name: res.provider_used,
                    auto_copy: cfg.auto_copy_result,
                },
                Err(err) => WorkerMessage::Failed(err.to_string()),
            };
            let _ = tx.send(msg);
            ctx_clone.request_repaint();
        });
    }

    fn handle_paste(&mut self, ctx: &egui::Context) {
        let Ok(mut clipboard) = Clipboard::new() else {
            self.set_status("Unable to access system clipboard.", true);
            return;
        };

        if let Ok(img_data) = clipboard.get_image() {
            match PreparedImage::prepare_from_rgba(
                img_data.width as u32,
                img_data.height as u32,
                img_data.bytes.as_ref(),
                self.config.upscale_small_images,
            ) {
                Ok(prepared) => self.dispatch_image_pipeline(ctx, prepared),
                Err(err) => self.set_status(err.to_string(), true),
            }
            return;
        }

        if let Ok(text) = clipboard.get_text() {
            if !text.trim().is_empty() {
                self.source_text = text;
                self.preview_texture = None;
                self.preview_dimensions = None;
                self.ocr_badge = None;
                if self.config.auto_translate_on_paste {
                    self.dispatch_text_translation(ctx);
                } else {
                    self.set_status("Text pasted from clipboard.", false);
                }
                return;
            }
        }

        self.set_status("Clipboard does not contain an image or text.", true);
    }

    fn handle_image_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        match PreparedImage::prepare_from_path(&path, self.config.upscale_small_images) {
            Ok(prepared) => self.dispatch_image_pipeline(ctx, prepared),
            Err(err) => self.set_status(err.to_string(), true),
        }
    }

    fn handle_capture_screen(&mut self, ctx: &egui::Context) {
        let region = if self.config.capture_region.trim().is_empty() {
            None
        } else {
            match CaptureRegion::parse(&self.config.capture_region) {
                Ok(r) => Some(r),
                Err(err) => {
                    self.set_status(err.to_string(), true);
                    return;
                }
            }
        };

        match capture_screen(region, self.config.upscale_small_images) {
            Ok(prepared) => self.dispatch_image_pipeline(ctx, prepared),
            Err(err) => self.set_status(err.to_string(), true),
        }
    }

    fn swap_languages(&mut self) {
        if self.config.source_lang == Language::Auto {
            return;
        }
        std::mem::swap(&mut self.config.source_lang, &mut self.config.target_lang);
        let _ = self.config.save();
    }

    fn render_top_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("VisionTranslate")
                    .size(20.0)
                    .strong()
                    .color(ACCENT_BLUE),
            );
            badge(ui, "v2.2 Rust", ACCENT_EMERALD);
            ui.separator();

            egui::ComboBox::from_id_salt("source_lang_combo")
                .selected_text(self.config.source_lang.display_name())
                .width(135.0)
                .show_ui(ui, |ui| {
                    for &lang in Language::all_sources() {
                        if ui
                            .selectable_value(
                                &mut self.config.source_lang,
                                lang,
                                lang.display_name(),
                            )
                            .changed()
                        {
                            let _ = self.config.save();
                        }
                    }
                });

            let can_swap = self.config.source_lang != Language::Auto;
            if ui
                .add_enabled(can_swap, egui::Button::new("⇄"))
                .on_hover_text("Swap source & target languages")
                .clicked()
            {
                self.swap_languages();
            }

            egui::ComboBox::from_id_salt("target_lang_combo")
                .selected_text(self.config.target_lang.display_name())
                .width(135.0)
                .show_ui(ui, |ui| {
                    for &lang in Language::all_targets() {
                        if ui
                            .selectable_value(
                                &mut self.config.target_lang,
                                lang,
                                lang.display_name(),
                            )
                            .changed()
                        {
                            let _ = self.config.save();
                        }
                    }
                });

            egui::ComboBox::from_id_salt("domain_combo")
                .selected_text(self.config.domain.display_name())
                .width(120.0)
                .show_ui(ui, |ui| {
                    for &dom in TranslationDomain::all() {
                        if ui
                            .selectable_value(&mut self.config.domain, dom, dom.display_name())
                            .changed()
                        {
                            let _ = self.config.save();
                        }
                    }
                });

            ui.separator();

            if ui
                .add_enabled(
                    !self.is_busy,
                    egui::Button::new(RichText::new("📋 Paste (Ctrl+V)").strong()),
                )
                .clicked()
            {
                self.handle_paste(ctx);
            }

            if ui
                .add_enabled(!self.is_busy, egui::Button::new("📸 Capture Screen"))
                .on_hover_text("Capture the full screen or configured region from Settings")
                .clicked()
            {
                self.handle_capture_screen(ctx);
            }

            #[cfg(any(target_os = "windows", target_os = "macos"))]
            if ui
                .add_enabled(!self.is_busy, egui::Button::new("📂 Open Image"))
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "webp"])
                    .pick_file()
                {
                    self.handle_image_path(ctx, path);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let theme_label = if self.config.dark_mode { "☀" } else { "🌙" };
                if ui
                    .button(theme_label)
                    .on_hover_text("Toggle Dark / Light mode")
                    .clicked()
                {
                    self.config.dark_mode = !self.config.dark_mode;
                    apply_theme(ctx, self.config.dark_mode);
                    let _ = self.config.save();
                }

                if ui
                    .selectable_label(self.show_settings, "⚙ Settings")
                    .clicked()
                {
                    self.show_settings = !self.show_settings;
                    if self.show_settings && self.diagnostics.is_none() {
                        self.diagnostics = Some(SystemDiagnostics::collect(&self.config));
                    }
                }

                if ui
                    .selectable_label(self.show_history, "🕒 History")
                    .clicked()
                {
                    self.show_history = !self.show_history;
                }
            });
        });
    }

    fn render_preview(&mut self, ui: &mut egui::Ui) {
        let Some((tex_id, size)) = self
            .preview_texture
            .as_ref()
            .map(|t| (t.id(), t.size_vec2()))
        else {
            return;
        };

        ui.add_space(6.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                let dims = self
                    .preview_dimensions
                    .map(|(w, h)| format!("{w}x{h} px"))
                    .unwrap_or_default();
                ui.label(RichText::new(format!("Captured Image ({dims})")).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✕ Clear Image").clicked() {
                        self.preview_texture = None;
                        self.preview_dimensions = None;
                    }
                    let toggle = if self.show_preview { "Hide" } else { "Show" };
                    if ui.small_button(toggle).clicked() {
                        self.show_preview = !self.show_preview;
                    }
                });
            });

            if self.show_preview {
                let max_w = ui.available_width().min(560.0);
                let max_h = 150.0;
                let scale = (max_w / size.x).min(max_h / size.y).min(1.0);
                ui.image((tex_id, size * scale));
            }
        });
    }

    fn render_source_panel(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Source / Extracted Text").strong().size(15.0));
                if let Some(ocr) = &self.ocr_badge {
                    badge(ui, ocr, ACCENT_BLUE);
                }
            });
            ui.add_space(6.0);

            let editor_height = (ui.available_height() - 44.0).max(180.0);
            ScrollArea::vertical()
                .id_salt("source_scroll")
                .max_height(editor_height)
                .show(ui, |ui| {
                    ui.add_sized(
                        [ui.available_width(), editor_height],
                        egui::TextEdit::multiline(&mut self.source_text)
                            .hint_text("Paste a screenshot (Ctrl+V), drag & drop an image, or type text here...")
                            .font(egui::TextStyle::Body),
                    );
                });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.is_busy,
                        egui::Button::new(RichText::new("⚡ Translate ->").strong()),
                    )
                    .clicked()
                {
                    self.dispatch_text_translation(ctx);
                }

                if ui.button("📋 Copy").clicked() {
                    if let Ok(mut cb) = Clipboard::new() {
                        let _ = cb.set_text(self.source_text.clone());
                        self.set_status("Source text copied to clipboard.", false);
                    }
                }

                if ui.button("🔊 Speak").clicked() {
                    if let Err(err) = self.tts.speak_with_config(
                        &self.source_text,
                        self.config.source_lang,
                        &self.config,
                    ) {
                        self.set_status(err.to_string(), true);
                    }
                }

                if ui.button("🗑 Clear").clicked() {
                    self.source_text.clear();
                    self.translated_text.clear();
                    self.ocr_badge = None;
                    self.translator_badge = None;
                }
            });
        });
    }

    fn render_target_panel(&mut self, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Translation").strong().size(15.0));
                if let Some(provider) = &self.translator_badge {
                    badge(ui, provider, ACCENT_EMERALD);
                }
            });
            ui.add_space(6.0);

            let editor_height = (ui.available_height() - 44.0).max(180.0);
            ScrollArea::vertical()
                .id_salt("target_scroll")
                .max_height(editor_height)
                .show(ui, |ui| {
                    ui.add_sized(
                        [ui.available_width(), editor_height],
                        egui::TextEdit::multiline(&mut self.translated_text)
                            .hint_text("Translation output will appear here...")
                            .font(egui::TextStyle::Body),
                    );
                });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("📋 Copy Translation").clicked() {
                    if let Ok(mut cb) = Clipboard::new() {
                        let _ = cb.set_text(self.translated_text.clone());
                        self.set_status("Translation copied to clipboard.", false);
                    }
                }

                if ui.button("🔊 Speak").clicked() {
                    if let Err(err) = self.tts.speak_with_config(
                        &self.translated_text,
                        self.config.target_lang,
                        &self.config,
                    ) {
                        self.set_status(err.to_string(), true);
                    }
                }

                if self.tts.is_speaking() && ui.button("⏹ Stop Audio").clicked() {
                    self.tts.stop();
                }
            });
        });
    }

    fn render_settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        egui::Window::new("⚙ Settings & System Diagnostics")
            .open(&mut open)
            .default_width(500.0)
            .resizable(true)
            .show(ctx, |ui| {
                ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
                    ui.heading("OCR & Translation Engines");
                    ui.add_space(4.0);

                    egui::Grid::new("settings_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("OCR Engine:");
                            egui::ComboBox::from_id_salt("cfg_ocr")
                                .selected_text(self.config.ocr_backend.display_name())
                                .width(270.0)
                                .show_ui(ui, |ui| {
                                    for &choice in OcrBackendChoice::all() {
                                        ui.selectable_value(
                                            &mut self.config.ocr_backend,
                                            choice,
                                            choice.display_name(),
                                        );
                                    }
                                });
                            ui.end_row();

                            ui.label("Translator:");
                            egui::ComboBox::from_id_salt("cfg_translator")
                                .selected_text(self.config.translator.display_name())
                                .width(270.0)
                                .show_ui(ui, |ui| {
                                    for &choice in TranslatorChoice::all() {
                                        ui.selectable_value(
                                            &mut self.config.translator,
                                            choice,
                                            choice.display_name(),
                                        );
                                    }
                                });
                            ui.end_row();

                            ui.label("OpenAI API Key:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.config.openai_api_key)
                                    .password(true)
                                    .hint_text("sk-... (or set OPENAI_API_KEY env var)")
                                    .desired_width(270.0),
                            );
                            ui.end_row();

                            ui.label("OpenAI Model:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.config.openai_model)
                                    .desired_width(270.0),
                            );
                            ui.end_row();

                            ui.label("OpenAI Base URL:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.config.openai_base_url)
                                    .desired_width(270.0),
                            );
                            ui.end_row();

                            ui.label("Tesseract Path (opt):");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.config.tesseract_path)
                                    .hint_text("Auto-detected if empty")
                                    .desired_width(270.0),
                            );
                            ui.end_row();

                            ui.label("Capture Region (opt):");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.config.capture_region)
                                    .hint_text("x,y,width,height (empty = full screen)")
                                    .desired_width(270.0),
                            );
                            ui.end_row();
                        });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.heading("Voice & Text-to-Speech");
                    ui.add_space(4.0);

                    egui::Grid::new("tts_settings_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Voice Engine:");
                            egui::ComboBox::from_id_salt("cfg_tts_backend")
                                .selected_text(self.config.tts_backend.display_name())
                                .width(270.0)
                                .show_ui(ui, |ui| {
                                    for &choice in TtsBackendChoice::all() {
                                        ui.selectable_value(
                                            &mut self.config.tts_backend,
                                            choice,
                                            choice.display_name(),
                                        );
                                    }
                                });
                            ui.end_row();

                            ui.label("OpenAI Voice:");
                            egui::ComboBox::from_id_salt("cfg_openai_voice")
                                .selected_text(self.config.openai_tts_voice.display_name())
                                .width(270.0)
                                .show_ui(ui, |ui| {
                                    for &voice in OpenAiVoice::all() {
                                        ui.selectable_value(
                                            &mut self.config.openai_tts_voice,
                                            voice,
                                            voice.display_name(),
                                        );
                                    }
                                });
                            ui.end_row();

                            ui.label("Speech Speed:");
                            ui.add(
                                egui::Slider::new(&mut self.config.tts_speed_percent, 75..=150)
                                    .suffix("%"),
                            );
                            ui.end_row();

                            ui.label("Volume:");
                            ui.add(
                                egui::Slider::new(&mut self.config.tts_volume_percent, 10..=100)
                                    .suffix("%"),
                            );
                            ui.end_row();
                        });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("🔊 Test Turkish Voice").clicked() {
                            if let Err(err) = self.tts.speak_with_config(
                                "Merhaba, yeni doğal ses motoru çok daha akıcı konuşuyor.",
                                Language::Turkish,
                                &self.config,
                            ) {
                                self.set_status(err.to_string(), true);
                            }
                        }
                        if ui.button("🔊 Test English Voice").clicked() {
                            if let Err(err) = self.tts.speak_with_config(
                                "Hello, the new neural voice sounds clear and natural.",
                                Language::English,
                                &self.config,
                            ) {
                                self.set_status(err.to_string(), true);
                            }
                        }
                        if self.tts.is_speaking() && ui.button("⏹ Stop").clicked() {
                            self.tts.stop();
                        }
                    });

                    ui.add_space(8.0);
                    ui.checkbox(
                        &mut self.config.auto_translate_on_paste,
                        "Auto-translate immediately on Ctrl+V paste",
                    );
                    ui.checkbox(
                        &mut self.config.auto_copy_result,
                        "Auto-copy translation result to clipboard",
                    );
                    ui.checkbox(
                        &mut self.config.upscale_small_images,
                        "Upscale small captures (2x) for sharper UI/game OCR",
                    );

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("💾 Save Settings").clicked() {
                            match self.config.save() {
                                Ok(_) => self.set_status("Settings saved.", false),
                                Err(err) => self.set_status(err.to_string(), true),
                            }
                        }
                        if ui.button("🔍 Refresh Diagnostics").clicked() {
                            self.diagnostics = Some(SystemDiagnostics::collect(&self.config));
                        }
                    });

                    if let Some(diag) = &self.diagnostics {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.heading("Local Environment Status");
                        ui.label(format!("OS: {}", diag.os));
                        ui.label(format!(
                            "Windows Native OCR: {}",
                            if diag.windows_native_ocr_available {
                                format!("Available ({})", diag.windows_ocr_languages.join(", "))
                            } else {
                                "Unavailable".to_string()
                            }
                        ));
                        ui.label(format!(
                            "Tesseract OCR: {}",
                            if diag.tesseract_available {
                                diag.tesseract_version.clone().unwrap_or_default()
                            } else {
                                "Not installed (optional)".to_string()
                            }
                        ));
                        ui.label(format!(
                            "OpenAI Key: {}",
                            if diag.openai_key_configured {
                                "Configured"
                            } else {
                                "Not configured (optional)"
                            }
                        ));
                        ui.label(format!(
                            "Text-to-Speech: {}",
                            if diag.tts_available {
                                "Ready"
                            } else {
                                "Unavailable"
                            }
                        ));
                    }
                });
            });
        self.show_settings = open;
    }

    fn render_history_window(&mut self, ctx: &egui::Context) {
        if !self.show_history {
            return;
        }
        let mut open = self.show_history;
        egui::Window::new("🕒 Translation History")
            .open(&mut open)
            .default_width(520.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.history_query)
                            .hint_text("Search history...")
                            .desired_width(240.0),
                    );
                    if ui.button("📋 Export Markdown").clicked() {
                        if let Ok(mut cb) = Clipboard::new() {
                            let _ = cb.set_text(self.history.export_markdown());
                            self.set_status("History exported as Markdown to clipboard.", false);
                        }
                    }
                    if ui.button("🗑 Clear").clicked() {
                        self.history.clear();
                        let _ = self.history.save();
                    }
                });
                ui.separator();

                let q = self.history_query.trim().to_ascii_lowercase();
                let mut selected_entry: Option<HistoryEntry> = None;

                ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for entry in &self.history.entries {
                        if !q.is_empty()
                            && !entry.source_text.to_ascii_lowercase().contains(&q)
                            && !entry.translated_text.to_ascii_lowercase().contains(&q)
                        {
                            continue;
                        }
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} -> {}",
                                        entry.source_lang.code(),
                                        entry.target_lang.code()
                                    ))
                                    .strong()
                                    .color(ACCENT_BLUE),
                                );
                                ui.label(
                                    RichText::new(
                                        entry.timestamp.format("%Y-%m-%d %H:%M").to_string(),
                                    )
                                    .weak()
                                    .size(11.5),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Load").clicked() {
                                            selected_entry = Some(entry.clone());
                                        }
                                    },
                                );
                            });
                            ui.label(truncate_preview(&entry.source_text, 110));
                            ui.label(
                                RichText::new(truncate_preview(&entry.translated_text, 110))
                                    .color(ACCENT_EMERALD),
                            );
                        });
                        ui.add_space(4.0);
                    }
                });

                if let Some(entry) = selected_entry {
                    self.source_text = entry.source_text;
                    self.translated_text = entry.translated_text;
                    self.ocr_badge = Some(entry.ocr_backend);
                    self.translator_badge = Some(entry.translator);
                }
            });
        self.show_history = open;
    }
}

impl eframe::App for VisionTranslateApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        if let Some(tts_err) = self.tts.take_last_error() {
            self.set_status(tts_err, true);
        }

        // Handle drag-and-drop image files anywhere on the window.
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.into_iter().next() {
            if let Some(path) = file.path {
                self.handle_image_path(ctx, path);
            }
        }

        // Handle global Ctrl+V when not actively typing inside a text input.
        let paste_pressed = !ctx.wants_keyboard_input()
            && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::V));
        if paste_pressed {
            self.handle_paste(ctx);
        }

        egui::TopBottomPanel::top("top_toolbar")
            .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(10.0))
            .show(ctx, |ui| {
                self.render_top_bar(ctx, ui);
            });

        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.is_busy {
                        ui.spinner();
                        badge(ui, "Working...", ACCENT_AMBER);
                    }
                    let color = if self.status_is_error {
                        ACCENT_RED
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.label(RichText::new(&self.status_text).color(color));
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(12.0))
            .show(ctx, |ui| {
                self.render_preview(ui);
                ui.add_space(6.0);

                if ui.available_width() >= 700.0 {
                    ui.columns(2, |cols| {
                        self.render_source_panel(ctx, &mut cols[0]);
                        self.render_target_panel(&mut cols[1]);
                    });
                } else {
                    self.render_source_panel(ctx, ui);
                    ui.add_space(8.0);
                    self.render_target_panel(ui);
                }
            });

        self.render_settings_window(ctx);
        self.render_history_window(ctx);
    }
}

fn execute_image_job(img: &PreparedImage, cfg: &AppConfig) -> WorkerMessage {
    if cfg.ocr_backend == OcrBackendChoice::OpenAiVision
        && cfg.translator == TranslatorChoice::OpenAiLlm
    {
        return match vision_translate_one_shot(
            img,
            cfg.source_lang,
            cfg.target_lang,
            cfg.domain,
            cfg,
        ) {
            Ok(res) => WorkerMessage::Completed {
                extracted_text: res.extracted_text,
                translated_text: res.translated_text,
                ocr_badge: Some(format!("{} ({} ms)", res.provider_used, res.duration_ms)),
                translator_badge: "One-Shot Vision".to_string(),
                source_lang: cfg.source_lang,
                target_lang: cfg.target_lang,
                ocr_used_name: res.provider_used.clone(),
                translator_used_name: res.provider_used,
                auto_copy: cfg.auto_copy_result,
            },
            Err(err) => WorkerMessage::Failed(err.to_string()),
        };
    }

    let ocr = match run_ocr(img, cfg.source_lang, cfg) {
        Ok(res) => res,
        Err(err) => return WorkerMessage::Failed(err.to_string()),
    };

    if ocr.text.trim().is_empty() {
        return WorkerMessage::Failed("No text detected in the image.".to_string());
    }

    match run_translation(
        &TranslationRequest {
            text: ocr.text.clone(),
            source: cfg.source_lang,
            target: cfg.target_lang,
            domain: cfg.domain,
        },
        cfg,
    ) {
        Ok(tr) => WorkerMessage::Completed {
            extracted_text: ocr.text,
            translated_text: tr.translated_text,
            ocr_badge: Some(format!("{} ({} ms)", ocr.backend_used, ocr.duration_ms)),
            translator_badge: format!("{} ({} ms)", tr.provider_used, tr.duration_ms),
            source_lang: cfg.source_lang,
            target_lang: cfg.target_lang,
            ocr_used_name: ocr.backend_used,
            translator_used_name: tr.provider_used,
            auto_copy: cfg.auto_copy_result,
        },
        Err(err) => WorkerMessage::Failed(err.to_string()),
    }
}

fn truncate_preview(text: &str, max_chars: usize) -> String {
    let single_line = text.replace('\n', " ");
    if single_line.chars().count() <= max_chars {
        single_line
    } else {
        let mut s: String = single_line.chars().take(max_chars).collect();
        s.push_str("...");
        s
    }
}
