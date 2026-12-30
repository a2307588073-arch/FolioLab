use crate::icons::{paint_icon, Icon};
use eframe::egui;

// ── Unified Design Tokens (4-tier radii · 5-tier type scale) ──────────────
pub(crate) const RADIUS_SM: u8 = 6;
pub(crate) const RADIUS_MD: u8 = 8;
pub(crate) const RADIUS_LG: u8 = 12;
pub(crate) const RADIUS_PILL: u8 = 16;

pub(crate) const TEXT_XS: f32 = 11.0;
pub(crate) const TEXT_SM: f32 = 12.0;
pub(crate) const TEXT_BASE: f32 = 13.0;
pub(crate) const TEXT_MD: f32 = 15.0;
pub(crate) const TEXT_LG: f32 = 22.0;

const DEFAULT_SWATCH_COLOR: egui::Color32 = egui::Color32::from_rgb(43, 91, 132);

pub(crate) fn parse_hex_color(value: &str) -> egui::Color32 {
    let hex = value.trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return DEFAULT_SWATCH_COLOR;
    }
    let channel = |index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap_or(79);
    egui::Color32::from_rgb(channel(0), channel(2), channel(4))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AccentPreset {
    InkTeal,
    AcademicIndigo,
    Terracotta,
}

impl AccentPreset {
    pub const ALL: [Self; 3] = [Self::InkTeal, Self::AcademicIndigo, Self::Terracotta];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::InkTeal => "ink_teal",
            Self::AcademicIndigo => "indigo",
            Self::Terracotta => "terracotta",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "indigo" => Self::AcademicIndigo,
            "terracotta" => Self::Terracotta,
            _ => Self::InkTeal,
        }
    }

    pub fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::InkTeal, true) => "墨青",
            (Self::InkTeal, false) => "Ink Teal",
            (Self::AcademicIndigo, true) => "学术靛蓝",
            (Self::AcademicIndigo, false) => "Indigo",
            (Self::Terracotta, true) => "陶土橙",
            (Self::Terracotta, false) => "Terracotta",
        }
    }

    pub fn swatch(self, dark: bool) -> egui::Color32 {
        match (self, dark) {
            (Self::InkTeal, false) => egui::Color32::from_rgb(31, 110, 92), // #1F6E5C
            (Self::InkTeal, true) => egui::Color32::from_rgb(77, 182, 157), // #4DB69D
            (Self::AcademicIndigo, false) => egui::Color32::from_rgb(43, 91, 132), // #2B5B84
            (Self::AcademicIndigo, true) => egui::Color32::from_rgb(110, 164, 214), // #6EA4D6
            (Self::Terracotta, false) => egui::Color32::from_rgb(204, 120, 92), // #CC785C
            (Self::Terracotta, true) => egui::Color32::from_rgb(224, 138, 108), // #E08A6C
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(crate) enum Workspace {
    Library,
    Groups,
}

pub(crate) fn workspace_buttons(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    zh: bool,
    current: Option<Workspace>,
) -> Option<Workspace> {
    ui.spacing_mut().item_spacing.x = 6.;
    let mut clicked = None;
    for (page, icon, label) in [
        (
            Workspace::Library,
            Icon::Library,
            if zh { "文库" } else { "Library" },
        ),
        (
            Workspace::Groups,
            Icon::Group,
            if zh { "群组" } else { "Groups" },
        ),
    ] {
        let active = current == Some(page);
        if crate::icons::icon_button(
            ui,
            icon,
            if active { p.primary } else { p.muted },
            p.surface_card,
            active.then_some(p.primary_tint),
            28.,
        )
        .on_hover_text(label)
        .clicked()
        {
            clicked = Some(page);
        }
    }
    clicked
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ThemePalette {
    pub canvas: egui::Color32,
    pub sidebar: egui::Color32,
    pub surface_card: egui::Color32,
    pub surface_input: egui::Color32,
    pub hairline: egui::Color32,
    pub hairline_soft: egui::Color32,
    pub ink: egui::Color32,
    pub body: egui::Color32,
    pub muted: egui::Color32,
    pub muted_soft: egui::Color32,
    pub primary: egui::Color32,
    pub primary_hover: egui::Color32,
    pub primary_active: egui::Color32,
    pub primary_tint: egui::Color32,
    pub on_primary: egui::Color32,
    pub disabled_bg: egui::Color32,
    pub disabled_fg: egui::Color32,
    pub accent_teal: egui::Color32,
    pub accent_teal_tint: egui::Color32,
    pub success: egui::Color32,
    pub success_tint: egui::Color32,
    pub warning: egui::Color32,
    pub warning_tint: egui::Color32,
    pub error: egui::Color32,
    pub error_tint: egui::Color32,
}

impl ThemePalette {
    /// FolioLab editorial paper light mode & warm-charcoal dark mode with selectable brand accent.
    pub fn for_mode(dark: bool) -> Self {
        Self::for_mode_with_accent(dark, AccentPreset::InkTeal)
    }

    pub fn for_mode_with_accent(dark: bool, accent: AccentPreset) -> Self {
        let (primary, primary_hover, primary_active, primary_tint) = match (accent, dark) {
            (AccentPreset::InkTeal, false) => (
                egui::Color32::from_rgb(31, 110, 92),  // #1F6E5C scholarly ink-teal
                egui::Color32::from_rgb(24, 92, 76),   // #185C4C
                egui::Color32::from_rgb(19, 76, 62),   // #134C3E
                egui::Color32::from_rgb(225, 240, 235), // #E1F0EB crisp sage-paper tint
            ),
            (AccentPreset::InkTeal, true) => (
                egui::Color32::from_rgb(77, 182, 157), // #4DB69D luminous teal
                egui::Color32::from_rgb(98, 198, 174),
                egui::Color32::from_rgb(62, 164, 140),
                egui::Color32::from_rgb(30, 56, 50),   // #1E3832 deep teal tint
            ),
            (AccentPreset::AcademicIndigo, false) => (
                egui::Color32::from_rgb(43, 91, 132),  // #2B5B84 academic indigo
                egui::Color32::from_rgb(35, 76, 112),
                egui::Color32::from_rgb(28, 63, 94),
                egui::Color32::from_rgb(226, 236, 246),
            ),
            (AccentPreset::AcademicIndigo, true) => (
                egui::Color32::from_rgb(110, 164, 214), // #6EA4D6
                egui::Color32::from_rgb(132, 180, 224),
                egui::Color32::from_rgb(92, 148, 198),
                egui::Color32::from_rgb(32, 48, 66),
            ),
            (AccentPreset::Terracotta, false) => (
                egui::Color32::from_rgb(204, 120, 92), // #CC785C
                egui::Color32::from_rgb(186, 104, 76),
                egui::Color32::from_rgb(169, 88, 62),
                egui::Color32::from_rgb(245, 230, 222),
            ),
            (AccentPreset::Terracotta, true) => (
                egui::Color32::from_rgb(224, 138, 108), // #E08A6C
                egui::Color32::from_rgb(236, 154, 126),
                egui::Color32::from_rgb(212, 126, 96),
                egui::Color32::from_rgb(64, 46, 38),
            ),
        };
        if dark {
            Self {
                canvas: egui::Color32::from_rgb(22, 21, 19),        // #161513 deep warm charcoal
                sidebar: egui::Color32::from_rgb(30, 29, 26),       // #1E1D1A elevated rail
                surface_card: egui::Color32::from_rgb(41, 39, 35),  // #292723 clear card elevation
                surface_input: egui::Color32::from_rgb(48, 46, 41), // #302E29 crisp input surface
                hairline: egui::Color32::from_rgb(70, 66, 60),      // #46423C crisp divider
                hairline_soft: egui::Color32::from_rgb(50, 47, 42), // #322F2A subtle row hairline
                ink: egui::Color32::from_rgb(248, 246, 241),        // #F8F6F1 high-contrast ink
                body: egui::Color32::from_rgb(228, 224, 216),       // #E4E0D8 crisp body text
                muted: egui::Color32::from_rgb(180, 176, 168),      // #B4B0A8 clearly legible muted
                muted_soft: egui::Color32::from_rgb(138, 134, 126), // #8A867E legible hint/icon
                primary,
                primary_hover,
                primary_active,
                primary_tint,
                on_primary: egui::Color32::WHITE,
                disabled_bg: egui::Color32::from_rgb(46, 44, 40),
                disabled_fg: egui::Color32::from_rgb(122, 118, 112),
                accent_teal: egui::Color32::from_rgb(106, 198, 178),
                accent_teal_tint: egui::Color32::from_rgb(32, 56, 51),
                success: egui::Color32::from_rgb(104, 202, 126),
                success_tint: egui::Color32::from_rgb(32, 56, 38),
                warning: egui::Color32::from_rgb(242, 178, 98),
                warning_tint: egui::Color32::from_rgb(62, 48, 28),
                error: egui::Color32::from_rgb(238, 114, 114),
                error_tint: egui::Color32::from_rgb(66, 34, 34),
            }
        } else {
            Self {
                canvas: egui::Color32::from_rgb(250, 249, 245), // #FAF9F5 warm ivory paper
                sidebar: egui::Color32::from_rgb(244, 241, 234), // #F4F1EA calm editorial rail
                surface_card: egui::Color32::from_rgb(238, 234, 225), // #EEEAE1 warm paper card
                surface_input: egui::Color32::from_rgb(246, 243, 237), // #F6F3ED soft paper input
                hairline: egui::Color32::from_rgb(220, 215, 206), // #DCD7CE crisp hairline
                hairline_soft: egui::Color32::from_rgb(232, 228, 220), // #E8E4DC
                ink: egui::Color32::from_rgb(20, 20, 19),       // #141413
                body: egui::Color32::from_rgb(56, 56, 53),      // #383835
                muted: egui::Color32::from_rgb(104, 102, 96),   // #686660
                muted_soft: egui::Color32::from_rgb(138, 135, 127), // #8A877F
                primary,
                primary_hover,
                primary_active,
                primary_tint,
                on_primary: egui::Color32::WHITE,
                disabled_bg: egui::Color32::from_rgb(232, 227, 219),
                disabled_fg: egui::Color32::from_rgb(154, 149, 140),
                accent_teal: egui::Color32::from_rgb(47, 133, 118),
                accent_teal_tint: egui::Color32::from_rgb(226, 242, 238),
                success: egui::Color32::from_rgb(47, 125, 69),
                success_tint: egui::Color32::from_rgb(228, 242, 231),
                warning: egui::Color32::from_rgb(166, 112, 20),
                warning_tint: egui::Color32::from_rgb(248, 238, 215),
                error: egui::Color32::from_rgb(198, 69, 69), // #C64545
                error_tint: egui::Color32::from_rgb(250, 230, 230),
            }
        }
    }

    /// Return a true translucent glass variant of this palette when a wallpaper is painted behind a panel.
    /// Uses linear premultiplied alpha so light surfaces preserve strong text contrast over bright wallpapers.
    pub fn for_wallpaper(mut self, dark: bool) -> Self {
        let glass = |c: egui::Color32, alpha: u8| {
            let a = alpha as u16;
            egui::Color32::from_rgba_premultiplied(
                ((c.r() as u16 * a) / 255) as u8,
                ((c.g() as u16 * a) / 255) as u8,
                ((c.b() as u16 * a) / 255) as u8,
                alpha,
            )
        };
        if dark {
            self.canvas = glass(self.canvas, 112);
            self.sidebar = glass(self.sidebar, 108);
            self.surface_card = glass(self.surface_card, 132);
            self.surface_input = glass(self.surface_input, 118);
            self.hairline = glass(self.hairline, 116);
            self.hairline_soft = glass(self.hairline_soft, 56);
            self.primary_tint = glass(self.primary_tint, 156);
            self.ink = egui::Color32::from_rgb(248, 246, 242);
            self.body = egui::Color32::from_rgb(235, 232, 226);
            self.muted = egui::Color32::from_rgb(208, 204, 196);
            self.muted_soft = egui::Color32::from_rgb(184, 180, 172);
        } else {
            // Higher frosted paper scrim + deeper ink/muted luminance for crisp legibility over bright photos
            let warm_tint = egui::Color32::from_rgb(248, 245, 239);
            self.canvas = glass(warm_tint, 152);
            self.sidebar = glass(warm_tint, 148);
            self.surface_card = glass(self.surface_card, 168);
            self.surface_input = glass(warm_tint, 164);
            self.hairline = glass(egui::Color32::from_rgb(112, 106, 98), 86);
            self.hairline_soft = glass(egui::Color32::from_rgb(112, 106, 98), 46);
            self.primary_tint = glass(self.primary_tint, 178);
            self.ink = egui::Color32::from_rgb(16, 16, 15);
            self.body = egui::Color32::from_rgb(36, 35, 32);
            self.muted = egui::Color32::from_rgb(70, 68, 62);
            self.muted_soft = egui::Color32::from_rgb(98, 95, 88);
        }
        self
    }
}

/// Apply translucent frosted widget visuals inside a panel when a wallpaper is active on that panel.
pub(crate) fn apply_wallpaper_panel_visuals(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    dark: bool,
) -> ThemePalette {
    let wp = p.for_wallpaper(dark);
    let hover_bg = {
        let a: u16 = if dark { 125 } else { 96 };
        let c = p.surface_card;
        egui::Color32::from_rgba_premultiplied(
            ((c.r() as u16 * a) / 255) as u8,
            ((c.g() as u16 * a) / 255) as u8,
            ((c.b() as u16 * a) / 255) as u8,
            a as u8,
        )
    };
    let v = ui.visuals_mut();
    v.extreme_bg_color = wp.surface_input;
    v.faint_bg_color = wp.sidebar;
    v.code_bg_color = wp.surface_card;
    v.widgets.noninteractive.bg_fill = wp.canvas;
    v.widgets.noninteractive.weak_bg_fill = wp.sidebar;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, wp.hairline);
    v.widgets.inactive.bg_fill = wp.surface_input;
    v.widgets.inactive.weak_bg_fill = wp.surface_card;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, wp.hairline);
    v.widgets.hovered.bg_fill = hover_bg;
    v.widgets.hovered.weak_bg_fill = hover_bg;
    v.widgets.open.bg_fill = hover_bg;
    v.widgets.open.weak_bg_fill = hover_bg;
    wp
}

pub(crate) fn apply_theme(ctx: &egui::Context, dark: bool) -> ThemePalette {
    apply_theme_with_accent(ctx, dark, AccentPreset::InkTeal)
}

pub(crate) fn apply_theme_with_accent(
    ctx: &egui::Context,
    dark: bool,
    accent: AccentPreset,
) -> ThemePalette {
    let p = ThemePalette::for_mode_with_accent(dark, accent);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.override_text_color = Some(p.body);
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    visuals.panel_fill = p.canvas;
    visuals.window_fill = p.canvas;
    visuals.extreme_bg_color = p.surface_input;
    visuals.faint_bg_color = p.sidebar;
    visuals.code_bg_color = p.surface_card;

    visuals.selection.bg_fill = p.primary_tint;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.primary);

    visuals.widgets.noninteractive.bg_fill = p.canvas;
    visuals.widgets.noninteractive.weak_bg_fill = p.sidebar;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.hairline);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.body);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(RADIUS_MD);

    visuals.widgets.inactive.bg_fill = p.surface_input;
    visuals.widgets.inactive.weak_bg_fill = p.surface_card;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.hairline);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.ink);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(RADIUS_MD);

    visuals.widgets.hovered.bg_fill = p.surface_card;
    visuals.widgets.hovered.weak_bg_fill = p.surface_card;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.primary);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.ink);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(RADIUS_MD);

    // Keep active fg_stroke = p.ink so egui's RichText::strong() stays crisp on light & dark surfaces.
    visuals.widgets.active.bg_fill = p.primary_tint;
    visuals.widgets.active.weak_bg_fill = p.primary_tint;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.2_f32, p.primary);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, p.ink);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(RADIUS_MD);

    visuals.widgets.open.bg_fill = p.surface_card;
    visuals.widgets.open.weak_bg_fill = p.surface_card;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0_f32, p.primary);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0_f32, p.ink);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(RADIUS_MD);

    visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_LG);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, p.hairline);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 150 } else { 32 }),
    };
    visuals.menu_corner_radius = egui::CornerRadius::same(10);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 135 } else { 26 }),
    };

    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(11.0, 5.0);
        style.spacing.menu_margin = egui::Margin::symmetric(6, 6);
        style.spacing.menu_spacing = 4.0;
        style.spacing.window_margin = egui::Margin::symmetric(18, 16);
        style.spacing.text_edit_width = 220.0;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 0.0;
        style.spacing.scroll.floating_width = 0.0;
        style.spacing.scroll.floating_allocated_width = 0.0;
        style.spacing.scroll.bar_inner_margin = 0.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
        style.spacing.scroll.handle_min_length = 0.0;
        style.interaction.resize_grab_radius_side = 5.0;
    });
    p
}

