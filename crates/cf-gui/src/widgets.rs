use crate::state::{Toast, ToastKind};
use crate::theme::{palette, Palette};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Ui};
use std::path::PathBuf;

pub fn pal(ui: &Ui) -> Palette {
    palette(if ui.visuals().dark_mode { egui::Theme::Dark } else { egui::Theme::Light })
}

pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
        .outer_margin(Margin::symmetric(0, 4))
        .show(ui, add_contents)
        .inner
}

pub fn section_title(ui: &mut Ui, title: &str) {
    let p = pal(ui);
    ui.label(RichText::new(title).size(16.0).strong().color(p.text));
    ui.add_space(2.0);
}

pub fn muted(ui: &mut Ui, text: &str) {
    let p = pal(ui);
    ui.label(RichText::new(text).size(12.0).color(p.muted));
}

pub fn stat_tile(ui: &mut Ui, label: &str, value: &str, sub: Option<&str>, color: Option<Color32>) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(150.0);
            ui.label(RichText::new(label).size(12.0).color(p.muted));
            ui.label(RichText::new(value).size(22.0).strong().color(color.unwrap_or(p.text)));
            if let Some(s) = sub {
                ui.label(RichText::new(s).size(11.5).color(p.muted));
            }
        });
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.18))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.6)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(color).strong());
        });
}

pub fn status_color(status: &str) -> Color32 {
    match status.to_ascii_lowercase().as_str() {
        "done" | "ok" | "success" => Color32::from_rgb(34, 197, 94),
        "failed" | "error" => Color32::from_rgb(239, 68, 68),
        "cancelled" => Color32::from_rgb(245, 158, 11),
        "processing" | "running" => Color32::from_rgb(59, 130, 246),
        _ => Color32::from_rgb(148, 163, 184),
    }
}

pub fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    let p = pal(ui);
    ui.add(
        egui::Button::new(RichText::new(text).color(p.accent_text).strong())
            .fill(p.accent)
            .stroke(Stroke::new(1.0, p.accent))
            .corner_radius(CornerRadius::same(6)),
    )
}

pub fn danger_button(ui: &mut Ui, text: &str) -> egui::Response {
    let p = pal(ui);
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(p.error)
            .stroke(Stroke::new(1.0, p.error))
            .corner_radius(CornerRadius::same(6)),
    )
}

pub fn copy_button(ui: &mut Ui, text: &str) -> egui::Response {
    let r = ui.small_button("Copy");
    if r.clicked() {
        ui.ctx().copy_text(text.to_string());
    }
    r
}

pub fn kv(ui: &mut Ui, key: &str, value: &str) {
    let p = pal(ui);
    ui.label(RichText::new(key).size(12.5).color(p.muted));
    ui.label(RichText::new(value).size(13.0).color(p.text));
    ui.end_row();
}

pub fn opt_usize(ui: &mut Ui, label: &str, v: &mut Option<usize>, max: usize) {
    ui.horizontal(|ui| {
        let mut on = v.is_some();
        if ui.checkbox(&mut on, label).changed() {
            *v = if on { Some(0) } else { None };
        }
        if let Some(n) = v.as_mut() {
            ui.add(egui::DragValue::new(n).range(0..=max).speed(1));
        }
    });
    ui.end_row();
}

pub fn opt_u32(ui: &mut Ui, label: &str, v: &mut Option<u32>, max: u32) {
    ui.horizontal(|ui| {
        let mut on = v.is_some();
        if ui.checkbox(&mut on, label).changed() {
            *v = if on { Some(0) } else { None };
        }
        if let Some(n) = v.as_mut() {
            ui.add(egui::DragValue::new(n).range(0..=max).speed(1));
        }
    });
    ui.end_row();
}

pub fn opt_u64(ui: &mut Ui, label: &str, v: &mut Option<u64>, max: u64) {
    ui.horizontal(|ui| {
        let mut on = v.is_some();
        if ui.checkbox(&mut on, label).changed() {
            *v = if on { Some(0) } else { None };
        }
        if let Some(n) = v.as_mut() {
            ui.add(egui::DragValue::new(n).range(0..=max).speed(1));
        }
    });
    ui.end_row();
}

