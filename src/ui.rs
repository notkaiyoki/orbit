//! Orbit UI — a modern, minimalist dark interface.

use crate::config::{CaptureMode, Config, FinishAction, ResizePreset, TargetFps};
use crate::recorder::Recorder;
use std::path::PathBuf;

// Palette (shadcn zinc dark, electric-blue accent).
const BG: egui::Color32 = egui::Color32::from_rgb(0, 0, 0);
const SURFACE: egui::Color32 = egui::Color32::from_rgb(10, 10, 12);
const SURFACE_2: egui::Color32 = egui::Color32::from_rgb(18, 18, 22);
const BORDER: egui::Color32 = egui::Color32::from_rgb(40, 40, 46);
const TEXT: egui::Color32 = egui::Color32::from_rgb(244, 244, 245);
const MUTED: egui::Color32 = egui::Color32::from_rgb(150, 150, 160);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(59, 91, 255);
const RED: egui::Color32 = egui::Color32::from_rgb(239, 68, 68);

/// Apply the Orbit dark theme to the egui context.
pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BG;
    visuals.faint_bg_color = SURFACE;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.0f32, ACCENT);
    visuals.hyperlink_color = ACCENT;

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = SURFACE_2;
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0f32, TEXT);
    w.noninteractive.rounding = egui::Rounding::same(8.0);
    w.inactive.bg_fill = SURFACE_2;
    w.inactive.fg_stroke = egui::Stroke::new(1.0f32, TEXT);
    w.inactive.rounding = egui::Rounding::same(8.0);
    w.inactive.weak_bg_fill = SURFACE_2;
    w.hovered.bg_fill = egui::Color32::from_rgb(30, 30, 38);
    w.hovered.fg_stroke = egui::Stroke::new(1.0f32, TEXT);
    w.hovered.rounding = egui::Rounding::same(8.0);
    w.hovered.weak_bg_fill = egui::Color32::from_rgb(30, 30, 38);
    w.active.bg_fill = egui::Color32::from_rgb(36, 36, 46);
    w.active.fg_stroke = egui::Stroke::new(1.0f32, TEXT);
    w.active.rounding = egui::Rounding::same(8.0);
    w.open.bg_fill = egui::Color32::from_rgb(30, 30, 38);
    w.open.rounding = egui::Rounding::same(8.0);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.interact_size.y = 32.0;
    ctx.set_style(style);
}

/// The main application state.
pub struct OrbitApp {
    config: Config,
    config_path: PathBuf,
    recorder: Recorder,
    status: String,
    show_settings: bool,
    settings_tab: SettingsTab,
    windows: Vec<(isize, String, u32)>,
    monitors: Vec<String>,
    logo: Option<egui::TextureHandle>,
    update: Option<crate::updater::Update>,
    update_rx: Option<std::sync::mpsc::Receiver<Option<crate::updater::Update>>>,
}

#[derive(PartialEq, Clone, Copy)]
enum SettingsTab {
    Capture,
    Record,
    Sound,
    Hotkeys,
    Save,
}

impl OrbitApp {
    pub fn new(config: Config, config_path: PathBuf) -> Self {
        let windows = crate::capture::enumerate_windows();
        let monitors = crate::capture::enumerate_monitors();
        let recorder = Recorder::new(config.clone());

        // Kick off the update check in the background.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = crate::updater::check_for_update().ok().flatten();
            let _ = tx.send(result);
        });

        Self {
            config,
            config_path,
            recorder,
            status: "Ready".to_string(),
            show_settings: false,
            settings_tab: SettingsTab::Capture,
            windows,
            monitors,
            logo: None,
            update: None,
            update_rx: Some(rx),
        }
    }

    fn save_config(&self) {
        let _ = self.config.save(&self.config_path);
    }

    /// Load the logo texture once.
    fn ensure_logo(&mut self, ctx: &egui::Context) {
        if self.logo.is_none() {
            let bytes = include_bytes!("logo.ico");
            if let Some(rgba) = crate::decode_icon_rgba(bytes) {
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [rgba.0 as usize, rgba.1 as usize],
                    &rgba.2,
                );
                self.logo = Some(ctx.load_texture("orbit-logo", color_image, egui::TextureOptions::LINEAR));
            }
        }
    }
}

