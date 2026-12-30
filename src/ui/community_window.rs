//! Standalone OS window (`egui::ViewportId`) for FolioLab's Public Library & Academic Community.
//! 100% visually unified with the Main Window:
//! - Frameless unified titlebar (drag, double-click maximize, custom `─ □ ×` window controls, edge resize)
//! - Shared `WallpaperEngine` + translucent glass `for_wallpaper` + light/dark `ThemePalette` (zero stark borders)
//! - Centered rounded two-column Settings Modal matching Main Window Image #5 (Appearance/Wallpaper, Locked Verification, Messages, SMTP)
//! - Zero jitter (`ViewportBuilder` receives static open snapshot, never live feedback loop)
//! - Left sidebar footer has Account & Settings on the SAME row; Toast floats strictly inside right content area.

use super::*;
use crate::collab::community_proto::BlogPost;
use crate::community::{
    format_short_time, paint_emoji_picker, search_cn_schools, BlogSubTab, CommunitySettingsTab,
    CommunityTab, MessageCategory, ProfileTab,
};
use crate::wallpaper::WallpaperRegion;

fn trunc_chars(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!(
            "{}…",
            s.chars().take(max.saturating_sub(1)).collect::<String>()
        )
    } else {
        s.to_owned()
    }
}

fn mask_email(email: &str) -> String {
    let Some((user, domain)) = email.split_once('@') else {
        return email.to_owned();
    };
    let head: String = user.chars().take(2).collect();
    format!("{head}***@{domain}")
}

