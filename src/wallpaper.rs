use crate::theme::ThemePalette;
use eframe::egui;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WallpaperMode {
    None,
    Aurora,
    Starfield,
    CustomImage,
}

impl WallpaperMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Aurora => "aurora",
            Self::Starfield => "starfield",
            Self::CustomImage => "custom_image",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "aurora" => Self::Aurora,
            "starfield" => Self::Starfield,
            "custom_image" => Self::CustomImage,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WallpaperRegion {
    Top,
    Left,
    Center,
    Right,
}

pub(crate) struct WallpaperEngine {
    pub mode: WallpaperMode,
    pub image_path: String,
    /// Legacy global wallpaper alpha (kept in sync with center opacity for backward compatibility).
    pub opacity: f32,
    pub opacity_top: f32,
    pub opacity_left: f32,
    pub opacity_center: f32,
    pub opacity_right: f32,
    pub apply_top: bool,
    pub apply_left: bool,
    pub apply_center: bool,
    pub apply_right: bool,
    loaded_path: String,
    texture: Option<egui::TextureHandle>,
    load_error: Option<String>,
}

impl Default for WallpaperEngine {
    fn default() -> Self {
        Self {
            mode: WallpaperMode::None,
            image_path: String::new(),
            opacity: 0.24,
            opacity_top: 0.24,
            opacity_left: 0.24,
            opacity_center: 0.24,
            opacity_right: 0.24,
            apply_top: false,
            apply_left: false,
            apply_center: true,
            apply_right: false,
            loaded_path: String::new(),
            texture: None,
            load_error: None,
        }
    }
}

impl WallpaperEngine {
    pub fn transparency(&self) -> u8 {
        ((1. - self.opacity_center) * 100.).round() as u8
    }

    pub fn set_transparency(&mut self, percent: u8) {
        let v = (100 - percent.min(100)) as f32 / 100.;
        self.opacity = v;
        self.opacity_top = v;
        self.opacity_left = v;
        self.opacity_center = v;
        self.opacity_right = v;
    }

    pub fn opacity_for(&self, region: WallpaperRegion) -> f32 {
        match region {
            WallpaperRegion::Top => self.opacity_top,
            WallpaperRegion::Left => self.opacity_left,
            WallpaperRegion::Center => self.opacity_center,
            WallpaperRegion::Right => self.opacity_right,
        }
        .clamp(0.0, 1.0)
    }

    pub fn transparency_for(&self, region: WallpaperRegion) -> u8 {
        ((1.0 - self.opacity_for(region)) * 100.0).round() as u8
    }

    pub fn set_transparency_for(&mut self, region: WallpaperRegion, percent: u8) {
        let v = (100 - percent.min(100)) as f32 / 100.0;
        match region {
            WallpaperRegion::Top => self.opacity_top = v,
            WallpaperRegion::Left => self.opacity_left = v,
            WallpaperRegion::Center => {
                self.opacity_center = v;
                self.opacity = v;
            }
            WallpaperRegion::Right => self.opacity_right = v,
        }
    }

    pub fn is_mode_enabled(&self) -> bool {
        match self.mode {
            WallpaperMode::None => false,
            WallpaperMode::Aurora | WallpaperMode::Starfield => true,
            WallpaperMode::CustomImage => !self.image_path.trim().is_empty(),
        }
    }

    pub fn is_active(&self) -> bool {
        if !self.is_mode_enabled() {
            return false;
        }
        (self.apply_top && self.opacity_top > 0.0)
            || (self.apply_left && self.opacity_left > 0.0)
            || (self.apply_center && self.opacity_center > 0.0)
            || (self.apply_right && self.opacity_right > 0.0)
            || self.opacity > 0.0
    }

    pub fn is_active_on(&self, region: WallpaperRegion) -> bool {
        if !self.is_mode_enabled() || self.opacity_for(region) <= 0.0 {
            return false;
        }
        match region {
            WallpaperRegion::Top => self.apply_top,
            WallpaperRegion::Left => self.apply_left,
            WallpaperRegion::Center => self.apply_center,
            WallpaperRegion::Right => self.apply_right,
        }
    }

    pub fn clear_image(&mut self) {
        self.image_path.clear();
        self.loaded_path.clear();
        self.texture = None;
        self.load_error = None;
        if self.mode == WallpaperMode::CustomImage {
            self.mode = WallpaperMode::None;
        }
    }