impl eframe::App for OrbitApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ensure_logo(ctx);

        // Poll the update-check result.
        if let Some(rx) = &self.update_rx {
            if let Ok(result) = rx.try_recv() {
                self.update = result;
                self.update_rx = None;
            }
        }

        // Auto-stop on time limit.
        if self.recorder.is_recording() && self.recorder.time_limit_reached() {
            match self.recorder.stop() {
                Ok(path) => self.status = format!("Saved: {}", path.display()),
                Err(e) => self.status = format!("Error: {e}"),
            }
        }

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            self.header(ui);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(update) = self.update.clone() {
                self.update_banner(ui, &update);
                ui.add_space(8.0);
            }
            self.control_bar(ui);
            ui.add_space(10.0);
            if self.show_settings {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.settings_panel(ui);
                });
            }
        });

        if self.recorder.is_recording() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}

impl OrbitApp {
    fn header(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            if let Some(logo) = &self.logo {
                ui.image((logo.id(), egui::vec2(28.0, 28.0)));
                ui.add_space(10.0);
            }
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Orbit").size(20.0).strong().color(TEXT));
                ui.label(
                    egui::RichText::new("screen recorder")
                        .size(11.0)
                        .color(MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let settings_btn = egui::Button::new(
                    egui::RichText::new(if self.show_settings { "✕" } else { "⚙" }).size(16.0),
                )
                .fill(SURFACE_2)
                .stroke(egui::Stroke::new(1.0f32, BORDER))
                .rounding(egui::Rounding::same(8.0));
                if ui.add(settings_btn).clicked() {
                    self.show_settings = !self.show_settings;
                }
                ui.add_space(14.0);
            });
        });
        ui.add_space(10.0);
        ui.separator();
    }

    fn update_banner(&mut self, ui: &mut egui::Ui, update: &crate::updater::Update) {
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(20, 24, 40))
            .stroke(egui::Stroke::new(1.0f32, ACCENT))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Update available: v{}", update.version))
                            .strong()
                            .color(TEXT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Download").clicked() {
                            if !update.download_url.is_empty() {
                                let _ = open::that(&update.download_url);
                            }
                        }
                    });
                });
                if !update.notes.is_empty() {
                    ui.label(
                        egui::RichText::new(&update.notes)
                            .size(11.0)
                            .color(MUTED),
                    );
                }
            });
    }

    fn control_bar(&mut self, ui: &mut egui::Ui) {
        let recording = self.recorder.is_recording();
        let paused = self.recorder.is_paused();

        egui::Frame::none()
            .fill(SURFACE)
            .stroke(egui::Stroke::new(1.0f32, BORDER))
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                // Big record / stop button.
                if recording {
                    let stop_btn = egui::Button::new(
                        egui::RichText::new("■  Stop").size(15.0).strong().color(egui::Color32::WHITE),
                    )
                    .fill(RED)
                    .rounding(egui::Rounding::same(10.0))
                    .min_size(egui::vec2(ui.available_width(), 44.0));
                    if ui.add(stop_btn).clicked() {
                        match self.recorder.stop() {
                            Ok(path) => self.status = format!("Saved: {}", path.display()),
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                } else {
                    let rec_btn = egui::Button::new(
                        egui::RichText::new("●  Record").size(15.0).strong().color(egui::Color32::WHITE),
                    )
                    .fill(ACCENT)
                    .rounding(egui::Rounding::same(10.0))
                    .min_size(egui::vec2(ui.available_width(), 44.0));
                    if ui.add(rec_btn).clicked() {
                        match self.recorder.start() {
                            Ok(path) => self.status = format!("Recording → {}", path.display()),
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }

                ui.add_space(10.0);

                // Secondary controls.
                ui.horizontal(|ui| {
                    if recording {
                        let pause_label = if paused { "▶ Resume" } else { "⏸ Pause" };
                        if ui.button(pause_label).clicked() {
                            self.recorder.set_paused(!paused);
                        }
                        if ui.button("🎤 Mic").clicked() {
                            self.recorder.toggle_mic_mute();
                        }
                        if ui.button("🔊 Sys").clicked() {
                            self.recorder.toggle_system_mute();
                        }
                    } else {
                        // Target picker.
                        let mode = self.config.capture.mode;
                        egui::ComboBox::from_id_salt("quick_target")
                            .selected_text(mode_label(mode))
                            .width(ui.available_width() - 8.0)
                            .show_ui(ui, |ui| {
                                for m in [
                                    CaptureMode::FullScreen,
                                    CaptureMode::Region,
                                    CaptureMode::Window,
                                    CaptureMode::Game,
                                    CaptureMode::AudioOnly,
                                ] {
                                    ui.selectable_value(&mut self.config.capture.mode, m, mode_label(m));
                                }
                            });
                    }
                });

                ui.add_space(10.0);

                // Status line.
                ui.horizontal(|ui| {
                    if recording {
                        let dot = if paused { MUTED } else { RED };
                        ui.colored_label(dot, "●");
                        ui.label(
                            egui::RichText::new(format!("REC  {}", format_duration(self.recorder.elapsed())))
                                .strong()
                                .color(TEXT),
                        );
                    } else {
                        ui.label(egui::RichText::new(&self.status).color(MUTED));
                    }
                });
            });
    }

    fn settings_panel(&mut self, ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(SURFACE)
            .stroke(egui::Stroke::new(1.0f32, BORDER))
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                // Tab bar.
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (SettingsTab::Capture, "Capture"),
                        (SettingsTab::Record, "Record"),
                        (SettingsTab::Sound, "Sound"),
                        (SettingsTab::Hotkeys, "Hotkeys"),
                        (SettingsTab::Save, "Save"),
                    ] {
                        let selected = self.settings_tab == tab;
                        let text = if selected {
                            egui::RichText::new(label).color(ACCENT).strong()
                        } else {
                            egui::RichText::new(label).color(MUTED)
                        };
                        if ui.selectable_label(selected, text).clicked() {
                            self.settings_tab = tab;
                        }
                    }
                });
                ui.separator();
                ui.add_space(6.0);

                match self.settings_tab {
                    SettingsTab::Capture => self.capture_settings(ui),
                    SettingsTab::Record => self.record_settings(ui),
                    SettingsTab::Sound => self.sound_settings(ui),
                    SettingsTab::Hotkeys => self.hotkeys_settings(ui),
                    SettingsTab::Save => self.save_settings(ui),
                }
            });
    }

    fn capture_settings(&mut self, ui: &mut egui::Ui) {
        let mut mode = self.config.capture.mode;
        ui.horizontal(|ui| {
            ui.label("Mode");
            egui::ComboBox::from_id_salt("capture_mode")
                .selected_text(mode_label(mode))
                .show_ui(ui, |ui| {
                    for m in [
                        CaptureMode::FullScreen,
                        CaptureMode::Region,
                        CaptureMode::Window,
                        CaptureMode::Game,
                        CaptureMode::AudioOnly,
                    ] {
                        ui.selectable_value(&mut mode, m, mode_label(m));
                    }
                });
        });
        self.config.capture.mode = mode;

        if mode == CaptureMode::Window {
            ui.horizontal(|ui| {
                ui.label("Window");
                let current = self
                    .windows
                    .iter()
                    .find(|(hwnd, _, _)| *hwnd == self.config.capture.window_hwnd)
                    .map(|(_, t, _)| t.clone())
                    .unwrap_or_else(|| "Select…".to_string());
                egui::ComboBox::from_id_salt("window_picker")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (hwnd, title, _pid) in &self.windows {
                            if ui.selectable_label(false, title).clicked() {
                                self.config.capture.window_hwnd = *hwnd;
                                self.config.capture.window_title = title.clone();
                            }
                        }
                    });
            });
            ui.checkbox(&mut self.config.capture.record_app_audio_only, "App audio only");
        }

        if mode == CaptureMode::FullScreen || mode == CaptureMode::Game || mode == CaptureMode::Region {
            ui.horizontal(|ui| {
                ui.label("Monitor");
                let idx = self.config.capture.monitor_index.saturating_sub(1);
                let current = self
                    .monitors
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| "Primary".to_string());
                egui::ComboBox::from_id_salt("monitor_picker")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (i, name) in self.monitors.iter().enumerate() {
                            if ui.selectable_label(false, name).clicked() {
                                self.config.capture.monitor_index = i + 1;
                            }
                        }
                    });
            });
        }

        ui.add_space(4.0);
        if ui.button("↻ Refresh windows").clicked() {
            self.windows = crate::capture::enumerate_windows();
            self.monitors = crate::capture::enumerate_monitors();
        }
    }

    fn record_settings(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.config.record.include_cursor, "Record cursor");
        ui.checkbox(
            &mut self.config.record.even_resolution_clamp,
            "Clamp to even resolution",
        );
        ui.checkbox(
            &mut self.config.record.hide_control_window,
            "Hide control window while recording",
        );

        ui.horizontal(|ui| {
            ui.label("Keyframe interval (s)");
            ui.add(egui::DragValue::new(&mut self.config.record.keyframe_interval).range(1..=60));
        });

        ui.horizontal(|ui| {
            ui.label("Target FPS");
            let mut fps = self.config.record.target_fps;
            egui::ComboBox::from_id_salt("target_fps")
                .selected_text(format!("{}", fps.value()))
                .show_ui(ui, |ui| {
                    for f in [TargetFps::Fps15, TargetFps::Fps24, TargetFps::Fps30, TargetFps::Fps60] {
                        ui.selectable_value(&mut fps, f, format!("{}", f.value()));
                    }
                });
            self.config.record.target_fps = fps;
        });

        ui.horizontal(|ui| {
            ui.label("Thread limit");
            let mut limit = self.config.record.thread_limit.unwrap_or(0);
            ui.add(egui::DragValue::new(&mut limit).range(0..=16));
            self.config.record.thread_limit = if limit == 0 { None } else { Some(limit) };
        });

        ui.separator();
        ui.label(egui::RichText::new("Resize").strong());
        ui.horizontal(|ui| {
            ui.label("Preset");
            let mut preset = self.config.resize.preset;
            egui::ComboBox::from_id_salt("resize_preset")
                .selected_text(resize_label(preset))
                .show_ui(ui, |ui| {
                    for p in [
                        ResizePreset::FullScreen,
                        ResizePreset::R1280x720,
                        ResizePreset::R1920x1080,
                        ResizePreset::R854x480,
                        ResizePreset::Custom,
                    ] {
                        ui.selectable_value(&mut preset, p, resize_label(p));
                    }
                });
            self.config.resize.preset = preset;
        });
        if self.config.resize.preset == ResizePreset::Custom {
            ui.horizontal(|ui| {
                ui.label("W");
                ui.add(egui::DragValue::new(&mut self.config.resize.custom_width).range(2..=7680));
                ui.label("H");
                ui.add(egui::DragValue::new(&mut self.config.resize.custom_height).range(2..=4320));
            });
        }
        ui.checkbox(&mut self.config.resize.lock_aspect_ratio, "Lock aspect ratio");
        ui.checkbox(&mut self.config.resize.smart_snap, "Smart window snapping");
        ui.checkbox(&mut self.config.resize.allow_move_live, "Allow moving frame live");
    }

    fn sound_settings(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.config.sound.record_system_audio, "Record system audio");
        ui.checkbox(&mut self.config.sound.record_mic, "Record microphone");
        ui.checkbox(
            &mut self.config.sound.per_app_audio_loopback,
            "Per-app audio loopback",
        );
        ui.checkbox(
            &mut self.config.sound.mix_simultaneously,
            "Mix system + mic",
        );

        ui.horizontal(|ui| {
            ui.label("System volume");
            ui.add(egui::Slider::new(&mut self.config.sound.system_volume, 0.0..=1.0));
        });
        ui.horizontal(|ui| {
            ui.label("Mic volume");
            ui.add(egui::Slider::new(&mut self.config.sound.mic_volume, 0.0..=1.0));
        });

        ui.horizontal(|ui| {
            ui.label("Sample rate");
            let mut sr = self.config.sound.sample_rate;
            egui::ComboBox::from_id_salt("sample_rate")
                .selected_text(format!("{sr} Hz"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut sr, 44_100, "44100 Hz");
                    ui.selectable_value(&mut sr, 48_000, "48000 Hz");
                });
            self.config.sound.sample_rate = sr;
        });

        if self.config.sound.record_mic {
            let devices = crate::audio::list_input_devices();
            if !devices.is_empty() {
                ui.horizontal(|ui| {
                    ui.label("Mic device");
                    let current = if self.config.sound.mic_device.is_empty() {
                        "Default".to_string()
                    } else {
                        self.config.sound.mic_device.clone()
                    };
                    egui::ComboBox::from_id_salt("mic_device")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(false, "Default").clicked() {
                                self.config.sound.mic_device.clear();
                            }
                            for d in &devices {
                                if ui.selectable_label(false, d).clicked() {
                                    self.config.sound.mic_device = d.clone();
                                }
                            }
                        });
                });
            }
        }
        if self.config.sound.record_system_audio {
            let devices = crate::audio::list_output_devices();
            if !devices.is_empty() {
                ui.horizontal(|ui| {
                    ui.label("System device");
                    let current = if self.config.sound.system_device.is_empty() {
                        "Default".to_string()
                    } else {
                        self.config.sound.system_device.clone()
                    };
                    egui::ComboBox::from_id_salt("system_device")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(false, "Default").clicked() {
                                self.config.sound.system_device.clear();
                            }
                            for d in &devices {
                                if ui.selectable_label(false, d).clicked() {
                                    self.config.sound.system_device = d.clone();
                                }
                            }
                        });
                });
            }
        }
    }

    fn hotkeys_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Hotkeys").strong());
        ui.label(
            egui::RichText::new("(global hotkeys are registered at startup)")
                .color(MUTED)
                .size(11.0),
        );
        ui.add_space(4.0);

        let bindings = [
            ("Start / Stop", &mut self.config.hotkeys.start_stop),
            ("Pause / Resume", &mut self.config.hotkeys.pause_resume),
            ("Toggle mic mute", &mut self.config.hotkeys.toggle_mic),
            ("Toggle system sound", &mut self.config.hotkeys.toggle_system_sound),
            ("Screenshot", &mut self.config.hotkeys.screenshot),
            ("Toggle FPS overlay", &mut self.config.hotkeys.toggle_fps_overlay),
            ("Reset target", &mut self.config.hotkeys.reset_target),
        ];

        for (label, binding) in bindings {
            ui.horizontal(|ui| {
                ui.checkbox(&mut binding.enabled, "");
                ui.label(label);
                ui.add(egui::TextEdit::singleline(&mut binding.key).desired_width(100.0));
            });
        }
    }

    fn save_settings(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Output folder");
            ui.add(egui::TextEdit::singleline(&mut self.config.save.output_folder).desired_width(220.0));
            if ui.button("Browse…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.config.save.output_folder = dir.display().to_string();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Filename");
            ui.add(egui::TextEdit::singleline(&mut self.config.save.filename_template).desired_width(220.0));
        });
        ui.checkbox(&mut self.config.save.auto_finalize, "Auto-finalize on exit");

        ui.separator();
        ui.label(egui::RichText::new("Time limit").strong());
        ui.checkbox(&mut self.config.time_limit.enabled, "Enable auto-stop timer");
        if self.config.time_limit.enabled {
            ui.horizontal(|ui| {
                ui.label("Max duration (s)");
                ui.add(egui::DragValue::new(&mut self.config.time_limit.max_duration_secs).range(1..=86_400));
            });
            ui.horizontal(|ui| {
                ui.label("On finish");
                let mut action = self.config.time_limit.on_finish;
                egui::ComboBox::from_id_salt("finish_action")
                    .selected_text(finish_label(action))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut action, FinishAction::StopOnly, "Stop only");
                        ui.selectable_value(&mut action, FinishAction::CloseApp, "Close app");
                    });
                self.config.time_limit.on_finish = action;
            });
        }

        ui.add_space(8.0);
        if ui.button("Save settings").clicked() {
            self.save_config();
            self.status = "Settings saved".to_string();
        }
    }
}

fn mode_label(mode: CaptureMode) -> &'static str {
    match mode {
        CaptureMode::FullScreen => "Full Screen",
        CaptureMode::Region => "Region",
        CaptureMode::Window => "Window",
        CaptureMode::Game => "Game",
        CaptureMode::AudioOnly => "Audio Only",
    }
}

fn resize_label(preset: ResizePreset) -> &'static str {
    match preset {
        ResizePreset::FullScreen => "Full Screen",
        ResizePreset::R1280x720 => "1280×720",
        ResizePreset::R1920x1080 => "1920×1080",
        ResizePreset::R854x480 => "854×480",
        ResizePreset::Custom => "Custom",
    }
}

fn finish_label(action: FinishAction) -> &'static str {
    match action {
        FinishAction::StopOnly => "Stop only",
        FinishAction::CloseApp => "Close app",
    }
}

fn format_duration(d: std::time::Duration) -> String {
    let secs = d.as_secs();
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    format!("{h:02}:{m:02}:{s:02}")
}