/// Restore a clear, draggable scrollbar specifically for PDF reading panes while keeping library/settings scrollbar-free.
pub(crate) fn apply_reader_scroll_style(ui: &mut egui::Ui) {
    let scroll = &mut ui.style_mut().spacing.scroll;
    scroll.floating = false;
    scroll.bar_width = 9.0;
    scroll.floating_width = 9.0;
    scroll.floating_allocated_width = 9.0;
    scroll.bar_inner_margin = 3.0;
    scroll.bar_outer_margin = 3.0;
    scroll.handle_min_length = 32.0;
}

/// Render full GitHub-style Markdown (headings, bullets, numbered lists, **bold**, *italic*,
/// `inline code`, fenced code blocks, blockquotes, horizontal rules, inline `![alt](path)` images/GIFs,
/// and clickable `[links](url)`).
pub(crate) fn render_markdown_notes(ui: &mut egui::Ui, p: &ThemePalette, markdown: &str) {
    let ctx = ui.ctx().clone();
    render_markdown_rich(&ctx, ui, p, markdown, None);
}

/// Extract standalone or embedded `![alt](target)` image/GIF tokens from a Markdown line.
fn parse_markdown_image_segments(line: &str) -> Vec<Result<&str, (&str, &str)>> {
    let mut out = Vec::new();
    let mut rest = line;
    while !rest.is_empty() {
        if let Some(start) = rest.find("![") {
            let after_bang = &rest[start + 2..];
            if let Some(close_br) = after_bang.find("](") {
                let after_open = &after_bang[close_br + 2..];
                if let Some(close_par) = after_open.find(')') {
                    if start > 0 {
                        out.push(Ok(&rest[..start]));
                    }
                    let alt = &after_bang[..close_br];
                    let target = &after_open[..close_par];
                    out.push(Err((alt, target)));
                    rest = &after_open[close_par + 1..];
                    continue;
                }
            }
            out.push(Ok(&rest[..start + 2]));
            rest = &rest[start + 2..];
        } else {
            out.push(Ok(rest));
            break;
        }
    }
    out
}