    pub fn error_text(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    fn ensure_texture(&mut self, ctx: &egui::Context) {
        let trimmed = self.image_path.trim();
        if trimmed.is_empty() {
            self.texture = None;
            self.loaded_path.clear();
            self.load_error = None;
            return;
        }
        if self.loaded_path == trimmed && (self.texture.is_some() || self.load_error.is_some()) {
            return;
        }
        self.loaded_path = trimmed.to_owned();
        self.texture = None;
        self.load_error = None;
        let path = PathBuf::from(trimmed);
        match std::fs::read(&path)
            .map_err(|e| format!("无法读取壁纸文件：{e}"))
            .and_then(|bytes| {
                image::load_from_memory(&bytes).map_err(|e| format!("无法解析图片格式：{e}"))
            }) {
            Ok(img) => {
                // Downscale huge 4K+ wallpapers to max 1920px wide for instant smooth GPU rendering.
                let img = if img.width() > 1920 || img.height() > 1200 {
                    img.thumbnail(1920, 1200)
                } else {
                    img
                };
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.texture = Some(ctx.load_texture(
                    "vault_custom_wallpaper",
                    color_image,
                    egui::TextureOptions::LINEAR,
                ));
            }
            Err(err) => {
                self.load_error = Some(err);
            }
        }
    }

    /// Paint wallpaper softly onto a panel region if enabled.
    /// When multiple regions are enabled, uses full screen coordinates clipped to `panel_rect`
    /// so the wallpaper flows seamlessly across left, center, and right panels.
    pub fn paint_on_region(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        panel_rect: egui::Rect,
        region: WallpaperRegion,
        p: &ThemePalette,
        dark: bool,
    ) {
        let enabled = self.is_active_on(region);
        if !enabled || panel_rect.width() < 20.0 || panel_rect.height() < 12.0 {
            return;
        }
        let active_regions = usize::from(self.is_active_on(WallpaperRegion::Top))
            + usize::from(self.is_active_on(WallpaperRegion::Left))
            + usize::from(self.is_active_on(WallpaperRegion::Center))
            + usize::from(self.is_active_on(WallpaperRegion::Right));
        let canvas_rect = if active_regions > 1 || region == WallpaperRegion::Top {
            ctx.screen_rect()
        } else {
            panel_rect
        };
        let clipped = painter.with_clip_rect(panel_rect);
        let strength = self.opacity_for(region);
        self.paint_on_rect_with_strength(ctx, &clipped, canvas_rect, p, dark, strength);
    }

    /// Paint wallpaper softly onto `rect` so text contrast remains crisp.
    pub fn paint_on_rect(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: egui::Rect,
        p: &ThemePalette,
        dark: bool,
    ) {
        let strength = self.opacity_center.clamp(0.0, 1.0);
        self.paint_on_rect_with_strength(ctx, painter, rect, p, dark, strength);
    }

    fn paint_on_rect_with_strength(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: egui::Rect,
        p: &ThemePalette,
        dark: bool,
        strength: f32,
    ) {
        if !self.is_mode_enabled() || strength <= 0.0 || rect.width() < 20.0 || rect.height() < 12.0
        {
            return;
        }
        let strength = strength.clamp(0., 1.);
        match self.mode {
            WallpaperMode::None => {}
            WallpaperMode::CustomImage => {
                self.ensure_texture(ctx);
                if let Some(tex) = &self.texture {
                    let tex_size = tex.size_vec2();
                    if tex_size.x > 0.0 && tex_size.y > 0.0 {
                        let scale = (rect.width() / tex_size.x).max(rect.height() / tex_size.y);
                        let draw_w = tex_size.x * scale;
                        let draw_h = tex_size.y * scale;
                        let uv_w = (rect.width() / draw_w).min(1.0);
                        let uv_h = (rect.height() / draw_h).min(1.0);
                        let uv = egui::Rect::from_min_max(
                            egui::pos2((1.0 - uv_w) * 0.5, (1.0 - uv_h) * 0.5),
                            egui::pos2(1.0 - (1.0 - uv_w) * 0.5, 1.0 - (1.0 - uv_h) * 0.5),
                        );
                        let alpha = (strength * 255.0).round() as u8;
                        let tint = if dark {
                            egui::Color32::from_rgba_unmultiplied(150, 148, 145, alpha)
                        } else {
                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
                        };
                        painter.image(tex.id(), rect, uv, tint);
                        if dark {
                            // Dark frosted veil ensures light text & icons stay readable even over white wallpapers.
                            let veil_alpha = (strength * 150.).round() as u8;
                            painter.rect_filled(
                                rect,
                                egui::CornerRadius::ZERO,
                                egui::Color32::from_rgba_unmultiplied(18, 17, 15, veil_alpha),
                            );
                        }
                    }
                }
            }
            WallpaperMode::Aurora => {
                let t = ctx.input(|i| i.time) as f32;
                let a = (strength * if dark { 150.0 } else { 115.0 }).round() as u8;
                let blobs = [
                    (
                        0.22 + 0.10 * (t * 0.22).sin(),
                        0.28 + 0.09 * (t * 0.17).cos(),
                        rect.width() * 0.32,
                        egui::Color32::from_rgba_unmultiplied(
                            p.primary.r(),
                            p.primary.g(),
                            p.primary.b(),
                            a,
                        ),
                    ),
                    (
                        0.76 + 0.09 * (t * 0.19 + 1.4).cos(),
                        0.32 + 0.11 * (t * 0.23).sin(),
                        rect.width() * 0.30,
                        egui::Color32::from_rgba_unmultiplied(
                            116,
                            114,
                            235,
                            (a as f32 * 0.85) as u8,
                        ),
                    ),
                    (
                        0.52 + 0.12 * (t * 0.15 + 2.7).sin(),
                        0.78 + 0.08 * (t * 0.21).cos(),
                        rect.width() * 0.34,
                        egui::Color32::from_rgba_unmultiplied(
                            p.accent_teal.r(),
                            p.accent_teal.g(),
                            p.accent_teal.b(),
                            (a as f32 * 0.72) as u8,
                        ),
                    ),
                ];
                let clipped = painter.with_clip_rect(rect);
                for (nx, ny, radius, col) in blobs {
                    let center = egui::pos2(
                        rect.left() + rect.width() * nx,
                        rect.top() + rect.height() * ny,
                    );
                    // Layered concentric soft glow circles
                    for (mult, alpha_mul) in [(1.0, 0.22), (0.68, 0.34), (0.40, 0.45)] {
                        let c = egui::Color32::from_rgba_unmultiplied(
                            col.r(),
                            col.g(),
                            col.b(),
                            ((col.a() as f32) * alpha_mul) as u8,
                        );
                        clipped.circle_filled(center, radius * mult, c);
                    }
                }
                paint_ambient_stars(&clipped, rect, t, strength * 0.7, dark);
                ctx.request_repaint_after(std::time::Duration::from_millis(45));
            }
            WallpaperMode::Starfield => {
                let t = ctx.input(|i| i.time) as f32;
                let clipped = painter.with_clip_rect(rect);
                paint_ambient_stars(&clipped, rect, t, strength, dark);
                ctx.request_repaint_after(std::time::Duration::from_millis(45));
            }
        }
    }
}

fn paint_ambient_stars(
    painter: &egui::Painter,
    rect: egui::Rect,
    t: f32,
    strength: f32,
    dark: bool,
) {
    let count = 42usize;
    let base_alpha = strength * if dark { 240.0 } else { 180.0 };
    for i in 0..count {
        let fi = i as f32;
        let sx = ((fi * 73.137).sin() * 43758.545).fract().abs();
        let sy = ((fi * 127.419).cos() * 21345.123).fract().abs();
        let speed = 0.008 + (i % 5) as f32 * 0.003;
        let x = rect.left() + ((sx + t * speed * 0.35).fract()) * rect.width();
        let y = rect.top() + ((sy - t * speed + 100.0).fract()) * rect.height();
        let twinkle = 0.45 + 0.55 * (t * (1.2 + (i % 4) as f32 * 0.45) + fi).sin();
        let r = 1.0 + (i % 3) as f32 * 0.55;
        let alpha = (base_alpha * twinkle) as u8;
        let color = if dark {
            match i % 3 {
                0 => egui::Color32::from_rgba_unmultiplied(238, 224, 210, alpha),
                1 => egui::Color32::from_rgba_unmultiplied(166, 178, 255, alpha),
                _ => egui::Color32::from_rgba_unmultiplied(228, 152, 122, alpha),
            }
        } else {
            match i % 3 {
                0 => egui::Color32::from_rgba_unmultiplied(198, 122, 92, alpha),
                1 => egui::Color32::from_rgba_unmultiplied(110, 125, 220, alpha),
                _ => egui::Color32::from_rgba_unmultiplied(74, 154, 138, alpha),
            }
        };
        painter.circle_filled(egui::pos2(x, y), r, color);
    }
}