pub fn opt_string(ui: &mut Ui, label: &str, v: &mut Option<String>, hint: &str) {
    ui.horizontal(|ui| {
        let mut on = v.is_some();
        if ui.checkbox(&mut on, label).changed() {
            *v = if on { Some(String::new()) } else { None };
        }
        if let Some(s) = v.as_mut() {
            ui.add(egui::TextEdit::singleline(s).hint_text(hint).desired_width(260.0));
        }
    });
    ui.end_row();
}

pub fn opt_path(ui: &mut Ui, label: &str, v: &mut Option<PathBuf>, folder: bool) {
    ui.horizontal(|ui| {
        let mut on = v.is_some();
        if ui.checkbox(&mut on, label).changed() {
            *v = if on { Some(PathBuf::new()) } else { None };
        }
        if let Some(p) = v.as_mut() {
            let mut s = p.to_string_lossy().to_string();
            if ui.add(egui::TextEdit::singleline(&mut s).desired_width(240.0)).changed() {
                *p = PathBuf::from(s);
            }
            if ui.button("Browse").clicked() {
                let picked = if folder {
                    rfd::FileDialog::new().pick_folder()
                } else {
                    rfd::FileDialog::new().save_file()
                };
                if let Some(pb) = picked {
                    *p = pb;
                }
            }
        }
    });
    ui.end_row();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    FileOpen,
    FilesOpen,
    FileSave,
    Folder,
}

/// Text field plus a native browse button. Returns the picked paths, if any.
pub fn path_edit(ui: &mut Ui, value: &mut String, kind: PathKind, hint: &str) -> Option<Vec<PathBuf>> {
    let mut picked_out = None;
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(ui.available_width() - 90.0));
        if ui.button("Browse").clicked() {
            match kind {
                PathKind::FileOpen => {
                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                        *value = p.to_string_lossy().to_string();
                        picked_out = Some(vec![p]);
                    }
                }
                PathKind::FilesOpen => {
                    if let Some(ps) = rfd::FileDialog::new().pick_files() {
                        if !ps.is_empty() {
                            *value = ps[0].to_string_lossy().to_string();
                            picked_out = Some(ps);
                        }
                    }
                }
                PathKind::FileSave => {
                    if let Some(p) = rfd::FileDialog::new().save_file() {
                        *value = p.to_string_lossy().to_string();
                        picked_out = Some(vec![p]);
                    }
                }
                PathKind::Folder => {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        *value = p.to_string_lossy().to_string();
                        picked_out = Some(vec![p]);
                    }
                }
            }
        }
    });
    picked_out
}

pub fn mono_block(ui: &mut Ui, text: &str, max_height: f32) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            egui::ScrollArea::both()
                .max_height(max_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(text).monospace().size(12.5).color(p.text))
                            .selectable(true)
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
        });
}

pub fn toast_area(ctx: &egui::Context, toast: &mut Option<Toast>) {
    let Some(t) = toast.as_ref() else { return };
    if t.expired() {
        *toast = None;
        return;
    }
    let p = palette(ctx.theme());
    let color = match t.kind {
        ToastKind::Info => p.accent,
        ToastKind::Success => p.success,
        ToastKind::Error => p.error,
    };
    let text = t.text.clone();
    egui::Area::new(egui::Id::unique("cf_toast"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -42.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.5, color))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(text).size(13.0).color(p.text));
                    });
                });
        });
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}

pub fn error_banner(ui: &mut Ui, message: &str) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.error.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0, p.error.gamma_multiply(0.6)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.label(RichText::new(message).size(13.0).color(p.error));
        });
}

pub fn info_banner(ui: &mut Ui, message: &str) {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.accent.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.label(RichText::new(message).size(13.0).color(p.text));
        });
}