/// Rich Markdown renderer with inline static image & animated GIF rendering (local files & cached remote URLs).
pub(crate) fn render_markdown_rich(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: &ThemePalette,
    markdown: &str,
    mut media_cache: Option<&mut crate::community::MediaCache>,
) {
    let append_inline = |job: &mut egui::text::LayoutJob, line: &str, base_size: f32| {
        let mut rest = line;
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix("**") {
                if let Some(end) = after.find("**") {
                    job.append(
                        &after[..end],
                        0.0,
                        egui::TextFormat {
                            font_id: egui::FontId::proportional(base_size),
                            color: p.ink,
                            ..Default::default()
                        },
                    );
                    rest = &after[end + 2..];
                    continue;
                }
            }
            if let Some(after) = rest.strip_prefix('`') {
                if let Some(end) = after.find('`') {
                    job.append(
                        &after[..end],
                        0.0,
                        egui::TextFormat {
                            font_id: egui::FontId::monospace((base_size - 0.8).max(10.5)),
                            color: p.primary_active,
                            background: p.surface_card,
                            ..Default::default()
                        },
                    );
                    rest = &after[end + 1..];
                    continue;
                }
            }
            if let Some(after) = rest.strip_prefix('*') {
                if let Some(end) = after.find('*') {
                    if end > 0 {
                        job.append(
                            &after[..end],
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::proportional(base_size),
                                color: p.body,
                                italics: true,
                                ..Default::default()
                            },
                        );
                        rest = &after[end + 1..];
                        continue;
                    }
                }
            }
            if let Some(after) = rest.strip_prefix('[') {
                if let Some(close_br) = after.find("](") {
                    if let Some(close_par) = after[close_br + 2..].find(')') {
                        let link_label = &after[..close_br];
                        job.append(
                            link_label,
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::proportional(base_size),
                                color: p.primary,
                                underline: egui::Stroke::new(1.0_f32, p.primary),
                                ..Default::default()
                            },
                        );
                        rest = &after[close_br + 2 + close_par + 1..];
                        continue;
                    }
                }
            }
            let next = [
                rest.find("**"),
                rest.find('`'),
                rest.find('*'),
                rest.find('['),
            ]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(rest.len());
            let cut = if next == 0 {
                rest.chars().next().map_or(rest.len(), char::len_utf8)
            } else {
                next
            };
            job.append(
                &rest[..cut],
                0.0,
                egui::TextFormat {
                    font_id: egui::FontId::proportional(base_size),
                    color: p.body,
                    ..Default::default()
                },
            );
            rest = &rest[cut..];
        }
    };

    let mut in_code_block = false;
    let mut code_buf = String::new();

    for raw_line in markdown.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") {
            if in_code_block {
                egui::Frame::NONE
                    .fill(p.surface_card)
                    .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                    .corner_radius(egui::CornerRadius::same(RADIUS_SM))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(code_buf.trim_end())
                                    .monospace()
                                    .size(TEXT_SM)
                                    .color(p.ink),
                            )
                            .wrap(),
                        );
                    });
                ui.add_space(4.0);
                code_buf.clear();
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            continue;
        }
        if in_code_block {
            code_buf.push_str(raw_line);
            code_buf.push('\n');
            continue;
        }
        let line = trimmed;
        if line.is_empty() {
            ui.add_space(5.0);
            continue;
        }
        if line == "---" || line == "***" || line == "___" {
            ui.separator();
            continue;
        }
        if line.contains("![") {
            let segs = parse_markdown_image_segments(line);
            for seg in segs {
                match seg {
                    Ok(text) if !text.trim().is_empty() => {
                        let mut job = egui::text::LayoutJob::default();
                        append_inline(&mut job, text.trim(), 12.5);
                        ui.add(egui::Label::new(job).wrap());
                    }
                    Ok(_) => {}
                    Err((alt, raw_target)) => {
                        let target = raw_target.trim().trim_matches(['<', '>']);
                        let max_w = ui.available_width().clamp(160.0, 560.0);
                        let rendered = if let Some(cache) = media_cache.as_deref_mut() {
                            cache.paint_media(ctx, ui, target, max_w, 340.0).is_some()
                        } else {
                            false
                        };
                        if !rendered {
                            let label = if alt.trim().is_empty() {
                                std::path::Path::new(target)
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(target)
                            } else {
                                alt.trim()
                            };
                            if compact_button(ui, p, &format!("🖼 {label}"))
                                .on_hover_text(target)
                                .clicked()
                            {
                                let _ = open::that(target);
                            }
                        }
                        ui.add_space(4.0);
                    }
                }
            }
            continue;
        }
        if let Some(h) = line.strip_prefix("#### ") {
            ui.add_space(3.0);
            ui.label(
                egui::RichText::new(h.trim())
                    .size(13.0)
                    .strong()
                    .color(p.ink),
            );
            ui.add_space(1.0);
        } else if let Some(h) = line.strip_prefix("### ") {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(h.trim())
                    .size(14.0)
                    .strong()
                    .color(p.ink),
            );
            ui.add_space(2.0);
        } else if let Some(h) = line.strip_prefix("## ") {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(h.trim())
                    .size(15.5)
                    .strong()
                    .color(p.ink),
            );
            ui.add_space(2.0);
        } else if let Some(h) = line.strip_prefix("# ") {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(h.trim())
                    .size(17.5)
                    .strong()
                    .color(p.ink),
            );
            ui.add_space(3.0);
        } else if let Some(item) = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("• "))
        {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(egui::RichText::new("•").size(13.0).color(p.primary));
                let mut job = egui::text::LayoutJob::default();
                append_inline(&mut job, item.trim(), 12.5);
                ui.add(egui::Label::new(job).wrap());
            });
            ui.add_space(2.0);
        } else if let Some((num, rest)) = line.split_once(". ").filter(|(n, _)| {
            !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit())
        }) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(
                    egui::RichText::new(format!("{num}."))
                        .size(12.5)
                        .strong()
                        .color(p.primary),
                );
                let mut job = egui::text::LayoutJob::default();
                append_inline(&mut job, rest.trim(), 12.5);
                ui.add(egui::Label::new(job).wrap());
            });
            ui.add_space(2.0);
        } else if let Some(q) = line.strip_prefix("> ") {
            egui::Frame::NONE
                .fill(p.primary_tint)
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    let mut job = egui::text::LayoutJob::default();
                    append_inline(&mut job, q.trim(), 12.0);
                    ui.add(egui::Label::new(job).wrap());
                });
            ui.add_space(3.0);
        } else {
            let mut job = egui::text::LayoutJob::default();
            append_inline(&mut job, line, 12.5);
            ui.add(egui::Label::new(job).wrap());
        }
    }
}

pub(crate) fn primary_button(ui: &mut egui::Ui, p: &ThemePalette, label: &str) -> egui::Response {
    primary_button_state(ui, p, label, true, None, None)
}

/// Primary button with explicit enabled/disabled, hover, press, and disabled-reason tooltip.
pub(crate) fn primary_button_state(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    enabled: bool,
    disabled_reason: Option<&str>,
    min_width: Option<f32>,
) -> egui::Response {
    let height = 28.0;
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        if enabled { p.on_primary } else { p.disabled_fg },
    );
    let width = min_width.unwrap_or_else(|| (galley.size().x + 24.0).max(58.0));
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, height),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        let (fill, stroke, text_col) = if !enabled {
            (
                p.disabled_bg,
                egui::Stroke::new(1.0_f32, p.hairline),
                p.disabled_fg,
            )
        } else if response.is_pointer_button_down_on() {
            (
                p.primary_active,
                egui::Stroke::new(1.0_f32, p.primary_active),
                p.on_primary,
            )
        } else if response.hovered() {
            (
                p.primary_hover,
                egui::Stroke::new(1.0_f32, p.primary_hover),
                p.on_primary,
            )
        } else {
            (
                p.primary,
                egui::Stroke::new(1.0_f32, p.primary_hover),
                p.on_primary,
            )
        };
        let draw_rect = if enabled && response.is_pointer_button_down_on() {
            rect.shrink(0.5)
        } else {
            rect
        };
        ui.painter().rect(
            draw_rect,
            egui::CornerRadius::same(8),
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            draw_rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(13.0),
            text_col,
        );
    }
    if !enabled {
        if let Some(reason) = disabled_reason {
            return response.on_hover_text(reason);
        }
    }
    response
}

pub(crate) fn secondary_button(ui: &mut egui::Ui, p: &ThemePalette, label: &str) -> egui::Response {
    secondary_button_state(ui, p, label, true, None)
}

pub(crate) fn secondary_button_state(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    enabled: bool,
    disabled_reason: Option<&str>,
) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .color(if enabled { p.ink } else { p.disabled_fg })
            .size(TEXT_BASE),
    )
    .min_size(egui::vec2(0.0, 28.0))
    .fill(if enabled {
        p.surface_input
    } else {
        p.disabled_bg
    })
    .stroke(egui::Stroke::new(
        1.0_f32,
        if enabled { p.hairline } else { p.hairline_soft },
    ))
    .corner_radius(egui::CornerRadius::same(RADIUS_MD));
    let resp = ui.add_enabled(enabled, btn);
    if !enabled {
        if let Some(reason) = disabled_reason {
            return resp.on_disabled_hover_text(reason);
        }
    }
    resp
}

/// Compact inline action button replacing unstyled `ui.small_button` with unified height, radius, and typography.
pub(crate) fn compact_button(ui: &mut egui::Ui, p: &ThemePalette, label: &str) -> egui::Response {
    compact_button_state(ui, p, label, true)
}

pub(crate) fn compact_button_state(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .color(if enabled { p.body } else { p.disabled_fg })
            .size(TEXT_SM),
    )
    .min_size(egui::vec2(0.0, 24.0))
    .fill(if enabled {
        p.surface_input
    } else {
        p.disabled_bg
    })
    .stroke(egui::Stroke::new(
        1.0_f32,
        if enabled { p.hairline } else { p.hairline_soft },
    ))
    .corner_radius(egui::CornerRadius::same(RADIUS_SM));
    ui.add_enabled(enabled, btn)
}