impl PaperApp {
    pub(super) fn draw_community_window(
        &mut self,
        ctx: &egui::Context,
        p: &ThemePalette,
        is_zh: bool,
    ) {
        self.draw_detached_blog_windows(ctx, is_zh);
        if !self.community.open {
            return;
        }
        self.community.poll_feedback_expiry();
        let uid_poll = self.identity.user_id.clone();
        self.community.poll_pool_enrich(&uid_poll);
        self.community.poll_and_settle_theme_proposals(&uid_poll);

        let vp_id = egui::ViewportId::from_hash_of("foliolab_public_community_window");
        let title = if is_zh {
            "FolioLab · 公开文库与博客"
        } else {
            "FolioLab · Public Library & Blog"
        };
        // CRITICAL (Image #1 jitter fix): pass ONLY the immutable open-time snapshot to ViewportBuilder!
        // Never feed live outer_rect/inner_rect back into ViewportBuilder while open.
        let mut builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_decorations(false)
            .with_transparent(false)
            .with_inner_size(
                self.community
                    .open_initial_size
                    .map(|s| [s.x.max(860.0), s.y.max(560.0)])
                    .unwrap_or([1180.0, 780.0]),
            )
            .with_min_inner_size([860.0, 560.0]);
        if let Some(pos) = self.community.open_initial_pos {
            builder = builder.with_position(pos);
        }

        let dark = self.dark_mode;
        let accent = self.accent_preset;
        let _ = p;

        ctx.show_viewport_immediate(vp_id, builder, |child, _| {
            if child.input(|i| i.viewport().close_requested()) {
                if let Some(pos) = self.community.last_pos {
                    self.set_pref("community_win_pos", &format!("{},{}", pos.x, pos.y));
                }
                if let Some(sz) = self.community.last_size {
                    self.set_pref("community_win_size", &format!("{},{}", sz.x, sz.y));
                }
                self.community.open = false;
                self.community.show_settings_modal = false;
                self.community.applied_theme = None;
                self.community.open_frames = 0;
                return;
            }
            crate::theme::handle_window_resize_edges(child);

            self.community.open_frames = self.community.open_frames.saturating_add(1);
            if self.community.open_frames >= 4 {
                child.input(|i| {
                    if let Some(outer) = i.viewport().outer_rect {
                        self.community.last_pos = Some(outer.min);
                    }
                    if let Some(inner) = i.viewport().inner_rect {
                        if inner.width() >= 400.0 && inner.height() >= 300.0 {
                            self.community.last_size = Some(inner.size());
                        }
                    }
                });
            }

            let cp = if self.community.applied_theme != Some((dark, accent)) {
                self.community.applied_theme = Some((dark, accent));
                apply_theme_with_accent(child, dark, accent)
            } else {
                ThemePalette::for_mode_with_accent(dark, accent)
            };

            if self.community.enriching_pool_papers {
                child.request_repaint_after(Duration::from_millis(120));
            }

            // 1. Unified Frameless Titlebar + Top Toolbar (100% Main Window Image #4 match; NO duplicate Settings button!)
            egui::TopBottomPanel::top("community_topbar")
                .exact_height(42.0)
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(cp.sidebar)
                        .inner_margin(egui::Margin::symmetric(12, 7)),
                )
                .show(child, |ui| {
                    let bar_rect = ui.max_rect().expand2(egui::vec2(12.0, 7.0));
                    crate::theme::titlebar_drag_behavior(child, bar_rect, ui);

                    // Subtle bottom hairline divider (matching Main Window light & dark modes — zero stark black border!)
                    ui.painter().hline(
                        bar_rect.x_range(),
                        bar_rect.bottom(),
                        egui::Stroke::new(1.0_f32, cp.hairline_soft),
                    );

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_height(28.0);
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // App Logo + Sidebar collapse toggle
                        let (logo_r, _) =
                            ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                        paint_icon(
                            ui.painter(),
                            egui::Rect::from_center_size(logo_r.center(), egui::vec2(18.0, 18.0)),
                            Icon::Logo,
                            cp.primary,
                        );
                        if icon_button(
                            ui,
                            Icon::PanelLeft {
                                open: !self.community.sidebar_collapsed,
                            },
                            if self.community.sidebar_collapsed {
                                cp.muted
                            } else {
                                cp.ink
                            },
                            cp.surface_card,
                            None,
                            28.0,
                        )
                        .on_hover_text("展开 / 收起左侧栏")
                        .clicked()
                        {
                            self.community.sidebar_collapsed = !self.community.sidebar_collapsed;
                        }

                        // Collapsible Search button (identical to Main Window)
                        Self::search_field(
                            ui,
                            &cp,
                            &mut self.community.global_search,
                            &mut self.community.search_expanded,
                            if is_zh { "搜索文库、文献或博客" } else { "Search" },
                        );

                        // Right-aligned Bilibili shortcuts + Theme + Frameless Window Controls (NO duplicate Settings icon!)
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.set_height(28.0);
                            ui.spacing_mut().item_spacing.x = 5.0;

                            // Unified custom frameless window controls (`─`, `□`, `×`)
                            crate::theme::window_controls(ui, child, &cp);
                            ui.separator();

                            if icon_button(
                                ui,
                                if self.dark_mode {
                                    Icon::Sun
                                } else {
                                    Icon::Moon
                                },
                                cp.muted,
                                cp.surface_card,
                                None,
                                28.0,
                            )
                            .on_hover_text("切换暖纸浅色 / 暖炭深色主题")
                            .clicked()
                            {
                                self.dark_mode = !self.dark_mode;
                                self.save_prefs();
                            }

                            if icon_button(
                                ui,
                                Icon::Clock,
                                if self.community.tab == CommunityTab::History {
                                    cp.primary
                                } else {
                                    cp.muted
                                },
                                cp.surface_card,
                                (self.community.tab == CommunityTab::History)
                                    .then_some(cp.primary_tint),
                                28.0,
                            )
                            .on_hover_text("浏览历史")
                            .clicked()
                            {
                                self.community.tab = CommunityTab::History;
                            }

                            if icon_button(
                                ui,
                                Icon::Star,
                                if self.community.tab == CommunityTab::Bookmarks {
                                    cp.primary
                                } else {
                                    cp.muted
                                },
                                cp.surface_card,
                                (self.community.tab == CommunityTab::Bookmarks)
                                    .then_some(cp.primary_tint),
                                28.0,
                            )
                            .on_hover_text("收藏")
                            .clicked()
                            {
                                self.community.tab = CommunityTab::Bookmarks;
                            }

                            // Bilibili-style Messages dropdown button with red unread badge
                            let total_unread = self.community.total_unread_count();
                            let msg_btn = icon_button(
                                ui,
                                Icon::Bell,
                                if self.community.tab == CommunityTab::Messages {
                                    cp.primary
                                } else {
                                    cp.muted
                                },
                                cp.surface_card,
                                (self.community.tab == CommunityTab::Messages)
                                    .then_some(cp.primary_tint),
                                28.0,
                            )
                            .on_hover_text("消息");
                            if total_unread > 0 {
                                let badge_c = egui::pos2(
                                    msg_btn.rect.right() - 4.0,
                                    msg_btn.rect.top() + 5.0,
                                );
                                ui.painter().circle_filled(badge_c, 6.5, cp.error);
                                ui.painter().text(
                                    badge_c,
                                    egui::Align2::CENTER_CENTER,
                                    if total_unread > 99 {
                                        "99".to_owned()
                                    } else {
                                        total_unread.to_string()
                                    },
                                    egui::FontId::proportional(8.5),
                                    egui::Color32::WHITE,
                                );
                            }
                            let msg_menu_id = ui.make_persistent_id("bili_msg_dropdown");
                            if msg_btn.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(msg_menu_id));
                            }
                            egui::popup_below_widget(
                                ui,
                                msg_menu_id,
                                &msg_btn,
                                egui::PopupCloseBehavior::CloseOnClick,
                                |ui| {
                                    crate::theme::apply_context_menu_style(ui, &cp);
                                    ui.set_min_width(170.0);
                                    let items = [
                                        (
                                            MessageCategory::Replies,
                                            "回复我的",
                                            self.community.unread_count_by_kind("reply"),
                                        ),
                                        (
                                            MessageCategory::Mentions,
                                            "@ 我的",
                                            self.community.unread_count_by_kind("mention"),
                                        ),
                                        (
                                            MessageCategory::Likes,
                                            "收到的赞",
                                            self.community.unread_count_by_kind("like"),
                                        ),
                                        (
                                            MessageCategory::System,
                                            "系统消息",
                                            self.community.unread_count_by_kind("system"),
                                        ),
                                        (
                                            MessageCategory::DirectMessages,
                                            "我的消息",
                                            self.community.unread_dm_count(),
                                        ),
                                    ];
                                    for (cat, label, cnt) in items {
                                        let sc = (cnt > 0).then(|| cnt.to_string());
                                        if crate::theme::ctx_menu_item(
                                            ui,
                                            &cp,
                                            label,
                                            sc.as_deref(),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            self.community.tab = CommunityTab::Messages;
                                            self.community.msg_category = cat;
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                    }
                                },
                            );
                        });
                    });
                });

            // 2. Left Rail (DECLARED BEFORE any bottom toast so toast NEVER intrudes into left sidebar!)
            if !self.community.sidebar_collapsed {
                let left_wp = self.wallpaper.is_active_on(WallpaperRegion::Left);
                egui::SidePanel::left("community_rail")
                    .resizable(false)
                    .exact_width(210.0)
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::NONE
                            .fill(if left_wp { cp.canvas } else { cp.sidebar })
                            .inner_margin(egui::Margin::symmetric(12, 14)),
                    )
                    .show(child, |ui| {
                        let rail_rect = ui.max_rect().expand2(egui::vec2(12.0, 14.0));
                        let rp = if left_wp {
                            self.wallpaper.paint_on_region(
                                child,
                                ui.painter(),
                                rail_rect,
                                WallpaperRegion::Left,
                                &cp,
                                dark,
                            );
                            crate::theme::apply_wallpaper_panel_visuals(ui, &cp, dark)
                        } else {
                            cp
                        };
                        // Crisp 1px vertical hairline on right edge (no stark black border in light mode!)
                        ui.painter().vline(
                            rail_rect.right(),
                            rail_rect.y_range(),
                            egui::Stroke::new(1.0_f32, rp.hairline_soft),
                        );

                        // Bottom Footer: Account + Settings on the SAME ROW (Image #2 fix!)
                        egui::TopBottomPanel::bottom("community_rail_footer")
                            .show_separator_line(false)
                            .frame(
                                egui::Frame::NONE
                                    .fill(egui::Color32::TRANSPARENT)
                                    .inner_margin(egui::Margin::ZERO),
                            )
                            .show_inside(ui, |ui| {
                                ui.separator();
                                ui.add_space(6.0);
                                crate::theme::row_centered(ui, 36.0, |ui| {
                                    let profile_active = self.community.tab == CommunityTab::Profile
                                        && self.community.viewing_user_name.is_none();
                                    let account_w = (ui.available_width() - 36.0).max(110.0);
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(account_w, 34.0),
                                        egui::Sense::click(),
                                    );
                                    if ui.is_rect_visible(rect) {
                                        let bg = if profile_active {
                                            rp.primary_tint
                                        } else if resp.hovered() {
                                            rp.surface_card
                                        } else {
                                            egui::Color32::TRANSPARENT
                                        };
                                        ui.painter().rect_filled(
                                            rect,
                                            egui::CornerRadius::same(RADIUS_MD),
                                            bg,
                                        );
                                        let av = egui::Rect::from_center_size(
                                            egui::pos2(rect.left() + 16.0, rect.center().y),
                                            egui::vec2(24.0, 24.0),
                                        );
                                        self.ensure_avatar_texture(child);
                                        if let Some(tex) = &self.avatar_texture {
                                            ui.painter().image(
                                                tex.id(),
                                                av,
                                                egui::Rect::from_min_max(
                                                    egui::pos2(0.0, 0.0),
                                                    egui::pos2(1.0, 1.0),
                                                ),
                                                egui::Color32::WHITE,
                                            );
                                        } else {
                                            ui.painter().circle_filled(
                                                av.center(),
                                                11.0,
                                                parse_hex_color(&self.identity.user_color),
                                            );
                                            let ch = self
                                                .identity
                                                .user_name
                                                .chars()
                                                .next()
                                                .unwrap_or('U')
                                                .to_uppercase()
                                                .to_string();
                                            ui.painter().text(
                                                av.center(),
                                                egui::Align2::CENTER_CENTER,
                                                ch,
                                                egui::FontId::proportional(11.0),
                                                egui::Color32::WHITE,
                                            );
                                        }
                                        let name_clip = egui::Rect::from_min_max(
                                            egui::pos2(rect.left() + 34.0, rect.top()),
                                            egui::pos2(rect.right() - 6.0, rect.bottom()),
                                        );
                                        let galley = ui.painter().layout_no_wrap(
                                            self.identity.user_name.clone(),
                                            egui::FontId::proportional(TEXT_BASE),
                                            if profile_active { rp.ink } else { rp.body },
                                        );
                                        ui.painter().with_clip_rect(name_clip).galley(
                                            egui::pos2(
                                                rect.left() + 34.0,
                                                rect.center().y - galley.size().y * 0.5,
                                            ),
                                            galley,
                                            if profile_active { rp.ink } else { rp.body },
                                        );
                                    }
                                    if resp.on_hover_text("个人主页与资料").clicked() {
                                        self.community.viewing_user_name = None;
                                        self.community.profile_preview_mode = false;
                                        self.community.profile_tab = ProfileTab::Overview;
                                        self.community.tab = CommunityTab::Profile;
                                    }

                                    // Same-row Settings button right next to Account!
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if icon_button(
                                                ui,
                                                Icon::Settings,
                                                if self.community.show_settings_modal {
                                                    rp.primary
                                                } else {
                                                    rp.muted
                                                },
                                                rp.surface_card,
                                                self.community
                                                    .show_settings_modal
                                                    .then_some(rp.primary_tint),
                                                30.0,
                                            )
                                            .on_hover_text("设置（外观壁纸 · 高校认证 · 消息）")
                                            .clicked()
                                            {
                                                self.community.show_settings_modal = true;
                                            }
                                        },
                                    );
                                });
                            });

                        // Main nav items
                        let total_unread = self.community.total_unread_count();
                        let nav_items = [
                            (
                                CommunityTab::Pools,
                                Icon::Folder,
                                if is_zh { "公开文库池" } else { "Public Pools" },
                                Some(self.community.pools.len()),
                            ),
                            (
                                CommunityTab::Blog,
                                Icon::MessageSquare,
                                if is_zh { "博客" } else { "Blog" },
                                Some(
                                    self.community
                                        .posts
                                        .iter()
                                        .filter(|x| x.visibility != "draft")
                                        .count(),
                                ),
                            ),
                            (
                                CommunityTab::Messages,
                                Icon::Bell,
                                if is_zh { "消息中心" } else { "Messages" },
                                Some(total_unread),
                            ),
                        ];
                        for (tab, icon, label, count) in nav_items {
                            if sidebar_nav_item(
                                ui,
                                &rp,
                                icon,
                                self.community.tab == tab,
                                label,
                                count.filter(|&c| c > 0),
                            )
                            .clicked()
                            {
                                self.community.tab = tab;
                            }
                            ui.add_space(4.0);
                        }
                    });
            }

            // 3. Bottom Toast STRICTLY in the right content area (AFTER SidePanel::left — Image #3 fix!)
            if let Some((ok, msg)) = self.community.feedback.clone() {
                let (fg, bg, stroke) = if ok {
                    (cp.success, cp.success_tint, cp.success)
                } else {
                    (cp.error, cp.error_tint, cp.error)
                };
                egui::TopBottomPanel::bottom("community_content_toast")
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::NONE
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0_f32, stroke))
                            .inner_margin(egui::Margin::symmetric(16, 6)),
                    )
                    .show(child, |ui| {
                        crate::theme::row_centered(ui, 22.0, |ui| {
                            ui.label(egui::RichText::new(&msg).size(TEXT_SM).color(fg));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("×").clicked() {
                                        self.community.feedback = None;
                                        self.community.feedback_expires_at = None;
                                    }
                                },
                            );
                        });
                    });
                child.request_repaint_after(Duration::from_millis(300));
            }

            // 4. Main Content Area with full Wallpaper & Frosted Glass Engine (Image #4 & #8 unified!)
            let center_wp = self.wallpaper.is_active_on(WallpaperRegion::Center);
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(cp.canvas)
                        .inner_margin(egui::Margin::symmetric(22, 16)),
                )
                .show(child, |ui| {
                    let content_rect = ui.max_rect().expand2(egui::vec2(22.0, 16.0));
                    let mp = if center_wp {
                        self.wallpaper.paint_on_region(
                            child,
                            ui.painter(),
                            content_rect,
                            WallpaperRegion::Center,
                            &cp,
                            dark,
                        );
                        crate::theme::apply_wallpaper_panel_visuals(ui, &cp, dark)
                    } else {
                        cp
                    };

                    match self.community.tab {
                        CommunityTab::Pools => self.community_pools_view(child, ui, &mp, is_zh),
                        CommunityTab::Blog => self.community_blog_view(child, ui, &mp, is_zh),
                        CommunityTab::Messages => {
                            self.community_messages_view(child, ui, &mp, is_zh)
                        }
                        CommunityTab::Profile => {
                            self.community_profile_view(child, ui, &mp, is_zh)
                        }
                        CommunityTab::Bookmarks => self.community_bookmarks_view(ui, &mp),
                        CommunityTab::History => self.community_history_view(ui, &mp),
                    }
                });

            // 5. Unified Image #5 Centered Rounded Two-Column Settings Modal
            if self.community.show_settings_modal {
                self.draw_community_settings_modal(child, &cp, is_zh);
            }

            // 6. Publish Settings Modal for Blog
            if self.community.show_publish_modal {
                self.community_publish_modal(child, &cp);
            }
        });
    }

    /// Unified Image #5 Centered Rounded Two-Column Settings Modal inside Community Window
    /// (shares exact layout, cards, search, bottom account badge, and `settings_general` wallpaper engine!)
    fn draw_community_settings_modal(
        &mut self,
        ctx: &egui::Context,
        p: &ThemePalette,
        is_zh: bool,
    ) {
        let screen = ctx.screen_rect();
        let mut close_requested = ctx.input(|i| i.key_pressed(egui::Key::Escape));

        // Dimmed backdrop scrim
        egui::Area::new(egui::Id::new("comm_settings_scrim"))
            .order(egui::Order::Middle)
            .constrain(false)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let resp = ui.allocate_response(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(
                    screen,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_black_alpha(115),
                );
                if resp.clicked() {
                    close_requested = true;
                }
            });

        let modal_w = (screen.width() - 80.0).clamp(720.0, 920.0);
        let modal_h = (screen.height() - 72.0).clamp(480.0, 650.0);
        let rail_w = 212.0;
        let modal_pos = egui::pos2(
            screen.center().x - modal_w * 0.5,
            screen.center().y - modal_h * 0.5,
        );

        egui::Area::new(egui::Id::new("comm_settings_modal_card"))
            .order(egui::Order::Foreground)
            .fixed_pos(modal_pos)
            .show(ctx, |ui| {
                let (card_rect, _) =
                    ui.allocate_exact_size(egui::vec2(modal_w, modal_h), egui::Sense::click());
                let rounding = egui::CornerRadius::same(16);

                let shadow = egui::epaint::Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 2,
                    color: egui::Color32::from_black_alpha(75),
                };
                ui.painter().add(shadow.as_shape(card_rect, rounding));
                ui.painter().rect_filled(card_rect, rounding, p.canvas);

                let rail_bg_rect = egui::Rect::from_min_max(
                    card_rect.min,
                    egui::pos2(card_rect.min.x + rail_w, card_rect.max.y),
                );
                ui.painter().rect_filled(
                    rail_bg_rect,
                    egui::CornerRadius {
                        nw: 16,
                        sw: 16,
                        ne: 0,
                        se: 0,
                    },
                    p.sidebar,
                );
                ui.painter().vline(
                    card_rect.min.x + rail_w,
                    card_rect.y_range(),
                    egui::Stroke::new(1.0_f32, p.hairline),
                );
                ui.painter().rect_stroke(
                    card_rect,
                    rounding,
                    egui::Stroke::new(1.0_f32, p.hairline),
                    egui::StrokeKind::Inside,
                );

                // Left rail
                let rail_inner = egui::Rect::from_min_max(
                    egui::pos2(card_rect.min.x + 12.0, card_rect.min.y + 14.0),
                    egui::pos2(card_rect.min.x + rail_w - 12.0, card_rect.max.y - 14.0),
                );
                let badge_h = 52.0;
                let nav_rect = egui::Rect::from_min_max(
                    rail_inner.min,
                    egui::pos2(rail_inner.max.x, rail_inner.max.y - badge_h - 6.0),
                );
                let q = self.community.settings_search.trim().to_lowercase();
                let matches_q = |kw: &str| q.is_empty() || kw.to_lowercase().contains(&q);

                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(nav_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                    |ui| {
                        ui.set_clip_rect(nav_rect);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.settings_search)
                                .desired_width(nav_rect.width()),
                        );
                        ui.add_space(12.0);
                        section_header(ui, p, if is_zh { "偏好与社区" } else { "Preferences" });
                        ui.add_space(4.0);
                        let tabs = [
                            (
                                CommunitySettingsTab::Appearance,
                                Icon::Settings,
                                if is_zh { "常规与外观" } else { "Appearance" },
                                "外观 主题 浅色 深色 壁纸 透明度 颜色 语言 appearance wallpaper",
                            ),
                            (
                                CommunitySettingsTab::Verification,
                                Icon::ShieldCheck,
                                if is_zh { "高校认证" } else { "Verification" },
                                "高校 认证 邮箱 edu 校友 邀请码 校区 更换 解除 verification",
                            ),
                            (
                                CommunitySettingsTab::Messages,
                                Icon::Bell,
                                if is_zh { "消息通知" } else { "Notifications" },
                                "消息 通知 回复 私信 点赞 notifications",
                            ),
                            (
                                CommunitySettingsTab::Smtp,
                                Icon::Send,
                                if is_zh { "发信邮箱" } else { "SMTP Mail" },
                                "smtp 发信 邮箱 验证码 邮件 mail",
                            ),
                        ];
                        for (st, icon, lbl, kw) in tabs {
                            if matches_q(kw)
                                && sidebar_nav_item(
                                    ui,
                                    p,
                                    icon,
                                    self.community.settings_tab == st,
                                    lbl,
                                    None,
                                )
                                .clicked()
                            {
                                self.community.settings_tab = st;
                            }
                            ui.add_space(2.0);
                        }
                    },
                );

                // Bottom account badge inside settings rail (matching Image #5!)
                let badge_rect = egui::Rect::from_min_max(
                    egui::pos2(rail_inner.min.x, rail_inner.max.y - badge_h),
                    rail_inner.max,
                );
                ui.painter().hline(
                    (card_rect.min.x + 12.0)..=(card_rect.min.x + rail_w - 12.0),
                    badge_rect.min.y,
                    egui::Stroke::new(1.0_f32, p.hairline),
                );
                let badge_click_rect = badge_rect.shrink2(egui::vec2(0.0, 4.0));
                let badge_resp = ui.interact(
                    badge_click_rect,
                    ui.id().with("comm_settings_account_badge"),
                    egui::Sense::click(),
                );
                if badge_resp.hovered() {
                    ui.painter().rect_filled(
                        badge_click_rect,
                        egui::CornerRadius::same(8),
                        p.surface_card,
                    );
                }
                if badge_resp.clicked() {
                    self.community.show_settings_modal = false;
                    self.community.viewing_user_name = None;
                    self.community.profile_tab = ProfileTab::Overview;
                    self.community.tab = CommunityTab::Profile;
                }
                self.ensure_avatar_texture(ctx);
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(badge_rect.shrink2(egui::vec2(6.0, 6.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        ui.set_clip_rect(badge_rect);
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (av, _) =
                            ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                        if let Some(tex) = &self.avatar_texture {
                            ui.painter().image(
                                tex.id(),
                                av,
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                        } else {
                            ui.painter().circle_filled(
                                av.center(),
                                14.0,
                                parse_hex_color(&self.identity.user_color),
                            );
                            let ch = self
                                .identity
                                .user_name
                                .chars()
                                .next()
                                .unwrap_or('U')
                                .to_uppercase()
                                .to_string();
                            ui.painter().text(
                                av.center(),
                                egui::Align2::CENTER_CENTER,
                                ch,
                                egui::FontId::proportional(13.0),
                                egui::Color32::WHITE,
                            );
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                egui::RichText::new(&self.identity.user_name)
                                    .strong()
                                    .size(TEXT_SM)
                                    .color(p.ink),
                            );
                            let sub = if self.community.profile.edu_verified {
                                format!("已认证 · {}", self.community.profile.edu_university)
                            } else if self.community.profile.endorsed {
                                format!("校友 · {}", self.community.profile.endorsed_university)
                            } else {
                                "查看个人主页".to_owned()
                            };
                            ui.label(egui::RichText::new(sub).size(TEXT_XS).color(
                                if self.community.profile.edu_verified {
                                    p.success
                                } else {
                                    p.muted
                                },
                            ));
                        });
                    },
                );

                // Top-right close `×`
                let close_rect = egui::Rect::from_min_size(
                    egui::pos2(card_rect.max.x - 42.0, card_rect.min.y + 14.0),
                    egui::vec2(28.0, 28.0),
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(close_rect)
                        .layout(egui::Layout::centered_and_justified(
                            egui::Direction::LeftToRight,
                        )),
                    |ui| {
                        let btn = egui::Button::new(
                            egui::RichText::new("×").size(19.0).color(p.muted),
                        )
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(egui::Stroke::NONE);
                        if ui.add(btn).clicked() {
                            close_requested = true;
                        }
                    },
                );

                // Right scrollable content area
                let content_inner = egui::Rect::from_min_max(
                    egui::pos2(card_rect.min.x + rail_w + 30.0, card_rect.min.y + 24.0),
                    egui::pos2(card_rect.max.x - 26.0, card_rect.max.y - 22.0),
                );
                let content_w = content_inner.width();
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(content_inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                    |ui| {
                        ui.set_clip_rect(content_inner);
                        egui::ScrollArea::vertical()
                            .id_salt("comm_settings_right_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width((content_w - 10.0).max(320.0));
                                ui.vertical(|ui| match self.community.settings_tab {
                                    CommunitySettingsTab::Appearance => {
                                        self.settings_general(ui, p, is_zh, content_w - 12.0);
                                    }
                                    CommunitySettingsTab::Verification => {
                                        ui.label(
                                            egui::RichText::new("高校认证")
                                                .size(TEXT_LG)
                                                .strong()
                                                .color(p.ink),
                                        );
                                        ui.add_space(10.0);
                                        self.community_verification_view(ui, p, is_zh);
                                    }
                                    CommunitySettingsTab::Messages => {
                                        ui.label(
                                            egui::RichText::new("消息通知")
                                                .size(TEXT_LG)
                                                .strong()
                                                .color(p.ink),
                                        );
                                        ui.add_space(10.0);
                                        self.community_message_settings_panel(ui, p);
                                    }
                                    CommunitySettingsTab::Smtp => {
                                        ui.label(
                                            egui::RichText::new("发信邮箱")
                                                .size(TEXT_LG)
                                                .strong()
                                                .color(p.ink),
                                        );
                                        ui.add_space(10.0);
                                        self.community_smtp_settings_view(ui, p);
                                    }
                                });
                            });
                    },
                );
            });

        if close_requested {
            self.community.show_settings_modal = false;
            self.community.verification_change_unlocked = false;
            self.community.confirm_unbind_verification = false;
        }
    }

    fn draw_detached_blog_windows(&mut self, ctx: &egui::Context, is_zh: bool) {
        if self.community.detached_post_ids.is_empty() {
            return;
        }
        let dark = self.dark_mode;
        let accent = self.accent_preset;
        let mut keep = Vec::new();
        for post_id in std::mem::take(&mut self.community.detached_post_ids) {
            let Some(post) = self.community.posts.iter().find(|p| p.id == post_id).cloned() else {
                continue;
            };
            let vp_id = egui::ViewportId::from_hash_of(("foliolab_blog_post", &post.id));
            let builder = egui::ViewportBuilder::default()
                .with_title(&post.title)
                .with_decorations(false)
                .with_inner_size([820.0, 680.0])
                .with_min_inner_size([560.0, 420.0]);
            let mut still_open = true;
            ctx.show_viewport_immediate(vp_id, builder, |child, _| {
                if child.input(|i| i.viewport().close_requested()) {
                    still_open = false;
                    return;
                }
                crate::theme::handle_window_resize_edges(child);
                let cp = ThemePalette::for_mode_with_accent(dark, accent);
                egui::TopBottomPanel::top(egui::Id::new(("detached_blog_tb", &post.id)))
                    .exact_height(40.0)
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::NONE
                            .fill(cp.sidebar)
                            .inner_margin(egui::Margin::symmetric(14, 6)),
                    )
                    .show(child, |ui| {
                        let bar_rect = ui.max_rect().expand2(egui::vec2(14.0, 6.0));
                        crate::theme::titlebar_drag_behavior(child, bar_rect, ui);
                        ui.painter().hline(
                            bar_rect.x_range(),
                            bar_rect.bottom(),
                            egui::Stroke::new(1.0_f32, cp.hairline_soft),
                        );
                        crate::theme::row_centered(ui, 28.0, |ui| {
                            ui.label(
                                egui::RichText::new(trunc_chars(&post.title, 46))
                                    .size(TEXT_SM)
                                    .strong()
                                    .color(cp.ink),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    crate::theme::window_controls(ui, child, &cp);
                                },
                            );
                        });
                    });
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .fill(cp.canvas)
                            .inner_margin(egui::Margin::symmetric(28, 22)),
                    )
                    .show(child, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt(("detached_post_scroll", &post.id))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&post.title)
                                            .size(21.0)
                                            .strong()
                                            .color(cp.ink),
                                    );
                                    ui.add_space(6.0);
                                    crate::theme::row_centered(ui, 22.0, |ui| {
                                        ui.label(
                                            egui::RichText::new(&post.author_name)
                                                .size(TEXT_SM)
                                                .strong()
                                                .color(cp.body),
                                        );
                                        if !post.author_university.is_empty() {
                                            let ucol = if post.author_edu_verified {
                                                cp.primary
                                            } else {
                                                cp.muted_soft
                                            };
                                            ui.label(
                                                egui::RichText::new(&post.author_university)
                                                    .size(TEXT_XS)
                                                    .color(ucol),
                                            );
                                        }
                                        ui.label(
                                            egui::RichText::new(format_short_time(&post.created_at))
                                                .size(TEXT_XS)
                                                .color(cp.muted_soft),
                                        );
                                    });
                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(12.0);
                                    if post.is_markdown {
                                        crate::theme::render_markdown_notes(
                                            ui,
                                            &cp,
                                            &post.content_md,
                                        );
                                    } else {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&post.content_md)
                                                    .size(TEXT_BASE)
                                                    .color(cp.body),
                                            )
                                            .wrap(),
                                        );
                                    }
                                    let _ = is_zh;
                                });
                            });
                    });
            });
            if still_open {
                keep.push(post_id);
            }
        }
        self.community.detached_post_ids = keep;
    }

    /// Publish Settings Modal before finalizing a blog post (using `aligned_dropdown`, zero ComboBox drop!).
    fn community_publish_modal(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        let mut open = self.community.show_publish_modal
            && !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Window::new(egui::RichText::new("发布设置").size(15.0).strong().color(p.ink))
            .id(egui::Id::new("blog_publish_settings_modal"))
            .open(&mut open)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(crate::theme::styled_dialog_frame(p))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.vertical(|ui| {
                    ui.separator();
                    ui.add_space(10.0);
                    crate::theme::row_centered(ui, 28.0, |ui| {
                        ui.label("话题标签");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.new_post_tags)
                                .desired_width(340.0),
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("推荐").size(TEXT_XS).color(p.muted));
                        for tag in ["论文精读", "复现心得", "方法讨论", "工具分享", "组会笔记"] {
                            if compact_button(ui, p, &format!("#{tag}")).clicked() {
                                if !self.community.new_post_tags.contains(tag) {
                                    if !self.community.new_post_tags.trim().is_empty() {
                                        self.community.new_post_tags.push_str(", ");
                                    }
                                    self.community.new_post_tags.push_str(tag);
                                }
                            }
                        }
                    });
                    ui.add_space(10.0);
                    crate::theme::row_centered(ui, 28.0, |ui| {
                        ui.label("关联文库");
                        let selected_label = self
                            .community
                            .new_post_pool_id
                            .as_deref()
                            .and_then(|id| self.community.pools.iter().find(|pl| pl.id == id))
                            .map(|pl| pl.title.clone())
                            .unwrap_or_else(|| "不关联文库池".to_owned());
                        let pools_snap = self.community.pools.clone();
                        crate::theme::aligned_dropdown(
                            ui,
                            p,
                            "publish_pool_bind",
                            300.0,
                            &selected_label,
                            |ui| {
                                if crate::theme::ctx_menu_item(ui, p, "不关联文库池", None, true)
                                    .clicked()
                                {
                                    self.community.new_post_pool_id = None;
                                    self.community.new_post_ref_paper_title.clear();
                                    ui.memory_mut(|m| m.close_popup());
                                }
                                for pl in pools_snap {
                                    if !self.community.can_access_pool(&pl) {
                                        continue;
                                    }
                                    if crate::theme::ctx_menu_item(ui, p, &pl.title, None, true)
                                        .clicked()
                                    {
                                        self.community.new_post_pool_id = Some(pl.id.clone());
                                        ui.memory_mut(|m| m.close_popup());
                                    }
                                }
                            },
                        );
                    });
                    ui.add_space(10.0);
                    crate::theme::row_centered(ui, 28.0, |ui| {
                        ui.label("简介摘要");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.new_post_summary)
                                .desired_width(340.0),
                        );
                    });
                    ui.add_space(10.0);
                    crate::theme::row_centered(ui, 28.0, |ui| {
                        ui.label("可见范围");
                        for (val, lbl) in [
                            ("public", "全网公开"),
                            ("campus", "仅本校可见"),
                            ("draft", "存为草稿"),
                        ] {
                            if ui
                                .selectable_label(self.community.new_post_visibility == val, lbl)
                                .clicked()
                            {
                                self.community.new_post_visibility = val.to_owned();
                            }
                        }
                    });
                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(10.0);
                    crate::theme::row_centered(ui, 30.0, |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let btn_lbl = if self.community.new_post_visibility == "draft" {
                                "保存草稿"
                            } else {
                                "确认发布"
                            };
                            if primary_button(ui, p, btn_lbl).clicked() {
                                let uid = self.identity.user_id.clone();
                                let uname = self.identity.user_name.clone();
                                self.community.publish_post(&uid, &uname);
                            }
                            if secondary_button(ui, p, "返回编辑").clicked() {
                                self.community.show_publish_modal = false;
                            }
                        });
                    });
                });
            });
        if !open {
            self.community.show_publish_modal = false;
        }
    }

    fn community_blog_view(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        is_zh: bool,
    ) {
        crate::theme::row_centered(ui, 34.0, |ui| {
            ui.label(
                egui::RichText::new(if is_zh { "博客" } else { "Blog" })
                    .size(TEXT_LG)
                    .strong()
                    .color(p.ink),
            );
            ui.add_space(12.0);
            for (sub, lbl) in [
                (BlogSubTab::Plaza, "博客广场"),
                (BlogSubTab::MyPosts, "我的发布"),
                (BlogSubTab::Drafts, "草稿箱"),
                (BlogSubTab::Compose, "写博客"),
            ] {
                if ui
                    .selectable_label(self.community.blog_sub_tab == sub, lbl)
                    .clicked()
                {
                    self.community.blog_sub_tab = sub;
                }
            }
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(10.0);

        if self.community.blog_sub_tab == BlogSubTab::Compose {
            ui.vertical(|ui| {
                crate::theme::row_centered(ui, 28.0, |ui| {
                    ui.label("标题");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.community.new_post_title)
                            .desired_width((ui.available_width() - 60.0).max(200.0)),
                    );
                });
                ui.add_space(8.0);
                crate::theme::row_centered(ui, 28.0, |ui| {
                    if ui
                        .selectable_label(self.community.new_post_is_markdown, "Markdown")
                        .clicked()
                    {
                        self.community.new_post_is_markdown = true;
                    }
                    if ui
                        .selectable_label(!self.community.new_post_is_markdown, "普通文本")
                        .clicked()
                    {
                        self.community.new_post_is_markdown = false;
                        self.community.new_post_split_preview = false;
                    }
                    if self.community.new_post_is_markdown {
                        ui.checkbox(&mut self.community.new_post_split_preview, "实时预览");
                    }
                    ui.add_space(8.0);
                    if secondary_button(ui, p, "+ 插入附件").clicked() {
                        if let Some(files) = rfd::FileDialog::new().pick_files() {
                            for f in files {
                                self.community
                                    .new_post_attachments
                                    .push(f.to_string_lossy().into_owned());
                            }
                        }
                    }
                    if let Some(pid) = &self.community.new_post_pool_id {
                        if let Some(pl) = self.community.pools.iter().find(|x| &x.id == pid) {
                            crate::theme::status_pill(
                                ui,
                                &format!("关联：{}", trunc_chars(&pl.title, 14)),
                                p.primary,
                                p.primary_tint,
                                p.primary,
                            );
                        }
                    }
                });
                if !self.community.new_post_attachments.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let mut remove_idx = None;
                        for (idx, path) in self.community.new_post_attachments.iter().enumerate() {
                            let name = Path::new(path)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or(path);
                            ui.label(egui::RichText::new(name).size(TEXT_XS).color(p.primary));
                            if ui.small_button("×").clicked() {
                                remove_idx = Some(idx);
                            }
                        }
                        if let Some(i) = remove_idx {
                            self.community.new_post_attachments.remove(i);
                        }
                    });
                }
                ui.add_space(8.0);
                let body_h = (ui.available_height() - 48.0).max(180.0);
                if self.community.new_post_is_markdown && self.community.new_post_split_preview {
                    let half_w = ((ui.available_width() - 16.0) * 0.5).max(180.0);
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui(egui::vec2(half_w, body_h), |ui| {
                            ui.vertical(|ui| {
                                ui.add_sized(
                                    egui::vec2(half_w, body_h),
                                    egui::TextEdit::multiline(&mut self.community.new_post_body),
                                );
                            });
                        });
                        let (div, _) =
                            ui.allocate_exact_size(egui::vec2(1.0, body_h), egui::Sense::hover());
                        ui.painter().line_segment(
                            [div.center_top(), div.center_bottom()],
                            egui::Stroke::new(1.0_f32, p.hairline_soft),
                        );
                        ui.add_space(8.0);
                        ui.allocate_ui(egui::vec2(half_w, body_h), |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("md_live_preview")
                                .max_height(body_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        crate::theme::render_markdown_notes(
                                            ui,
                                            p,
                                            &self.community.new_post_body,
                                        );
                                    });
                                });
                        });
                    });
                } else {
                    ui.add_sized(
                        egui::vec2(ui.available_width(), body_h),
                        egui::TextEdit::multiline(&mut self.community.new_post_body),
                    );
                }
                ui.add_space(10.0);
                crate::theme::row_centered(ui, 30.0, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, p, "发布…").clicked() {
                            if self.community.new_post_title.trim().is_empty()
                                || self.community.new_post_body.trim().is_empty()
                            {
                                self.community.set_feedback(false, "请先填写标题和正文");
                            } else {
                                self.community.show_publish_modal = true;
                            }
                        }
                        if secondary_button(ui, p, "存草稿").clicked() {
                            self.community.new_post_visibility = "draft".into();
                            let uid = self.identity.user_id.clone();
                            let uname = self.identity.user_name.clone();
                            self.community.publish_post(&uid, &uname);
                        }
                        if secondary_button(ui, p, "取消").clicked() {
                            self.community.editing_post_id = None;
                            self.community.blog_sub_tab = BlogSubTab::Plaza;
                        }
                    });
                });
            });
            return;
        }

        // Plaza / MyPosts / Drafts list + reader
        let q = self.community.global_search.trim().to_lowercase();
        let my_uid = self.identity.user_id.clone();
        let posts: Vec<BlogPost> = self
            .community
            .posts
            .iter()
            .filter(|post| match self.community.blog_sub_tab {
                BlogSubTab::Plaza => post.visibility != "draft",
                BlogSubTab::MyPosts => post.author_id == my_uid && post.visibility != "draft",
                BlogSubTab::Drafts => post.author_id == my_uid && post.visibility == "draft",
                BlogSubTab::Compose => false,
            })
            .filter(|post| {
                q.is_empty()
                    || post.title.to_lowercase().contains(&q)
                    || post.tags.to_lowercase().contains(&q)
                    || post.author_name.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        // CRITICAL (Image #9 fix): strictly scope selected_post_id to the current sub-tab's filtered posts!
        let active_post = self
            .community
            .selected_post_id
            .as_deref()
            .and_then(|id| posts.iter().find(|x| x.id == id))
            .cloned();
        if active_post.is_none() && self.community.selected_post_id.is_some() {
            self.community.selected_post_id = None;
            self.community.comments.clear();
        }

        let total_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = (total_w * 0.34).clamp(210.0, 300.0);
        let right_w = (total_w - left_w - 21.0).max(280.0);

        ui.horizontal_top(|ui| {
            // Left: article cards
            ui.allocate_ui(egui::vec2(left_w, avail_h), |ui| {
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("community_blog_list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                if posts.is_empty() {
                                    ui.add_space(28.0);
                                    ui.weak("暂无内容");
                                }
                                for post in &posts {
                                    let sel = self.community.selected_post_id.as_deref()
                                        == Some(&post.id);
                                    let resp = ui
                                        .scope_builder(
                                            egui::UiBuilder::new().sense(egui::Sense::click()),
                                            |ui| {
                                                egui::Frame::NONE
                                                    .fill(if sel {
                                                        p.primary_tint
                                                    } else {
                                                        p.surface_input
                                                    })
                                                    .stroke(egui::Stroke::new(
                                                        1.0_f32,
                                                        if sel {
                                                            p.primary
                                                        } else {
                                                            p.hairline_soft
                                                        },
                                                    ))
                                                    .corner_radius(egui::CornerRadius::same(
                                                        RADIUS_MD,
                                                    ))
                                                    .inner_margin(egui::Margin::symmetric(12, 10))
                                                    .show(ui, |ui| {
                                                        ui.set_width(ui.available_width());
                                                        ui.vertical(|ui| {
                                                            ui.label(
                                                                egui::RichText::new(&post.title)
                                                                    .size(TEXT_BASE)
                                                                    .strong()
                                                                    .color(p.ink),
                                                            );
                                                            if !post.summary.is_empty() {
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        egui::RichText::new(
                                                                            &post.summary,
                                                                        )
                                                                        .size(TEXT_XS)
                                                                        .color(p.muted),
                                                                    )
                                                                    .truncate(),
                                                                );
                                                            }
                                                            ui.add_space(4.0);
                                                            crate::theme::row_centered(
                                                                ui,
                                                                18.0,
                                                                |ui| {
                                                                    ui.label(
                                                                        egui::RichText::new(
                                                                            &post.author_name,
                                                                        )
                                                                        .size(TEXT_XS)
                                                                        .color(p.muted),
                                                                    );
                                                                    let (hr, _) = ui
                                                                        .allocate_exact_size(
                                                                            egui::vec2(12.0, 12.0),
                                                                            egui::Sense::hover(),
                                                                        );
                                                                    paint_icon(
                                                                        ui.painter(),
                                                                        hr,
                                                                        Icon::Heart,
                                                                        if post.liked_by_me {
                                                                            p.error
                                                                        } else {
                                                                            p.muted_soft
                                                                        },
                                                                    );
                                                                    ui.label(
                                                                        egui::RichText::new(
                                                                            post.likes_count
                                                                                .to_string(),
                                                                        )
                                                                        .size(TEXT_XS)
                                                                        .color(p.muted_soft),
                                                                    );
                                                                    let (cr, _) = ui
                                                                        .allocate_exact_size(
                                                                            egui::vec2(12.0, 12.0),
                                                                            egui::Sense::hover(),
                                                                        );
                                                                    paint_icon(
                                                                        ui.painter(),
                                                                        cr,
                                                                        Icon::MessageSquare,
                                                                        p.muted_soft,
                                                                    );
                                                                    ui.label(
                                                                        egui::RichText::new(
                                                                            post.comment_count
                                                                                .to_string(),
                                                                        )
                                                                        .size(TEXT_XS)
                                                                        .color(p.muted_soft),
                                                                    );
                                                                },
                                                            );
                                                        });
                                                    });
                                            },
                                        )
                                        .response;
                                    if resp.clicked() {
                                        let uid = self.identity.user_id.clone();
                                        self.community.selected_post_id = Some(post.id.clone());
                                        self.community.load_post_comments(&post.id, &uid);
                                        self.community.record_history(
                                            "blog",
                                            &post.id,
                                            &post.title,
                                            &uid,
                                        );
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                        });
                });
            });

            let (div_rect, _) =
                ui.allocate_exact_size(egui::vec2(1.0, avail_h), egui::Sense::hover());
            ui.painter().line_segment(
                [div_rect.center_top(), div_rect.center_bottom()],
                egui::Stroke::new(1.0_f32, p.hairline_soft),
            );
            ui.add_space(12.0);

            // Right: Article reader + rich media comments
            ui.allocate_ui(egui::vec2(right_w, avail_h), |ui| {
                ui.vertical(|ui| {
                    let Some(post) = active_post else {
                        ui.add_space(48.0);
                        ui.weak(if posts.is_empty() {
                            "当前分组暂无文章"
                        } else {
                            "从左侧选择一篇文章"
                        });
                        return;
                    };
                    let is_author = post.author_id == self.identity.user_id;

                    egui::ScrollArea::vertical()
                        .id_salt(("blog_reader_scroll", &post.id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width());
                                crate::theme::row_centered(ui, 30.0, |ui| {
                                    ui.label(
                                        egui::RichText::new(&post.title)
                                            .size(20.0)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if compact_button(ui, p, "独立窗口").clicked()
                                                && !self
                                                    .community
                                                    .detached_post_ids
                                                    .contains(&post.id)
                                            {
                                                self.community
                                                    .detached_post_ids
                                                    .push(post.id.clone());
                                            }
                                            if is_author {
                                                if icon_button(
                                                    ui,
                                                    Icon::Trash,
                                                    p.error,
                                                    p.error_tint,
                                                    None,
                                                    26.0,
                                                )
                                                .on_hover_text("删除博客")
                                                .clicked()
                                                {
                                                    let uid = self.identity.user_id.clone();
                                                    self.community.delete_post(&post.id, &uid);
                                                }
                                                if icon_button(
                                                    ui,
                                                    Icon::Edit,
                                                    p.muted,
                                                    p.surface_card,
                                                    None,
                                                    26.0,
                                                )
                                                .on_hover_text("编辑博客")
                                                .clicked()
                                                {
                                                    self.community.editing_post_id =
                                                        Some(post.id.clone());
                                                    self.community.new_post_title =
                                                        post.title.clone();
                                                    self.community.new_post_body =
                                                        post.content_md.clone();
                                                    self.community.new_post_tags =
                                                        post.tags.clone();
                                                    self.community.new_post_summary =
                                                        post.summary.clone();
                                                    self.community.new_post_visibility =
                                                        post.visibility.clone();
                                                    self.community.new_post_pool_id =
                                                        post.pool_id.clone();
                                                    self.community.new_post_ref_paper_title =
                                                        post.ref_paper_title.clone();
                                                    self.community.new_post_is_markdown =
                                                        post.is_markdown;
                                                    self.community.blog_sub_tab =
                                                        BlogSubTab::Compose;
                                                }
                                            }
                                        },
                                    );
                                });
                                ui.add_space(4.0);
                                crate::theme::row_centered(ui, 22.0, |ui| {
                                    if ui
                                        .link(
                                            egui::RichText::new(&post.author_name)
                                                .size(TEXT_SM)
                                                .strong()
                                                .color(p.ink),
                                        )
                                        .clicked()
                                    {
                                        self.community.viewing_user_name =
                                            Some(post.author_name.clone());
                                        self.community.profile_tab = ProfileTab::Overview;
                                        self.community.tab = CommunityTab::Profile;
                                    }
                                    if !post.author_university.is_empty() {
                                        let ucol = if post.author_edu_verified {
                                            p.primary
                                        } else if post.author_endorsed {
                                            p.accent_teal
                                        } else {
                                            p.muted_soft
                                        };
                                        ui.label(
                                            egui::RichText::new(&post.author_university)
                                                .size(TEXT_XS)
                                                .color(ucol),
                                        );
                                    }
                                    ui.label(
                                        egui::RichText::new(format_short_time(&post.created_at))
                                            .size(TEXT_XS)
                                            .color(p.muted_soft),
                                    );
                                    if !post.tags.is_empty() {
                                        for t in post
                                            .tags
                                            .split([',', '，'])
                                            .filter(|s| !s.trim().is_empty())
                                        {
                                            ui.label(
                                                egui::RichText::new(format!("#{}", t.trim()))
                                                    .size(TEXT_XS)
                                                    .color(p.primary),
                                            );
                                        }
                                    }
                                });

                                if let Some(ref_pid) =
                                    post.pool_id.as_deref().filter(|s| !s.trim().is_empty())
                                {
                                    if let Some(linked_pool) =
                                        self.community.pools.iter().find(|pl| pl.id == ref_pid)
                                    {
                                        ui.add_space(6.0);
                                        let label = if post.ref_paper_title.is_empty() {
                                            format!("# 关联文库：{}", linked_pool.title)
                                        } else {
                                            format!(
                                                "# 关联文献：{} · {}",
                                                linked_pool.title,
                                                trunc_chars(&post.ref_paper_title, 28)
                                            )
                                        };
                                        if compact_button(ui, p, &label).clicked() {
                                            let uid = self.identity.user_id.clone();
                                            self.community.tab = CommunityTab::Pools;
                                            self.community.selected_pool_id =
                                                Some(ref_pid.to_owned());
                                            self.community.load_pool_folders(ref_pid);
                                            self.community.load_pool_papers(ref_pid);
                                            self.community.load_pool_comments(ref_pid, &uid);
                                        }
                                    }
                                }

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(12.0);

                                if post.is_markdown {
                                    crate::theme::render_markdown_notes(ui, p, &post.content_md);
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&post.content_md)
                                                .size(TEXT_BASE)
                                                .color(p.body),
                                        )
                                        .wrap(),
                                    );
                                }

                                if !post.attachments.trim().is_empty() {
                                    ui.add_space(10.0);
                                    ui.horizontal_wrapped(|ui| {
                                        for att in post.attachments.lines().filter(|s| !s.is_empty())
                                        {
                                            let name = Path::new(att)
                                                .file_name()
                                                .and_then(|s| s.to_str())
                                                .unwrap_or(att);
                                            if compact_button(ui, p, name).clicked() {
                                                let _ = open::that(att);
                                            }
                                        }
                                    });
                                }

                                // Bottom icon action bar
                                ui.add_space(16.0);
                                crate::theme::row_centered(ui, 30.0, |ui| {
                                    if icon_button(
                                        ui,
                                        Icon::Heart,
                                        if post.liked_by_me { p.error } else { p.muted },
                                        p.surface_card,
                                        post.liked_by_me.then_some(p.error_tint),
                                        28.0,
                                    )
                                    .on_hover_text("点赞")
                                    .clicked()
                                    {
                                        let uid = self.identity.user_id.clone();
                                        let uname = self.identity.user_name.clone();
                                        self.community.toggle_like(&post.id, &uid, &uname);
                                    }
                                    ui.label(
                                        egui::RichText::new(post.likes_count.to_string())
                                            .size(TEXT_SM)
                                            .color(p.muted),
                                    );
                                    ui.add_space(10.0);
                                    if icon_button(
                                        ui,
                                        Icon::Star,
                                        if post.bookmarked_by_me {
                                            p.warning
                                        } else {
                                            p.muted
                                        },
                                        p.surface_card,
                                        post.bookmarked_by_me.then_some(p.warning_tint),
                                        28.0,
                                    )
                                    .on_hover_text("收藏")
                                    .clicked()
                                    {
                                        let uid = self.identity.user_id.clone();
                                        self.community.toggle_bookmark(&post.id, &uid);
                                    }
                                    ui.add_space(10.0);
                                    if icon_button(
                                        ui,
                                        Icon::MessageSquare,
                                        p.muted,
                                        p.surface_card,
                                        None,
                                        28.0,
                                    )
                                    .on_hover_text("写留言")
                                    .clicked()
                                    {
                                        self.community.focus_comment_input = true;
                                    }
                                    ui.label(
                                        egui::RichText::new(
                                            self.community.comments.len().to_string(),
                                        )
                                        .size(TEXT_SM)
                                        .color(p.muted),
                                    );
                                    ui.add_space(10.0);
                                    if icon_button(
                                        ui,
                                        Icon::Link,
                                        p.muted,
                                        p.surface_card,
                                        None,
                                        28.0,
                                    )
                                    .on_hover_text("复制文章标题与内容")
                                    .clicked()
                                    {
                                        ctx.copy_text(format!("{}\n\n{}", post.title, post.content_md));
                                        self.community.set_feedback(true, "已复制博客内容");
                                    }
                                });

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(10.0);

                                // Rich Media Comments
                                for c in self.community.comments.clone() {
                                    let is_reply = c.parent_comment_id.is_some();
                                    let can_del =
                                        c.author_id == self.identity.user_id || is_author;
                                    ui.horizontal_top(|ui| {
                                        if is_reply {
                                            ui.add_space(20.0);
                                        }
                                        let card = ui
                                            .scope_builder(
                                                egui::UiBuilder::new().sense(egui::Sense::click()),
                                                |ui| {
                                                    egui::Frame::NONE
                                                        .fill(p.surface_input)
                                                        .stroke(egui::Stroke::new(
                                                            1.0_f32,
                                                            p.hairline_soft,
                                                        ))
                                                        .corner_radius(egui::CornerRadius::same(
                                                            RADIUS_MD,
                                                        ))
                                                        .inner_margin(egui::Margin::symmetric(
                                                            12, 8,
                                                        ))
                                                        .show(ui, |ui| {
                                                            ui.set_width(ui.available_width());
                                                            ui.vertical(|ui| {
                                                                crate::theme::row_centered(
                                                                    ui,
                                                                    20.0,
                                                                    |ui| {
                                                                        if ui
                                                                            .link(
                                                                                egui::RichText::new(
                                                                                    &c.author_name,
                                                                                )
                                                                                .size(TEXT_SM)
                                                                                .strong()
                                                                                .color(p.ink),
                                                                            )
                                                                            .clicked()
                                                                        {
                                                                            self.community
                                                                                .viewing_user_name =
                                                                                Some(
                                                                                    c.author_name
                                                                                        .clone(),
                                                                                );
                                                                            self.community
                                                                                .profile_tab =
                                                                                ProfileTab::Overview;
                                                                            self.community.tab =
                                                                                CommunityTab::Profile;
                                                                        }
                                                                        if !c
                                                                            .author_university
                                                                            .is_empty()
                                                                        {
                                                                            let ucol =
                                                                                if c.author_edu_verified {
                                                                                    p.primary
                                                                                } else {
                                                                                    p.muted_soft
                                                                                };
                                                                            ui.label(
                                                                                egui::RichText::new(
                                                                                    &c.author_university,
                                                                                )
                                                                                .size(TEXT_XS)
                                                                                .color(ucol),
                                                                            );
                                                                        }
                                                                        ui.label(
                                                                            egui::RichText::new(
                                                                                format_short_time(
                                                                                    &c.created_at,
                                                                                ),
                                                                            )
                                                                            .size(10.0)
                                                                            .color(p.muted_soft),
                                                                        );
                                                                    },
                                                                );
                                                                if !c.content.is_empty() {
                                                                    ui.add_space(4.0);
                                                                    ui.add(
                                                                        egui::Label::new(
                                                                            egui::RichText::new(
                                                                                &c.content,
                                                                            )
                                                                            .size(TEXT_SM)
                                                                            .color(p.body),
                                                                        )
                                                                        .wrap(),
                                                                    );
                                                                }
                                                                for mp in &c.media_paths {
                                                                    ui.add_space(4.0);
                                                                    self.community
                                                                        .media_cache
                                                                        .paint_media(
                                                                            ctx, ui, mp, 220.0,
                                                                            160.0,
                                                                        );
                                                                }
                                                                ui.add_space(4.0);
                                                                crate::theme::row_centered(
                                                                    ui,
                                                                    22.0,
                                                                    |ui| {
                                                                        if icon_button(
                                                                            ui,
                                                                            Icon::Heart,
                                                                            if c.liked_by_me {
                                                                                p.error
                                                                            } else {
                                                                                p.muted_soft
                                                                            },
                                                                            p.surface_card,
                                                                            None,
                                                                            20.0,
                                                                        )
                                                                        .on_hover_text("赞评论")
                                                                        .clicked()
                                                                        {
                                                                            let uid = self
                                                                                .identity
                                                                                .user_id
                                                                                .clone();
                                                                            let uname = self
                                                                                .identity
                                                                                .user_name
                                                                                .clone();
                                                                            self.community
                                                                                .toggle_comment_like(
                                                                                    &c.id,
                                                                                    &c.author_name,
                                                                                    &uid,
                                                                                    &uname,
                                                                                    Some(&post.id),
                                                                                    None,
                                                                                );
                                                                        }
                                                                        if c.likes_count > 0 {
                                                                            ui.label(
                                                                                egui::RichText::new(
                                                                                    c.likes_count
                                                                                        .to_string(
                                                                                        ),
                                                                                )
                                                                                .size(TEXT_XS)
                                                                                .color(p.muted_soft),
                                                                            );
                                                                        }
                                                                        ui.add_space(8.0);
                                                                        if ui
                                                                            .link(
                                                                                egui::RichText::new(
                                                                                    "回复",
                                                                                )
                                                                                .size(TEXT_XS)
                                                                                .color(p.muted),
                                                                            )
                                                                            .clicked()
                                                                        {
                                                                            self.community
                                                                                .reply_to_comment_id =
                                                                                Some(c.id.clone());
                                                                            self.community
                                                                                .reply_to_author =
                                                                                Some(
                                                                                    c.author_name
                                                                                        .clone(),
                                                                                );
                                                                            self.community
                                                                                .focus_comment_input =
                                                                                true;
                                                                        }
                                                                    },
                                                                );
                                                            });
                                                        });
                                                },
                                            )
                                            .response;
                                        card.context_menu(|ui| {
                                            crate::theme::apply_context_menu_style(ui, p);
                                            if crate::theme::ctx_menu_item(
                                                ui,
                                                p,
                                                "复制评论",
                                                None,
                                                !c.content.is_empty(),
                                            )
                                            .clicked()
                                            {
                                                ctx.copy_text(c.content.clone());
                                                self.community.set_feedback(true, "已复制评论");
                                                ui.close_menu();
                                            }
                                            if crate::theme::ctx_menu_item(
                                                ui, p, "回复", None, true,
                                            )
                                            .clicked()
                                            {
                                                self.community.reply_to_comment_id =
                                                    Some(c.id.clone());
                                                self.community.reply_to_author =
                                                    Some(c.author_name.clone());
                                                self.community.focus_comment_input = true;
                                                ui.close_menu();
                                            }
                                            if can_del {
                                                crate::theme::ctx_menu_sep(ui, p);
                                                if crate::theme::ctx_menu_danger(
                                                    ui, p, "删除评论", None,
                                                )
                                                .clicked()
                                                {
                                                    let uid = self.identity.user_id.clone();
                                                    self.community.delete_blog_comment(&c.id, &uid);
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                    });
                                    ui.add_space(6.0);
                                }

                                // Rich Comment Composer (Upgraded Categorized Emoji + Color Stickers + Image/GIF)
                                ui.add_space(8.0);
                                if let Some(target_author) = self.community.reply_to_author.clone() {
                                    crate::theme::row_centered(ui, 22.0, |ui| {
                                        ui.colored_label(
                                            p.primary,
                                            format!("回复 @{target_author}"),
                                        );
                                        if ui.small_button("×").clicked() {
                                            self.community.reply_to_comment_id = None;
                                            self.community.reply_to_author = None;
                                        }
                                    });
                                }
                                crate::theme::row_centered(ui, 26.0, |ui| {
                                    if icon_button(
                                        ui,
                                        Icon::Smile,
                                        if self.community.show_blog_emoji {
                                            p.primary
                                        } else {
                                            p.muted
                                        },
                                        p.surface_card,
                                        None,
                                        24.0,
                                    )
                                    .on_hover_text("表情 / 彩色贴纸")
                                    .clicked()
                                    {
                                        self.community.show_blog_emoji =
                                            !self.community.show_blog_emoji;
                                    }
                                    if icon_button(
                                        ui,
                                        Icon::Image,
                                        p.muted,
                                        p.surface_card,
                                        None,
                                        24.0,
                                    )
                                    .on_hover_text("添加图片 / GIF")
                                    .clicked()
                                    {
                                        let picked = self.community.pick_media_files();
                                        self.community.new_comment_media.extend(picked);
                                    }
                                    if !self.community.new_comment_media.is_empty() {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "已选 {} 项贴纸/图片",
                                                self.community.new_comment_media.len()
                                            ))
                                            .size(TEXT_XS)
                                            .color(p.primary),
                                        );
                                        if ui.small_button("清空").clicked() {
                                            self.community.new_comment_media.clear();
                                        }
                                    }
                                });
                                if self.community.show_blog_emoji {
                                    ui.add_space(4.0);
                                    paint_emoji_picker(
                                        ctx,
                                        ui,
                                        p,
                                        &mut self.community.media_cache,
                                        &mut self.community.new_comment_draft,
                                        &mut self.community.new_comment_media,
                                        &mut self.community.show_blog_emoji,
                                        ("blog_emoji", &post.id),
                                    );
                                }
                                let resp = ui.add(
                                    egui::TextEdit::multiline(&mut self.community.new_comment_draft)
                                        .desired_rows(3)
                                        .desired_width(ui.available_width()),
                                );
                                if self.community.focus_comment_input {
                                    resp.request_focus();
                                    self.community.focus_comment_input = false;
                                }
                                ui.add_space(6.0);
                                crate::theme::row_centered(ui, 30.0, |ui| {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if primary_button(ui, p, "发送留言").clicked() {
                                                let uid = self.identity.user_id.clone();
                                                let uname = self.identity.user_name.clone();
                                                self.community.post_comment(&post.id, &uid, &uname);
                                            }
                                        },
                                    );
                                });
                            });
                        });
                });
            });
        });
    }

    fn community_smtp_settings_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        egui::Frame::NONE
            .fill(p.surface_input)
            .stroke(egui::Stroke::new(1.0_f32, p.hairline))
            .corner_radius(egui::CornerRadius::same(RADIUS_LG))
            .inner_margin(egui::Margin::symmetric(18, 16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("SMTP 发信服务器（用于真实发送 .edu.cn 验证码）")
                            .size(TEXT_MD)
                            .strong()
                            .color(p.ink),
                    );
                    ui.add_space(10.0);
                    crate::theme::row_centered(ui, 28.0, |ui| {
                        ui.label("SMTP 主机");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.smtp_host)
                                .desired_width(220.0),
                        );
                        ui.label("端口");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.smtp_port)
                                .desired_width(70.0),
                        );
                    });
                    ui.add_space(8.0);
                    crate::theme::row_centered(ui, 28.0, |ui| {
                        ui.label("发信账号");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.smtp_user)
                                .desired_width(220.0),
                        );
                        ui.label("授权码");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.smtp_pass)
                                .password(true)
                                .desired_width(160.0),
                        );
                    });
                });
            });
    }

    /// Shared University Verification view (used inside both Community Settings Modal and Main Window Settings).
    /// Enforces locked protection once verified — changing or unbinding requires explicit confirmation!
    pub(super) fn community_verification_view(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        is_zh: bool,
    ) {
        let _ = is_zh;
        let is_verified = self.community.profile.edu_verified || self.community.profile.endorsed;
        let locked = self.community.is_verified_locked();

        ui.vertical(|ui| {
            // Locked Verified Identity Banner (Image #2/#3 overwrite protection!)
            if is_verified {
                egui::Frame::NONE
                    .fill(if self.community.profile.edu_verified {
                        p.success_tint
                    } else {
                        p.accent_teal_tint
                    })
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if self.community.profile.edu_verified {
                            p.success
                        } else {
                            p.accent_teal
                        },
                    ))
                    .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical(|ui| {
                            crate::theme::row_centered(ui, 26.0, |ui| {
                                ui.label(
                                    egui::RichText::new(if self.community.profile.edu_verified {
                                        format!(
                                            "当前已认证：{}（.edu.cn 教育邮箱）",
                                            self.community.profile.edu_university
                                        )
                                    } else {
                                        format!(
                                            "当前已认证：{}（校友背书）",
                                            self.community.profile.endorsed_university
                                        )
                                    })
                                    .size(TEXT_MD)
                                    .strong()
                                    .color(p.ink),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if locked {
                                            if secondary_button(ui, p, "更换认证 / 解除").clicked()
                                            {
                                                self.community.confirm_unbind_verification = true;
                                            }
                                        } else if compact_button(ui, p, "取消变更").clicked() {
                                            self.community.verification_change_unlocked = false;
                                        }
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            let detail = if self.community.profile.edu_verified {
                                format!(
                                    "已绑定邮箱：{} · 已解锁校内私密池、校友邀请码签发与本校背景投票权限（已锁定，防止误覆盖）",
                                    mask_email(&self.community.profile.edu_email)
                                )
                            } else {
                                format!(
                                    "背书校友：{} · 已解锁本校背景投票与校友认证标识（已锁定，防止误覆盖）",
                                    self.community.profile.endorsed_by
                                )
                            };
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(detail).size(TEXT_XS).color(p.body),
                                )
                                .wrap(),
                            );
                            if self.community.confirm_unbind_verification {
                                ui.add_space(8.0);
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    ui.label(
                                        egui::RichText::new(
                                            "更换或解除高校认证后，原校内私密池权限将同步失效，确认继续？",
                                        )
                                        .size(TEXT_XS)
                                        .color(p.error),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if danger_button(ui, p, "直接解除认证").clicked() {
                                                let uid = self.identity.user_id.clone();
                                                self.community.clear_verification(&uid);
                                            }
                                            if primary_button(ui, p, "解锁更换认证").clicked() {
                                                self.community.verification_change_unlocked = true;
                                                self.community.confirm_unbind_verification = false;
                                            }
                                            if compact_button(ui, p, "取消").clicked() {
                                                self.community.confirm_unbind_verification = false;
                                            }
                                        },
                                    );
                                });
                            }
                        });
                    });
                ui.add_space(12.0);
            }

            // Channel 1: .edu.cn (shown when not yet verified OR explicitly unlocked for change)
            if !locked {
                egui::Frame::NONE
                    .fill(p.surface_input)
                    .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("通道 1 · .edu.cn 教育邮箱认证")
                                    .size(TEXT_MD)
                                    .strong()
                                    .color(p.ink),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "输入国内高校 .edu.cn（或中科院 ucas.ac.cn）邮箱收取 6 位数字验证码。",
                                )
                                .size(TEXT_SM)
                                .color(p.muted),
                            );
                            ui.add_space(10.0);
                            crate::theme::row_centered(ui, 28.0, |ui| {
                                ui.label("教育邮箱");
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.community.edu_email_draft,
                                    )
                                    .desired_width(240.0),
                                );
                                if secondary_button(ui, p, "发送验证码").clicked() {
                                    self.community.send_edu_code();
                                }
                            });
                            if !self.community.edu_sent_hint.is_empty() {
                                ui.add_space(4.0);
                                ui.colored_label(p.primary, &self.community.edu_sent_hint);
                            }
                            ui.add_space(8.0);
                            crate::theme::row_centered(ui, 28.0, |ui| {
                                ui.label("验证码　");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.community.edu_code_draft)
                                        .char_limit(6)
                                        .desired_width(140.0),
                                );
                                if primary_button(ui, p, "验证绑定").clicked() {
                                    let uid = self.identity.user_id.clone();
                                    self.community.verify_edu_code(&uid);
                                }
                            });
                        });
                    });
                ui.add_space(12.0);
            }

            // Channel 2: Alumni Invite Code (issuing always available for edu_verified; redeeming only when unlocked/unverified)
            egui::Frame::NONE
                .fill(p.surface_input)
                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                .inner_margin(egui::Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("通道 2 · 校友邀请码")
                                .size(TEXT_MD)
                                .strong()
                                .color(p.ink),
                        );
                        if !locked {
                            ui.add_space(8.0);
                            crate::theme::row_centered(ui, 28.0, |ui| {
                                ui.label("邀请码　");
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.community.endorse_redeem_draft,
                                    )
                                    .desired_width(200.0),
                                );
                                if primary_button(ui, p, "兑换").clicked() {
                                    let uid = self.identity.user_id.clone();
                                    self.community.redeem_endorse_code(&uid);
                                }
                            });
                        }
                        ui.add_space(8.0);
                        crate::theme::row_centered(ui, 28.0, |ui| {
                            ui.label("签发次数");
                            ui.add(
                                egui::DragValue::new(&mut self.community.endorse_max_uses_draft)
                                    .range(1..=100),
                            );
                            if primary_button_state(
                                ui,
                                p,
                                "生成校友邀请码",
                                self.community.profile.edu_verified,
                                Some("需先完成通道 1 认证"),
                                None,
                            )
                            .clicked()
                            {
                                let uid = self.identity.user_id.clone();
                                let uname = self.identity.user_name.clone();
                                self.community.create_endorse_code(&uid, &uname);
                            }
                        });
                        if !self.community.endorse_codes.is_empty() {
                            ui.add_space(8.0);
                            for rec in self.community.endorse_codes.clone() {
                                crate::theme::row_centered(ui, 26.0, |ui| {
                                    ui.label(
                                        egui::RichText::new(&rec.code)
                                            .monospace()
                                            .strong()
                                            .color(p.primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} · {}/{}",
                                            rec.university, rec.used_count, rec.max_uses
                                        ))
                                        .size(TEXT_XS)
                                        .color(p.muted),
                                    );
                                    if compact_button(ui, p, "复制").clicked() {
                                        ui.ctx().copy_text(rec.code.clone());
                                        self.community.set_feedback(true, "已复制邀请码");
                                    }
                                    if danger_button(ui, p, "删除").clicked() {
                                        let uid = self.identity.user_id.clone();
                                        self.community.delete_endorse_code(&rec.code, &uid);
                                    }
                                });
                            }
                        }
                    });
                });

            // Channel 3: Unverified self-declared university (ONLY shown when NOT verified!)
            if !is_verified {
                ui.add_space(12.0);
                egui::Frame::NONE
                    .fill(p.surface_input)
                    .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("通道 3 · 未认证")
                                    .size(TEXT_MD)
                                    .strong()
                                    .color(p.ink),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "仅可访问全网公开文库与博客（无法访问校内私密池，高校名称以无色显示）。",
                                )
                                .size(TEXT_SM)
                                .color(p.muted),
                            );
                            ui.add_space(10.0);
                            crate::theme::row_centered(ui, 28.0, |ui| {
                                ui.label("高校");
                                let te = ui.add(
                                    egui::TextEdit::singleline(&mut self.community.self_uni_draft)
                                        .desired_width(210.0),
                                );
                                if te.changed() {
                                    self.community.show_school_popup = true;
                                }
                                ui.label("校区（选填）");
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.community.self_campus_draft,
                                    )
                                    .desired_width(130.0),
                                );
                            });
                            if self.community.show_school_popup
                                && !self.community.self_uni_draft.trim().is_empty()
                            {
                                let matches = search_cn_schools(&self.community.self_uni_draft, 8);
                                if !matches.is_empty()
                                    && !(matches.len() == 1
                                        && matches[0].0 == self.community.self_uni_draft.trim())
                                {
                                    ui.add_space(4.0);
                                    egui::Frame::NONE
                                        .fill(p.canvas)
                                        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                                        .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                        .inner_margin(egui::Margin::symmetric(8, 6))
                                        .show(ui, |ui| {
                                            ui.set_width(340.0);
                                            ui.vertical(|ui| {
                                                for (name, city) in matches {
                                                    crate::theme::row_centered(ui, 24.0, |ui| {
                                                        if ui
                                                            .selectable_label(false, name)
                                                            .clicked()
                                                        {
                                                            self.community.self_uni_draft =
                                                                name.to_owned();
                                                            self.community.show_school_popup =
                                                                false;
                                                        }
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                ui.label(
                                                                    egui::RichText::new(city)
                                                                        .size(TEXT_XS)
                                                                        .color(p.muted_soft),
                                                                );
                                                            },
                                                        );
                                                    });
                                                }
                                            });
                                        });
                                }
                            }
                            ui.add_space(8.0);
                            crate::theme::row_centered(ui, 28.0, |ui| {
                                ui.label("院系");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.community.self_dept_draft)
                                        .desired_width(210.0),
                                );
                                if secondary_button(ui, p, "保存").clicked() {
                                    self.community.show_school_popup = false;
                                    let uid = self.identity.user_id.clone();
                                    self.community.save_self_affiliation(&uid);
                                }
                            });
                        });
                    });
            }
        });
    }
}