/// Top-bar mode switcher tab button (clearly distinguishes active mode vs inactive).
pub(crate) fn mode_tab_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    active: bool,
) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .color(if active { p.primary } else { p.body })
            .strong()
            .size(13.0),
    )
    .fill(if active {
        p.primary_tint
    } else {
        egui::Color32::TRANSPARENT
    })
    .stroke(if active {
        egui::Stroke::new(1.0_f32, p.primary)
    } else {
        egui::Stroke::NONE
    })
    .corner_radius(egui::CornerRadius::same(RADIUS_MD));
    ui.add(btn)
}

pub(crate) fn danger_button(ui: &mut egui::Ui, p: &ThemePalette, label: &str) -> egui::Response {
    let button = egui::Button::new(
        egui::RichText::new(label)
            .color(p.error)
            .strong()
            .size(TEXT_BASE),
    )
    .min_size(egui::vec2(0.0, 28.0))
    .fill(p.error_tint)
    .stroke(egui::Stroke::new(1.0_f32, p.error))
    .corner_radius(egui::CornerRadius::same(RADIUS_MD));
    ui.add(button)
}

pub(crate) fn section_header(ui: &mut egui::Ui, p: &ThemePalette, label: &str) {
    ui.label(
        egui::RichText::new(label)
            .size(TEXT_SM)
            .strong()
            .color(p.muted),
    );
}

/// Live WYSIWYG citation preview box showing true superscript vs normal prose rendering.
pub(crate) fn citation_preview_box(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    in_text: &str,
    superscript: bool,
    is_zh: bool,
) {
    egui::Frame::NONE
        .fill(p.surface_input)
        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
        .corner_radius(egui::CornerRadius::same(RADIUS_MD))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2((ui.available_width()).max(180.0), 26.0),
                egui::Sense::hover(),
            );
            let painter = ui.painter();
            let prefix = if is_zh { "正文示例" } else { "Sample text" };
            let suffix = if is_zh { "。" } else { "." };
            let body_font = egui::FontId::proportional(13.0);
            let base_y = rect.center().y + 2.0;

            let prefix_galley =
                painter.layout_no_wrap(prefix.to_owned(), body_font.clone(), p.body);
            let prefix_w = prefix_galley.size().x;
            painter.galley(
                egui::pos2(rect.left(), base_y - prefix_galley.size().y * 0.5),
                prefix_galley,
                p.body,
            );

            let cite_display = if in_text.is_empty() { "[1]" } else { in_text };
            let cite_font = if superscript {
                egui::FontId::proportional(9.5)
            } else {
                body_font.clone()
            };
            let cite_color = if in_text.is_empty() {
                p.muted_soft
            } else {
                p.primary
            };
            let cite_galley =
                painter.layout_no_wrap(cite_display.to_owned(), cite_font, cite_color);
            let cite_w = cite_galley.size().x;
            let cite_x = rect.left() + prefix_w + if superscript { 2.0 } else { 4.0 };
            let cite_y = if superscript {
                base_y - cite_galley.size().y * 0.95
            } else {
                base_y - cite_galley.size().y * 0.5
            };
            painter.galley(egui::pos2(cite_x, cite_y), cite_galley, cite_color);

            let suffix_galley = painter.layout_no_wrap(suffix.to_owned(), body_font, p.body);
            painter.galley(
                egui::pos2(cite_x + cite_w + 1.0, base_y - suffix_galley.size().y * 0.5),
                suffix_galley,
                p.body,
            );
        });
}

pub(crate) fn sidebar_nav_item(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: Icon,
    selected: bool,
    label: &str,
    count: Option<usize>,
) -> egui::Response {
    let desired = egui::vec2(ui.available_width(), 30.0);
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            p.primary_tint
        } else if response.hovered() {
            p.surface_card
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(RADIUS_MD), bg);
        if selected {
            let accent = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 2.0, rect.top() + 6.0),
                egui::vec2(3.0, rect.height() - 12.0),
            );
            ui.painter()
                .rect_filled(accent, egui::CornerRadius::same(2), p.primary);
        }
        let icon_color = if selected { p.primary } else { p.muted };
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 18.0, rect.center().y),
            egui::vec2(14.5, 14.5),
        );
        paint_icon(ui.painter(), icon_rect, icon, icon_color);

        let text_color = if selected { p.ink } else { p.body };
        ui.painter().text(
            egui::pos2(rect.left() + 33.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.0),
            text_color,
        );
        if let Some(n) = count {
            ui.painter().text(
                egui::pos2(rect.right() - 10.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                n.to_string(),
                egui::FontId::proportional(11.5),
                if selected { p.primary } else { p.muted },
            );
        }
    }
    response
}

pub(crate) fn sidebar_footer_item(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    icon: Icon,
    label: &str,
) -> egui::Response {
    let desired = egui::vec2(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(RADIUS_MD), p.surface_card);
        }
        let icon_color = if response.hovered() { p.ink } else { p.muted };
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 18.0, rect.center().y),
            egui::vec2(15.0, 15.0),
        );
        paint_icon(ui.painter(), icon_rect, icon, icon_color);
        ui.painter().text(
            egui::pos2(rect.left() + 33.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.0),
            if response.hovered() { p.ink } else { p.body },
        );
    }
    response
}

/// Modern rounded-square checkbox with terracotta accent fill and crisp white check / dash.
pub(crate) fn clean_checkbox(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    checked: bool,
    indeterminate: bool,
) -> egui::Response {
    let (hit_rect, response) = ui.allocate_exact_size(egui::vec2(18.0, 20.0), egui::Sense::click());
    if ui.is_rect_visible(hit_rect) {
        let box_rect = egui::Rect::from_center_size(hit_rect.center(), egui::vec2(15.5, 15.5));
        let radius = egui::CornerRadius::same(4);
        let filled = checked || indeterminate;
        let fill = if filled {
            if response.hovered() {
                p.primary_hover
            } else {
                p.primary
            }
        } else if response.hovered() {
            p.surface_card
        } else {
            egui::Color32::TRANSPARENT
        };
        let stroke = if filled {
            egui::Stroke::NONE
        } else {
            egui::Stroke::new(
                1.25_f32,
                if response.hovered() {
                    p.primary
                } else {
                    p.muted_soft
                },
            )
        };
        ui.painter()
            .rect(box_rect, radius, fill, stroke, egui::StrokeKind::Inside);

        let c = box_rect.center();
        let mark_stroke = egui::Stroke::new(1.8_f32, egui::Color32::WHITE);
        if checked {
            ui.painter().line_segment(
                [
                    egui::pos2(c.x - 3.6, c.y + 0.2),
                    egui::pos2(c.x - 1.0, c.y + 2.8),
                ],
                mark_stroke,
            );
            ui.painter().line_segment(
                [
                    egui::pos2(c.x - 1.0, c.y + 2.8),
                    egui::pos2(c.x + 3.8, c.y - 2.7),
                ],
                mark_stroke,
            );
        } else if indeterminate {
            ui.painter().line_segment(
                [egui::pos2(c.x - 3.5, c.y), egui::pos2(c.x + 3.5, c.y)],
                mark_stroke,
            );
        }
    }
    response
}

pub(crate) fn status_badge(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    raw_status: &str,
    label: &str,
) -> egui::Rect {
    let (fg, bg) = match raw_status {
        "Read" => (p.success, p.success_tint),
        "Reading" => (p.accent_teal, p.accent_teal_tint),
        _ => (p.warning, p.warning_tint),
    };
    let resp = egui::Frame::NONE
        .fill(bg)
        .corner_radius(egui::CornerRadius::same(RADIUS_PILL))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(label).size(TEXT_XS).color(fg).strong())
                    .selectable(false),
            );
        })
        .response;
    if ui.rect_contains_pointer(resp.rect) {
        ui.painter().rect_stroke(
            resp.rect,
            egui::CornerRadius::same(RADIUS_PILL),
            egui::Stroke::new(1.0_f32, fg),
            egui::StrokeKind::Inside,
        );
    }
    resp.rect
}

#[derive(Default)]
pub(crate) struct ModelPickerEvent {
    pub selected: Option<String>,
    pub refresh: bool,
    pub reasoning_effort: Option<String>,
    pub open_manage: bool,
}

/// Draw crisp Antigravity-style window controls (`─`, `□`, `×`) in a right-to-left toolbar.
pub(crate) fn window_controls(ui: &mut egui::Ui, ctx: &egui::Context, p: &ThemePalette) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let btn_size = egui::vec2(30.0, 28.0);

    // Close `×`
    let (close_rect, close_resp) = ui.allocate_exact_size(btn_size, egui::Sense::click());
    if ui.is_rect_visible(close_rect) {
        if close_resp.hovered() {
            ui.painter()
                .rect_filled(close_rect, egui::CornerRadius::same(6), p.error);
        }
        let c = close_rect.center();
        let fg = if close_resp.hovered() {
            egui::Color32::WHITE
        } else {
            p.muted
        };
        let s = egui::Stroke::new(1.4_f32, fg);
        ui.painter()
            .line_segment([egui::pos2(c.x - 4.2, c.y - 4.2), egui::pos2(c.x + 4.2, c.y + 4.2)], s);
        ui.painter()
            .line_segment([egui::pos2(c.x + 4.2, c.y - 4.2), egui::pos2(c.x - 4.2, c.y + 4.2)], s);
    }
    if close_resp.clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    // Maximize / Restore `□`
    let (max_rect, max_resp) = ui.allocate_exact_size(btn_size, egui::Sense::click());
    if ui.is_rect_visible(max_rect) {
        if max_resp.hovered() {
            ui.painter()
                .rect_filled(max_rect, egui::CornerRadius::same(6), p.surface_card);
        }
        let c = max_rect.center();
        let fg = if max_resp.hovered() { p.ink } else { p.muted };
        let s = egui::Stroke::new(1.3_f32, fg);
        if is_maximized {
            let front = egui::Rect::from_center_size(egui::pos2(c.x - 1.2, c.y + 1.2), egui::vec2(7.0, 7.0));
            ui.painter()
                .rect_stroke(front, egui::CornerRadius::same(1), s, egui::StrokeKind::Inside);
            ui.painter().line_segment(
                [egui::pos2(c.x - 2.0, c.y - 4.5), egui::pos2(c.x + 4.5, c.y - 4.5)],
                s,
            );
            ui.painter().line_segment(
                [egui::pos2(c.x + 4.5, c.y - 4.5), egui::pos2(c.x + 4.5, c.y + 2.0)],
                s,
            );
        } else {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(8.6, 8.6));
            ui.painter()
                .rect_stroke(box_r, egui::CornerRadius::same(1), s, egui::StrokeKind::Inside);
        }
    }
    if max_resp.clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
    }

    // Minimize `─`
    let (min_rect, min_resp) = ui.allocate_exact_size(btn_size, egui::Sense::click());
    if ui.is_rect_visible(min_rect) {
        if min_resp.hovered() {
            ui.painter()
                .rect_filled(min_rect, egui::CornerRadius::same(6), p.surface_card);
        }
        let c = min_rect.center();
        let fg = if min_resp.hovered() { p.ink } else { p.muted };
        ui.painter().line_segment(
            [egui::pos2(c.x - 4.5, c.y), egui::pos2(c.x + 4.5, c.y)],
            egui::Stroke::new(1.4_f32, fg),
        );
    }
    if min_resp.clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
}

/// Enable dragging and double-click maximize on empty areas of a frameless titlebar.
pub(crate) fn titlebar_drag_behavior(ctx: &egui::Context, bar_rect: egui::Rect, ui: &mut egui::Ui) {
    let drag_resp = ui.interact(
        bar_rect,
        egui::Id::new("frameless_titlebar_drag"),
        egui::Sense::click_and_drag(),
    );
    if drag_resp.double_clicked() {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
    } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

/// Edge-resize handles for a frameless (`with_decorations(false)`) native window.
pub(crate) fn handle_window_resize_edges(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let screen = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let m = 5.0;
    let left = pos.x <= screen.left() + m;
    let right = pos.x >= screen.right() - m;
    let top = pos.y <= screen.top() + m;
    let bottom = pos.y >= screen.bottom() - m;
    let dir = match (left, right, top, bottom) {
        (true, false, true, false) => Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe)),
        (false, true, true, false) => Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw)),
        (true, false, false, true) => Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw)),
        (false, true, false, true) => Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe)),
        (true, false, false, false) => Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal)),
        (false, true, false, false) => Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal)),
        (false, false, true, false) => Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical)),
        (false, false, false, true) => Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical)),
        _ => None,
    };
    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
        }
    }
}

/// Four-point starlight sparkle icon (brand-colored by model family, zero-tofu vector).
pub(crate) fn paint_model_sparkle(painter: &egui::Painter, center: egui::Pos2, r: f32, model: &str) {
    let low = model.to_ascii_lowercase();
    let col = if low.contains("claude") || low.contains("sonnet") || low.contains("opus") {
        egui::Color32::from_rgb(218, 114, 78)
    } else if low.contains("gemini") || low.contains("google") {
        egui::Color32::from_rgb(84, 138, 246)
    } else if low.contains("deepseek") {
        egui::Color32::from_rgb(98, 122, 245)
    } else if low.contains("gpt") || low.contains("o1") || low.contains("o3") || low.contains("o4") {
        egui::Color32::from_rgb(64, 168, 136)
    } else {
        egui::Color32::from_rgb(142, 114, 236)
    };
    let inner = r * 0.28;
    let pts = vec![
        egui::pos2(center.x, center.y - r),
        egui::pos2(center.x + inner, center.y - inner),
        egui::pos2(center.x + r, center.y),
        egui::pos2(center.x + inner, center.y + inner),
        egui::pos2(center.x, center.y + r),
        egui::pos2(center.x - inner, center.y + inner),
        egui::pos2(center.x - r, center.y),
        egui::pos2(center.x - inner, center.y - inner),
    ];
    painter.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
}

/// Subtle animated starlight gradient accent strip + floating sparkle particles for AI composer.
pub(crate) fn paint_ai_composer_glow(
    ctx: &egui::Context,
    painter: &egui::Painter,
    rect: egui::Rect,
    dark: bool,
    busy: bool,
) {
    let t = ctx.input(|i| i.time) as f32;
    let clip = painter.with_clip_rect(rect);
    let top_band = egui::Rect::from_min_max(
        rect.min,
        egui::pos2(rect.max.x, (rect.min.y + 3.0).min(rect.max.y)),
    );
    let segs = 24usize;
    let seg_w = top_band.width() / segs as f32;
    for i in 0..segs {
        let u = i as f32 / segs as f32;
        let wave = 0.5 + 0.5 * (u * 5.0 - t * if busy { 3.2 } else { 1.0 }).sin();
        let r = (110.0 + 115.0 * wave) as u8;
        let g = (115.0 + 45.0 * (1.0 - wave)) as u8;
        let b = (238.0 - 90.0 * wave) as u8;
        let alpha = if dark {
            if busy { 185 } else { 115 }
        } else if busy {
            165
        } else {
            95
        };
        let sr = egui::Rect::from_min_size(
            egui::pos2(top_band.left() + i as f32 * seg_w, top_band.top()),
            egui::vec2(seg_w + 0.8, 2.2),
        );
        clip.rect_filled(
            sr,
            egui::CornerRadius::ZERO,
            egui::Color32::from_rgba_unmultiplied(r, g, b, alpha),
        );
    }
    // Floating starlight micro-particles across the top margin of the input card
    let particles = if busy { 14 } else { 8 };
    for i in 0..particles {
        let fi = i as f32;
        let px = rect.left() + ((fi * 0.137 + t * (0.04 + (i % 3) as f32 * 0.015)).fract()) * rect.width();
        let py = rect.top() + 5.0 + ((fi * 3.1 + t * 0.9).sin() * 0.5 + 0.5) * 14.0;
        let twinkle = 0.35 + 0.65 * (t * (1.8 + (i % 4) as f32 * 0.6) + fi).sin().abs();
        let alpha = (twinkle * if busy { 190.0 } else { 110.0 }) as u8;
        let col = if i % 2 == 0 {
            egui::Color32::from_rgba_unmultiplied(128, 138, 250, alpha)
        } else {
            egui::Color32::from_rgba_unmultiplied(228, 140, 108, alpha)
        };
        clip.circle_filled(egui::pos2(px, py), if i % 3 == 0 { 1.6 } else { 1.1 }, col);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(if busy { 36 } else { 70 }));
}

/// Reasoning effort short badge label (`低` / `中` / `高`).
pub(crate) fn reasoning_effort_short(effort: &str, is_zh: bool) -> Option<&'static str> {
    match effort.trim() {
        "low" => Some(if is_zh { "低" } else { "Low" }),
        "medium" => Some(if is_zh { "中" } else { "Med" }),
        "high" => Some(if is_zh { "高" } else { "High" }),
        _ => None,
    }
}

/// Case-insensitive multi-token substring match (does not require prefix match).
pub(crate) fn matches_model_query(model: &str, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    let low = model.to_ascii_lowercase();
    q.split_whitespace().all(|tok| low.contains(tok))
}

/// Compact pill-style model trigger button (Fig 5 style: sparkle + model name + reasoning badge + chevron).
pub(crate) fn model_pill_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    model: &str,
    reasoning_effort: &str,
    max_width: f32,
    is_zh: bool,
) -> egui::Response {
    let badge = reasoning_effort_short(reasoning_effort, is_zh);
    let display = if model.trim().is_empty() {
        if is_zh { "选择模型" } else { "Model" }
    } else {
        model.trim()
    };
    let text_galley = ui.painter().layout_no_wrap(
        display.to_owned(),
        egui::FontId::proportional(12.0),
        p.ink,
    );
    let badge_w = if badge.is_some() { 22.0 } else { 0.0 };
    let desired_w = (26.0 + text_galley.size().x + badge_w + 22.0).clamp(92.0, max_width.max(92.0));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, 28.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            p.surface_card
        } else {
            p.canvas
        };
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(RADIUS_PILL),
            fill,
            egui::Stroke::new(1.0_f32, if resp.hovered() { p.primary } else { p.hairline }),
            egui::StrokeKind::Inside,
        );
        paint_model_sparkle(
            ui.painter(),
            egui::pos2(rect.left() + 13.0, rect.center().y),
            5.5,
            display,
        );
        let right_reserve = 18.0 + badge_w;
        let text_clip = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 23.0, rect.top()),
            egui::pos2(rect.right() - right_reserve, rect.bottom()),
        );
        ui.painter().with_clip_rect(text_clip).galley(
            egui::pos2(rect.left() + 23.0, rect.center().y - text_galley.size().y * 0.5),
            text_galley,
            p.ink,
        );
        if let Some(b) = badge {
            let bx = rect.right() - 18.0 - badge_w * 0.5;
            ui.painter().text(
                egui::pos2(bx, rect.center().y),
                egui::Align2::CENTER_CENTER,
                b,
                egui::FontId::proportional(11.5),
                egui::Color32::from_rgb(104, 126, 248),
            );
        }
        let cx = rect.right() - 10.5;
        let cy = rect.center().y;
        let stroke = egui::Stroke::new(1.3_f32, p.muted);
        ui.painter()
            .line_segment([egui::pos2(cx - 3.0, cy - 1.5), egui::pos2(cx, cy + 1.8)], stroke);
        ui.painter()
            .line_segment([egui::pos2(cx, cy + 1.8), egui::pos2(cx + 3.0, cy - 1.5)], stroke);
    }
    resp
}

/// Compact dropdown trigger button with vector chevron (zero-tofu safe).
pub(crate) fn model_trigger_button(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    width: f32,
    height: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            p.surface_card
        } else {
            p.surface_input
        };
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(RADIUS_MD),
            fill,
            egui::Stroke::new(1.0_f32, if resp.hovered() { p.primary } else { p.hairline }),
            egui::StrokeKind::Inside,
        );
        let text_clip = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 8.0, rect.top()),
            egui::pos2(rect.right() - 20.0, rect.bottom()),
        );
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            egui::FontId::proportional(12.0),
            p.ink,
        );
        ui.painter().with_clip_rect(text_clip).galley(
            egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y * 0.5),
            galley,
            p.ink,
        );
        let cx = rect.right() - 11.0;
        let cy = rect.center().y;
        let stroke = egui::Stroke::new(1.4_f32, p.muted);
        ui.painter()
            .line_segment([egui::pos2(cx - 3.5, cy - 1.5), egui::pos2(cx, cy + 2.0)], stroke);
        ui.painter()
            .line_segment([egui::pos2(cx, cy + 2.0), egui::pos2(cx + 3.5, cy - 1.5)], stroke);
    }
    resp
}

/// Antigravity-style floating Model & Reasoning Effort popover (Fig 6):
/// - Never collapses to 2 rows after refresh;
/// - Supports user-configured visible model whitelist + arbitrary substring search;
/// - Includes animated starlight gradient Reasoning Effort slider (`关闭` / `Low` / `Medium` / `High`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn searchable_model_popup(
    ctx: &egui::Context,
    p: &ThemePalette,
    id: egui::Id,
    anchor: egui::Rect,
    is_open: &mut bool,
    opened_this_frame: bool,
    focus_search: bool,
    search: &mut String,
    current_model: &str,
    models: &[String],
    reasoning_effort: &str,
    show_reasoning: bool,
    is_zh: bool,
) -> ModelPickerEvent {
    let mut ev = ModelPickerEvent::default();
    if !*is_open {
        return ev;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *is_open = false;
        return ev;
    }

    let matched: Vec<&String> = models
        .iter()
        .filter(|m| matches_model_query(m, search))
        .collect();

    let screen = ctx.screen_rect();
    let popup_w = anchor.width().clamp(305.0, 380.0).min(screen.width() - 16.0);
    let list_h = if matched.is_empty() {
        64.0
    } else {
        (matched.len() as f32 * 35.0 + 6.0).clamp(76.0, 265.0)
    };
    let footer_h = if show_reasoning { 88.0 } else { 0.0 };
    let est_h = (92.0 + list_h + footer_h).min(screen.height() - 24.0);

    let x = anchor
        .left()
        .clamp(screen.left() + 8.0, (screen.right() - popup_w - 8.0).max(screen.left() + 8.0));
    let space_above = anchor.top() - screen.top() - 8.0;
    let space_below = screen.bottom() - anchor.bottom() - 8.0;
    // Prefer opening upward when anchored near bottom (like Fig 5/Fig 6), otherwise wherever fits best.
    let y = if space_above >= est_h || (space_above > space_below && space_below < est_h) {
        (anchor.top() - est_h - 6.0).max(screen.top() + 8.0)
    } else {
        (anchor.bottom() + 6.0).min((screen.bottom() - est_h - 8.0).max(screen.top() + 8.0))
    };

    let area_resp = egui::Area::new(id)
        .order(egui::Order::Tooltip)
        .fixed_pos(egui::pos2(x, y))
        .show(ctx, |ui| {
            let shadow = egui::epaint::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 2,
                color: egui::Color32::from_black_alpha(75),
            };
            egui::Frame::NONE
                .fill(p.surface_input)
                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                .shadow(shadow)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(popup_w - 24.0);
                    // Header row: "模型" + manage + refresh
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if is_zh { "模型" } else { "Models" })
                                .size(12.5)
                                .strong()
                                .color(p.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button(if is_zh { "刷新" } else { "Refresh" })
                                .on_hover_text(if is_zh {
                                    "从 API 重新拉取模型列表"
                                } else {
                                    "Refresh models from API"
                                })
                                .clicked()
                            {
                                ev.refresh = true;
                            }
                            if show_reasoning
                                && ui
                                    .small_button(if is_zh { "筛选显示" } else { "Filter" })
                                    .on_hover_text(if is_zh {
                                        "在设置中勾选只显示常用模型"
                                    } else {
                                        "Choose visible models in Settings"
                                    })
                                    .clicked()
                            {
                                ev.open_manage = true;
                                *is_open = false;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    // Compact search bar (only prominent when > 6 models or searching)
                    if models.len() > 6 || !search.is_empty() {
                        egui::Frame::NONE
                            .fill(p.canvas)
                            .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (sr, _) = ui.allocate_exact_size(
                                        egui::vec2(13.0, 13.0),
                                        egui::Sense::hover(),
                                    );
                                    paint_icon(ui.painter(), sr, Icon::Search, p.muted_soft);
                                    let te = ui.add(
                                        egui::TextEdit::singleline(search)
                                            .frame(false)
                                            .desired_width((ui.available_width() - 20.0).max(120.0))
                                            .hint_text(if is_zh {
                                                "搜索模型…"
                                            } else {
                                                "Search models…"
                                            }),
                                    );
                                    if focus_search {
                                        te.request_focus();
                                    }
                                    if !search.is_empty() && ui.small_button("×").clicked() {
                                        search.clear();
                                    }
                                });
                            });
                        ui.add_space(6.0);
                    }

                    if models.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(if is_zh {
                                "暂无模型，请点右上角「刷新」或在设置中测试连接。"
                            } else {
                                "No models yet. Click Refresh or test connection in Settings."
                            })
                            .size(12.0)
                            .color(p.muted),
                        );
                        ui.add_space(8.0);
                    } else if matched.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(if is_zh {
                                "没有匹配的模型。"
                            } else {
                                "No matching models."
                            })
                            .size(12.0)
                            .color(p.muted),
                        );
                        ui.add_space(8.0);
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt((id, "scroll"))
                            .min_scrolled_height(list_h)
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width((popup_w - 34.0).max(180.0));
                                for name in matched {
                                    let is_cur = name == current_model;
                                    let (row_rect, row_resp) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), 33.0),
                                        egui::Sense::click(),
                                    );
                                    if ui.is_rect_visible(row_rect) {
                                        let bg = if is_cur {
                                            p.primary_tint
                                        } else if row_resp.hovered() {
                                            p.surface_card
                                        } else {
                                            egui::Color32::TRANSPARENT
                                        };
                                        let stroke = if is_cur {
                                            egui::Stroke::new(1.0_f32, p.primary)
                                        } else {
                                            egui::Stroke::NONE
                                        };
                                        ui.painter().rect(
                                            row_rect,
                                            egui::CornerRadius::same(RADIUS_MD),
                                            bg,
                                            stroke,
                                            egui::StrokeKind::Inside,
                                        );
                                        paint_model_sparkle(
                                            ui.painter(),
                                            egui::pos2(row_rect.left() + 14.0, row_rect.center().y),
                                            5.5,
                                            name,
                                        );
                                        let text_clip = egui::Rect::from_min_max(
                                            egui::pos2(row_rect.left() + 26.0, row_rect.top()),
                                            egui::pos2(row_rect.right() - 24.0, row_rect.bottom()),
                                        );
                                        let galley = ui.painter().layout_no_wrap(
                                            name.clone(),
                                            egui::FontId::proportional(12.5),
                                            if is_cur { p.ink } else { p.body },
                                        );
                                        ui.painter().with_clip_rect(text_clip).galley(
                                            egui::pos2(
                                                row_rect.left() + 26.0,
                                                row_rect.center().y - galley.size().y * 0.5,
                                            ),
                                            galley,
                                            if is_cur { p.ink } else { p.body },
                                        );
                                        if is_cur {
                                            let cx = row_rect.right() - 14.0;
                                            let cy = row_rect.center().y;
                                            let cs = egui::Stroke::new(1.6_f32, p.ink);
                                            ui.painter().line_segment(
                                                [egui::pos2(cx - 4.0, cy), egui::pos2(cx - 1.2, cy + 3.0)],
                                                cs,
                                            );
                                            ui.painter().line_segment(
                                                [egui::pos2(cx - 1.2, cy + 3.0), egui::pos2(cx + 4.2, cy - 3.2)],
                                                cs,
                                            );
                                        }
                                    }
                                    if row_resp.on_hover_text(name).clicked() {
                                        ev.selected = Some(name.clone());
                                        *is_open = false;
                                    }
                                    ui.add_space(2.0);
                                }
                            });
                    }

                    // Fig 6: Animated starlight gradient Reasoning Effort slider
                    if show_reasoning {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(8.0);
                        let levels = [
                            ("", if is_zh { "默认" } else { "Default" }),
                            ("low", "Low"),
                            ("medium", "Medium"),
                            ("high", "High"),
                        ];
                        let cur_idx = levels
                            .iter()
                            .position(|(k, _)| *k == reasoning_effort.trim())
                            .unwrap_or(0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(if is_zh {
                                    "推理等级"
                                } else {
                                    "Reasoning effort"
                                })
                                .size(12.5)
                                .color(p.muted),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(levels[cur_idx].1)
                                        .size(12.5)
                                        .strong()
                                        .color(if cur_idx == 0 {
                                            p.muted
                                        } else {
                                            egui::Color32::from_rgb(96, 120, 248)
                                        }),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        let track_w = ui.available_width();
                        let (track_rect, track_resp) = ui.allocate_exact_size(
                            egui::vec2(track_w, 28.0),
                            egui::Sense::click_and_drag(),
                        );
                        if track_resp.clicked() || track_resp.dragged() {
                            if let Some(pos) = track_resp.interact_pointer_pos() {
                                let frac = ((pos.x - track_rect.left() - 14.0)
                                    / (track_rect.width() - 28.0).max(1.0))
                                .clamp(0.0, 1.0);
                                let new_idx = (frac * 3.0).round() as usize;
                                if new_idx != cur_idx {
                                    ev.reasoning_effort = Some(levels[new_idx].0.to_owned());
                                }
                            }
                        }
                        if ui.is_rect_visible(track_rect) {
                            let r = egui::CornerRadius::same(RADIUS_PILL);
                            ui.painter().rect(
                                track_rect,
                                r,
                                p.surface_card,
                                egui::Stroke::new(1.0_f32, p.hairline),
                                egui::StrokeKind::Inside,
                            );
                            let frac = cur_idx as f32 / 3.0;
                            let thumb_x = track_rect.left() + 14.0 + frac * (track_rect.width() - 28.0);
                            // Blue-violet gradient fill up to thumb
                            if cur_idx > 0 {
                                let fill_rect = egui::Rect::from_min_max(
                                    track_rect.min,
                                    egui::pos2((thumb_x + 12.0).min(track_rect.right()), track_rect.max.y),
                                );
                                let clip = ui.painter().with_clip_rect(fill_rect);
                                let segs = 18usize;
                                let sw = fill_rect.width() / segs as f32;
                                for s in 0..segs {
                                    let u = s as f32 / segs as f32;
                                    let c = egui::Color32::from_rgb(
                                        (72.0 + 76.0 * u) as u8,
                                        (102.0 - 16.0 * u) as u8,
                                        (236.0 + 10.0 * u) as u8,
                                    );
                                    clip.rect_filled(
                                        egui::Rect::from_min_size(
                                            egui::pos2(fill_rect.left() + s as f32 * sw, fill_rect.top()),
                                            egui::vec2(sw + 1.0, fill_rect.height()),
                                        ),
                                        if s == 0 {
                                            egui::CornerRadius { nw: 14, sw: 14, ne: 0, se: 0 }
                                        } else {
                                            egui::CornerRadius::ZERO
                                        },
                                        c,
                                    );
                                }
                                // Animated twinkling starlight particles inside the active gradient track
                                let t = ctx.input(|i| i.time) as f32;
                                for k in 0..9 {
                                    let fk = k as f32;
                                    let px = fill_rect.left()
                                        + 8.0
                                        + ((fk * 0.23 + t * 0.06).fract())
                                            * (fill_rect.width() - 16.0).max(1.0);
                                    let py = fill_rect.top()
                                        + 5.0
                                        + ((fk * 2.1 + t * 0.7).sin() * 0.5 + 0.5)
                                            * (fill_rect.height() - 10.0);
                                    let a = (110.0 + 135.0 * (t * 2.2 + fk).sin().abs()) as u8;
                                    clip.circle_filled(
                                        egui::pos2(px, py),
                                        if k % 3 == 0 { 1.7 } else { 1.1 },
                                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, a),
                                    );
                                }
                                ctx.request_repaint_after(std::time::Duration::from_millis(55));
                            }
                            // Stop dots
                            for step in 0..4 {
                                let dx = track_rect.left() + 14.0 + (step as f32 / 3.0) * (track_rect.width() - 28.0);
                                if step != cur_idx {
                                    ui.painter().circle_filled(
                                        egui::pos2(dx, track_rect.center().y),
                                        2.0,
                                        if step < cur_idx {
                                            egui::Color32::from_white_alpha(150)
                                        } else {
                                            p.muted_soft
                                        },
                                    );
                                }
                            }
                            // Crisp circular white thumb
                            ui.painter().circle(
                                egui::pos2(thumb_x, track_rect.center().y),
                                12.0,
                                egui::Color32::WHITE,
                                egui::Stroke::new(1.0_f32, egui::Color32::from_black_alpha(30)),
                            );
                        }
                    }
                });
        });

    if !opened_this_frame && *is_open && ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            let popup_rect = area_resp.response.rect;
            if !popup_rect.contains(pos) && !anchor.contains(pos) {
                *is_open = false;
            }
        }
    }
    ev
}

/// Refined editorial context menu styling & helpers (compact width, shortcut hints, hover tint).
pub(crate) fn apply_context_menu_style(ui: &mut egui::Ui, p: &ThemePalette) {
    ui.set_min_width(184.0);
    ui.set_max_width(214.0);
    ui.spacing_mut().item_spacing = egui::vec2(6.0, 2.0);
    ui.spacing_mut().button_padding = egui::vec2(10.0, 5.0);
    let v = ui.visuals_mut();
    v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = egui::Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = p.primary_tint;
    v.widgets.hovered.bg_fill = p.primary_tint;
    v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.ink);
    v.widgets.hovered.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    v.widgets.active.weak_bg_fill = p.primary_tint;
    v.widgets.active.bg_fill = p.primary_tint;
    v.widgets.active.bg_stroke = egui::Stroke::NONE;
    v.widgets.active.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    v.widgets.open.weak_bg_fill = p.primary_tint;
    v.widgets.open.bg_fill = p.primary_tint;
    v.widgets.open.bg_stroke = egui::Stroke::NONE;
    v.widgets.open.corner_radius = egui::CornerRadius::same(RADIUS_SM);
}

pub(crate) fn ctx_menu_item(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    shortcut: Option<&str>,
    enabled: bool,
) -> egui::Response {
    let desired = egui::vec2(ui.available_width().clamp(176.0, 206.0), 27.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);
    if ui.is_rect_visible(rect) {
        if enabled && resp.hovered() {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(RADIUS_SM),
                p.primary_tint,
            );
        }
        let text_color = if !enabled {
            p.disabled_fg
        } else if resp.hovered() {
            p.ink
        } else {
            p.body
        };
        ui.painter().text(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(TEXT_BASE),
            text_color,
        );
        if let Some(sc) = shortcut {
            ui.painter().text(
                egui::pos2(rect.right() - 10.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                sc,
                egui::FontId::proportional(TEXT_XS),
                if enabled { p.muted_soft } else { p.disabled_fg },
            );
        }
    }
    resp
}

pub(crate) fn ctx_menu_danger(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    shortcut: Option<&str>,
) -> egui::Response {
    let desired = egui::vec2(ui.available_width().clamp(176.0, 206.0), 27.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(RADIUS_SM),
                p.error_tint,
            );
        }
        ui.painter().text(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(TEXT_BASE),
            p.error,
        );
        if let Some(sc) = shortcut {
            ui.painter().text(
                egui::pos2(rect.right() - 10.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                sc,
                egui::FontId::proportional(TEXT_XS),
                p.error.gamma_multiply(0.75),
            );
        }
    }
    resp
}

pub(crate) fn ctx_menu_sep(ui: &mut egui::Ui, p: &ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().clamp(176.0, 206.0), 7.0),
        egui::Sense::hover(),
    );
    ui.painter().line_segment(
        [
            egui::pos2(rect.left() + 8.0, rect.center().y),
            egui::pos2(rect.right() - 8.0, rect.center().y),
        ],
        egui::Stroke::new(1.0_f32, p.hairline_soft),
    );
}

/// Fixed-height vertically-centered horizontal row.
/// Unlike `ui.horizontal_centered`, this NEVER expands to consume the parent's full remaining height.
pub(crate) fn row_centered<R>(
    ui: &mut egui::Ui,
    height: f32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::left_to_right(egui::Align::Center),
        add_contents,
    )
    .inner
}

/// Pixel-exact 28px dropdown button replacing `egui::ComboBox` in horizontal toolbars & filter rows.
/// Guarantees 0px vertical offset relative to adjacent labels, pills, and buttons.
pub(crate) fn aligned_dropdown(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    id_salt: impl std::hash::Hash,
    width: f32,
    selected_text: &str,
    add_items: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let popup_id = ui.make_persistent_id(id_salt);
    let is_open = ui.memory(|m| m.is_popup_open(popup_id));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width.max(76.0), 28.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if is_open || resp.hovered() {
            p.surface_card
        } else {
            p.surface_input
        };
        let stroke_col = if is_open {
            p.primary
        } else if resp.hovered() {
            p.muted_soft
        } else {
            p.hairline
        };
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(RADIUS_MD),
            fill,
            egui::Stroke::new(1.0_f32, stroke_col),
            egui::StrokeKind::Inside,
        );
        let text_clip = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 9.0, rect.top()),
            egui::pos2(rect.right() - 22.0, rect.bottom()),
        );
        let galley = ui.painter().layout_no_wrap(
            selected_text.to_owned(),
            egui::FontId::proportional(TEXT_SM),
            p.ink,
        );
        ui.painter().with_clip_rect(text_clip).galley(
            egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y * 0.5),
            galley,
            p.ink,
        );
        // Crisp centered downward chevron
        let cx = rect.right() - 12.0;
        let cy = rect.center().y;
        let s = egui::Stroke::new(1.4_f32, if is_open { p.primary } else { p.muted });
        ui.painter().line_segment([egui::pos2(cx - 3.2, cy - 1.5), egui::pos2(cx, cy + 2.0)], s);
        ui.painter().line_segment([egui::pos2(cx, cy + 2.0), egui::pos2(cx + 3.2, cy - 1.5)], s);
    }
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            apply_context_menu_style(ui, p);
            ui.set_min_width(width.max(124.0));
            ui.vertical(|ui| {
                add_items(ui);
            });
        },
    );
    resp
}

/// Smart right/left-flipping context submenu that NEVER overlaps its parent menu and NEVER jumps to x=8.
pub(crate) fn ctx_submenu(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    id_salt: impl std::hash::Hash,
    label: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let sub_id = ui.make_persistent_id(("ctx_sub", id_salt));
    let active_key = egui::Id::new(("ctx_sub_active_group", ui.layer_id()));
    let desired = egui::vec2(ui.available_width().clamp(176.0, 206.0), 27.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let prev_open = ui
        .ctx()
        .data(|d| d.get_temp::<Option<egui::Id>>(active_key).flatten())
        == Some(sub_id);

    if resp.hovered() || resp.clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(active_key, Some(sub_id)));
    }
    let mut is_open = ui
        .ctx()
        .data(|d| d.get_temp::<Option<egui::Id>>(active_key).flatten())
        == Some(sub_id);

    if ui.is_rect_visible(rect) {
        if resp.hovered() || is_open {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(RADIUS_SM),
                p.primary_tint,
            );
        }
        ui.painter().text(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(TEXT_BASE),
            if resp.hovered() || is_open {
                p.ink
            } else {
                p.body
            },
        );
        let cx = rect.right() - 10.0;
        let cy = rect.center().y;
        let s = egui::Stroke::new(1.3_f32, if is_open { p.primary } else { p.muted });
        ui.painter().line_segment([egui::pos2(cx - 2.0, cy - 3.5), egui::pos2(cx + 2.0, cy)], s);
        ui.painter().line_segment([egui::pos2(cx + 2.0, cy), egui::pos2(cx - 2.0, cy + 3.5)], s);
    }

    if is_open {
        let screen = ui.ctx().screen_rect();
        let est_w = 204.0;
        // Anchor tightly to this trigger item's actual parent menu edge (NOT screen-wide clip_rect!)
        let right_edge = rect.right() + 6.0;
        let left_edge = rect.left() - 6.0;
        let open_right = right_edge + est_w <= screen.right() - 8.0;
        let pos_x = if open_right {
            right_edge + 2.0
        } else {
            (left_edge - est_w - 2.0).max(screen.left() + 8.0)
        };
        let pos_y = rect.top().clamp(screen.top() + 8.0, (screen.bottom() - 160.0).max(8.0));

        let mut close_all = false;
        let area = egui::Area::new(sub_id)
            .order(egui::Order::Tooltip)
            .fixed_pos(egui::pos2(pos_x, pos_y))
            .constrain(true)
            .show(ui.ctx(), |sub_ui| {
                egui::Frame::popup(sub_ui.style())
                    .fill(p.canvas)
                    .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                    .inner_margin(egui::Margin::same(6))
                    .show(sub_ui, |sub_ui| {
                        apply_context_menu_style(sub_ui, p);
                        sub_ui.vertical(|sub_ui| {
                            add_contents(sub_ui);
                        });
                        if sub_ui.input(|i| i.pointer.any_released())
                            && sub_ui.rect_contains_pointer(sub_ui.max_rect())
                        {
                            close_all = true;
                        }
                    });
            });

        // Keep open while pointer is over the trigger row, the bridge gap, or the submenu itself
        if let Some(ptr) = ui.ctx().pointer_latest_pos() {
            let bridge = rect.union(area.response.rect).expand(10.0);
            if prev_open
                && !rect.expand(4.0).contains(ptr)
                && !area.response.rect.expand(6.0).contains(ptr)
                && !bridge.contains(ptr)
            {
                is_open = false;
            }
        }
        if close_all || !is_open {
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<egui::Id>>(active_key, None));
            if close_all {
                ui.close_menu();
            }
        }
    }
}

/// Smooth sliding pill toggle switch for all boolean settings (matching macOS / iOS / Image #2).
pub(crate) fn toggle_switch(ui: &mut egui::Ui, p: &ThemePalette, on: &mut bool) -> egui::Response {
    let desired = egui::vec2(38.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
        let radius = rect.height() * 0.5;
        let off_bg = if resp.hovered() {
            p.surface_card
        } else {
            p.hairline
        };
        let on_bg = if resp.hovered() {
            p.primary_hover
        } else {
            p.primary
        };
        let track_color = egui::Color32::from_rgb(
            (off_bg.r() as f32 + (on_bg.r() as f32 - off_bg.r() as f32) * how_on) as u8,
            (off_bg.g() as f32 + (on_bg.g() as f32 - off_bg.g() as f32) * how_on) as u8,
            (off_bg.b() as f32 + (on_bg.b() as f32 - off_bg.b() as f32) * how_on) as u8,
        );
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(radius.round() as u8),
            track_color,
        );
        let knob_r = radius - 3.0;
        let cx = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        ui.painter().circle(
            egui::pos2(cx, rect.center().y),
            knob_r,
            egui::Color32::WHITE,
            egui::Stroke::new(0.8_f32, egui::Color32::from_black_alpha(28)),
        );
    }
    resp
}

/// Draggable vertical pane splitter (6px invisible hit target + crisp 1px line that highlights on hover/drag).
pub(crate) fn vertical_splitter(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    p: &ThemePalette,
    width: &mut f32,
    min_w: f32,
    max_w: f32,
    avail_h: f32,
) -> egui::Response {
    let id = ui.make_persistent_id(("vsplit", id_salt));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(7.0, avail_h.max(1.0)), egui::Sense::drag());
    let resp = ui.interact(rect, id, egui::Sense::drag()).union(resp);
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if resp.dragged() {
        *width = (*width + resp.drag_delta().x).clamp(min_w, max_w.max(min_w));
    }
    let line_col = if resp.dragged() {
        p.primary
    } else if resp.hovered() {
        p.primary.gamma_multiply(0.7)
    } else {
        p.hairline_soft
    };
    let stroke_w = if resp.hovered() || resp.dragged() {
        2.0_f32
    } else {
        1.0_f32
    };
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        egui::Stroke::new(stroke_w, line_col),
    );
    resp
}

/// Draggable horizontal pane splitter controlling a bottom-docked panel height.
pub(crate) fn horizontal_splitter(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    p: &ThemePalette,
    bottom_h: &mut f32,
    min_h: f32,
    max_h: f32,
    avail_w: f32,
) -> egui::Response {
    let id = ui.make_persistent_id(("hsplit", id_salt));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(avail_w.max(1.0), 7.0), egui::Sense::drag());
    let resp = ui.interact(rect, id, egui::Sense::drag()).union(resp);
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    if resp.dragged() {
        *bottom_h = (*bottom_h - resp.drag_delta().y).clamp(min_h, max_h.max(min_h));
    }
    let line_col = if resp.dragged() {
        p.primary
    } else if resp.hovered() {
        p.primary.gamma_multiply(0.7)
    } else {
        p.hairline_soft
    };
    let stroke_w = if resp.hovered() || resp.dragged() {
        2.0_f32
    } else {
        1.0_f32
    };
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        egui::Stroke::new(stroke_w, line_col),
    );
    resp
}

/// Render the fixed 3-choice academic role icon (`老师` / `学生` / `校友`) inline beside usernames.
/// Renders NOTHING if unset or empty.
pub(crate) fn paint_role_badge(ui: &mut egui::Ui, p: &ThemePalette, role: &str) {
    let (icon, color, tip) = match role.trim() {
        "老师" => (Icon::RoleTeacher, p.primary, "身份：老师"),
        "学生" => (Icon::RoleStudent, p.accent_teal, "身份：学生"),
        "校友" => (Icon::RoleAlumni, p.warning, "身份：校友"),
        _ => return,
    };
    let (r, resp) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
    if ui.is_rect_visible(r) {
        paint_icon(ui.painter(), r.shrink(0.5), icon, color);
    }
    resp.on_hover_text(tip);
}

/// Editorial secondary dialog frame (Hallmark-inspired clean surface, generous padding, crisp hairline).
pub(crate) fn styled_dialog_frame(p: &ThemePalette) -> egui::Frame {
    egui::Frame::NONE
        .fill(p.canvas)
        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
        .corner_radius(egui::CornerRadius::same(RADIUS_LG))
        .inner_margin(egui::Margin::symmetric(20, 18))
}

/// Clean status / verification pill badge (no neon glow, disciplined editorial contrast).
pub(crate) fn status_pill(
    ui: &mut egui::Ui,
    text: &str,
    fg: egui::Color32,
    bg: egui::Color32,
    stroke: egui::Color32,
) {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(TEXT_XS),
        fg,
    );
    let size = egui::vec2(galley.size().x + 14.0, 20.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(RADIUS_PILL),
            bg,
            egui::Stroke::new(1.0_f32, stroke),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            egui::pos2(
                rect.center().x - galley.size().x * 0.5,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            fg,
        );
    }
}

#[cfg(test)]
mod model_search_tests {
    use super::matches_model_query;

    #[test]
    fn matches_any_substring_and_multi_tokens_case_insensitively() {
        let model = "deepseek-v4.1-flash-1214";
        assert!(matches_model_query(model, ""));
        assert!(matches_model_query(model, "4.1"));
        assert!(matches_model_query(model, "FLASH"));
        assert!(matches_model_query(model, "1214"));
        assert!(matches_model_query(model, "deep 4.1 1214"));
        assert!(!matches_model_query(model, "gpt-4o"));
    }
}
