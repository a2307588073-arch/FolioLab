//! Standalone OS window (`egui::ViewportId`) for FolioLab's Public Library & Academic Community.
//! Incorporates Bilibili topbar/messages, WeChat 3-pane layout, Weibo/Douyin user profiles,
//! and FolioLab Main Window design tokens.

use super::*;
use crate::collab::community_proto::BlogPost;
use crate::community::{
    format_short_time, search_cn_schools, BlogSubTab, CommunitySettingsTab, CommunityTab,
    MessageCategory, EMOJI_PRESETS,
};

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
        let vp_id = egui::ViewportId::from_hash_of("foliolab_public_community_window");
        let title = if is_zh {
            "FolioLab · 公开文库与博客"
        } else {
            "FolioLab · Public Library & Blog"
        };
        let mut builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(
                self.community
                    .last_size
                    .map(|s| [s.x.max(840.0), s.y.max(560.0)])
                    .unwrap_or([1180.0, 780.0]),
            )
            .with_min_inner_size([840.0, 560.0]);
        if let Some(pos) = self.community.last_pos {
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
                self.community.applied_theme = None;
                self.community.open_frames = 0;
                return;
            }
            self.community.open_frames = self.community.open_frames.saturating_add(1);
            if self.community.open_frames >= 3 {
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

            // 1. Top unified toolbar (matching Main Window + Bilibili Image #3/#8 shortcuts)
            egui::TopBottomPanel::top("community_topbar")
                .exact_height(42.0)
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(cp.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, cp.hairline_soft))
                        .inner_margin(egui::Margin::symmetric(12, 7)),
                )
                .show(child, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_height(28.0);
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // Logo + Sidebar collapse
                        let (logo_r, _) =
                            ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                        paint_icon(
                            ui.painter(),
                            egui::Rect::from_center_size(logo_r.center(), egui::vec2(17.0, 17.0)),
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

                        // Collapsible Search icon (same as Main Window!)
                        Self::search_field(
                            ui,
                            &cp,
                            &mut self.community.global_search,
                            &mut self.community.search_expanded,
                            if is_zh { "搜索文库、文献或博客" } else { "Search" },
                        );

                        // Right-aligned Bilibili-style shortcuts (Messages dropdown, Bookmarks, History, Theme, Settings)
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.set_height(28.0);
                            ui.spacing_mut().item_spacing.x = 6.0;

                            if icon_button(
                                ui,
                                Icon::Settings,
                                if self.community.tab == CommunityTab::Settings {
                                    cp.primary
                                } else {
                                    cp.muted
                                },
                                cp.surface_card,
                                (self.community.tab == CommunityTab::Settings)
                                    .then_some(cp.primary_tint),
                                28.0,
                            )
                            .on_hover_text("设置（含高校认证）")
                            .clicked()
                            {
                                self.community.tab = CommunityTab::Settings;
                            }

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
                            .on_hover_text("切换深浅主题")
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

                            // Bilibili Image #8 Messages dropdown button with red unread count badge!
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

            // 2. Bottom auto-dismiss toast bar (4s)
            if let Some((ok, msg)) = self.community.feedback.clone() {
                let (fg, bg, stroke) = if ok {
                    (cp.success, cp.success_tint, cp.success)
                } else {
                    (cp.error, cp.error_tint, cp.error)
                };
                egui::TopBottomPanel::bottom("community_bottom_toast")
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::NONE
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0_f32, stroke))
                            .inner_margin(egui::Margin::symmetric(16, 7)),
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

            // 3. Left Rail (Navigation on top; User Profile & Settings pinned to BOTTOM!)
            if !self.community.sidebar_collapsed {
                egui::SidePanel::left("community_rail")
                    .resizable(false)
                    .exact_width(210.0)
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::NONE
                            .fill(cp.sidebar)
                            .stroke(egui::Stroke::new(1.0_f32, cp.hairline_soft))
                            .inner_margin(egui::Margin::symmetric(12, 14)),
                    )
                    .show(child, |ui| {
                        // Bottom pinned User Profile (no exposed edu.cn badge!) + Settings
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
                                let profile_active = self.community.tab == CommunityTab::Profile
                                    && self.community.viewing_user_name.is_none();
                                let desired = egui::vec2(ui.available_width(), 38.0);
                                let (rect, resp) =
                                    ui.allocate_exact_size(desired, egui::Sense::click());
                                if ui.is_rect_visible(rect) {
                                    let bg = if profile_active {
                                        cp.primary_tint
                                    } else if resp.hovered() {
                                        cp.surface_card
                                    } else {
                                        egui::Color32::TRANSPARENT
                                    };
                                    ui.painter().rect_filled(
                                        rect,
                                        egui::CornerRadius::same(RADIUS_MD),
                                        bg,
                                    );
                                    let av = egui::Rect::from_center_size(
                                        egui::pos2(rect.left() + 18.0, rect.center().y),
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
                                        egui::pos2(rect.left() + 36.0, rect.top()),
                                        egui::pos2(rect.right() - 8.0, rect.bottom()),
                                    );
                                    let galley = ui.painter().layout_no_wrap(
                                        self.identity.user_name.clone(),
                                        egui::FontId::proportional(TEXT_BASE),
                                        if profile_active { cp.ink } else { cp.body },
                                    );
                                    ui.painter().with_clip_rect(name_clip).galley(
                                        egui::pos2(
                                            rect.left() + 36.0,
                                            rect.center().y - galley.size().y * 0.5,
                                        ),
                                        galley,
                                        if profile_active { cp.ink } else { cp.body },
                                    );
                                }
                                if resp.on_hover_text("个人主页与资料").clicked() {
                                    self.community.viewing_user_name = None;
                                    self.community.tab = CommunityTab::Profile;
                                }
                                ui.add_space(4.0);
                                if sidebar_footer_item(
                                    ui,
                                    &cp,
                                    Icon::Settings,
                                    if is_zh { "设置" } else { "Settings" },
                                )
                                .on_hover_text("高校认证、消息与发信设置")
                                .clicked()
                                {
                                    self.community.tab = CommunityTab::Settings;
                                }
                            });

                        // Main nav items (clean: Pools, Blog, Message Center)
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
                                &cp,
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

            // 4. Main Content Area
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(cp.canvas)
                        .inner_margin(egui::Margin::symmetric(22, 16)),
                )
                .show(child, |ui| match self.community.tab {
                    CommunityTab::Pools => self.community_pools_view(child, ui, &cp, is_zh),
                    CommunityTab::Blog => self.community_blog_view(child, ui, &cp, is_zh),
                    CommunityTab::Messages => self.community_messages_view(child, ui, &cp, is_zh),
                    CommunityTab::Profile => self.community_profile_view(child, ui, &cp, is_zh),
                    CommunityTab::Bookmarks => self.community_bookmarks_view(ui, &cp),
                    CommunityTab::History => self.community_history_view(ui, &cp),
                    CommunityTab::Settings => self.community_settings_view(ui, &cp, is_zh),
                });

            // 5. Publish Settings Modal for Blog (Image #6: topic tags, pool association, summary, visibility)
            if self.community.show_publish_modal {
                self.community_publish_modal(child, &cp);
            }
        });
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
                .with_inner_size([820.0, 680.0])
                .with_min_inner_size([560.0, 420.0]);
            let mut still_open = true;
            ctx.show_viewport_immediate(vp_id, builder, |child, _| {
                if child.input(|i| i.viewport().close_requested()) {
                    still_open = false;
                    return;
                }
                let cp = ThemePalette::for_mode_with_accent(dark, accent);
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

    /// Publish Settings Modal before finalizing a blog post (Image #6: tags, pool binding, summary, visibility).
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
                        egui::ComboBox::from_id_salt("publish_pool_bind")
                            .width(300.0)
                            .selected_text(selected_label)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        self.community.new_post_pool_id.is_none(),
                                        "不关联文库池",
                                    )
                                    .clicked()
                                {
                                    self.community.new_post_pool_id = None;
                                    self.community.new_post_ref_paper_title.clear();
                                }
                                for pl in self.community.pools.clone() {
                                    if !self.community.can_access_pool(&pl) {
                                        continue;
                                    }
                                    let active = self.community.new_post_pool_id.as_deref()
                                        == Some(&pl.id);
                                    if ui.selectable_label(active, &pl.title).clicked() {
                                        self.community.new_post_pool_id = Some(pl.id.clone());
                                    }
                                }
                            });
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

        // Separate Blog Composer with Markdown split preview + attachments + Publish Settings Modal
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
                            ui.add_sized(
                                egui::vec2(half_w, body_h),
                                egui::TextEdit::multiline(&mut self.community.new_post_body),
                            );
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
        let q = if !self.community.global_search.trim().is_empty() {
            self.community.global_search.trim().to_lowercase()
        } else {
            self.community.blog_search.trim().to_lowercase()
        };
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
                                    let resp = egui::Frame::NONE
                                        .fill(if sel { p.primary_tint } else { p.surface_input })
                                        .stroke(egui::Stroke::new(
                                            1.0_f32,
                                            if sel { p.primary } else { p.hairline_soft },
                                        ))
                                        .corner_radius(egui::CornerRadius::same(RADIUS_MD))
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
                                                            egui::RichText::new(&post.summary)
                                                                .size(TEXT_XS)
                                                                .color(p.muted),
                                                        )
                                                        .truncate(),
                                                    );
                                                }
                                                ui.add_space(4.0);
                                                crate::theme::row_centered(ui, 18.0, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(&post.author_name)
                                                            .size(TEXT_XS)
                                                            .color(p.muted),
                                                    );
                                                    let (hr, _) = ui.allocate_exact_size(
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
                                                            post.likes_count.to_string(),
                                                        )
                                                        .size(TEXT_XS)
                                                        .color(p.muted_soft),
                                                    );
                                                    let (cr, _) = ui.allocate_exact_size(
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
                                                            post.comment_count.to_string(),
                                                        )
                                                        .size(TEXT_XS)
                                                        .color(p.muted_soft),
                                                    );
                                                });
                                            });
                                        })
                                        .response
                                        .interact(egui::Sense::click());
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
                    let Some(post) = self
                        .community
                        .selected_post_id
                        .as_deref()
                        .and_then(|id| self.community.posts.iter().find(|x| x.id == id))
                        .cloned()
                    else {
                        ui.add_space(48.0);
                        ui.weak("从左侧选择一篇文章");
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

                                // ONLY show pool jump pill when ACTUALLY linked to an existing pool (Image #6 fix!)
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

                                // Bottom icon action bar (Like, Bookmark, Comment count, Copy link)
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

                                // Rich Media Comments (Image #6: right-click Copy/Delete + bottom Like/Reply + Emoji/Image/GIF!)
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
                                                                // Bottom Like & Reply bar on comment (Image #6!)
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
                                        // Right-click menu on comment: Copy / Reply / Delete!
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

                                // Rich Comment Composer (Emoji + Image/GIF)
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
                                    .on_hover_text("表情")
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
                                                "已选 {} 张图片/GIF",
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
                                    ui.horizontal_wrapped(|ui| {
                                        for &em in EMOJI_PRESETS {
                                            if ui.small_button(em).clicked() {
                                                self.community.new_comment_draft.push_str(em);
                                                self.community.show_blog_emoji = false;
                                            }
                                        }
                                    });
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

    /// Community Settings view (Verification + Message Settings + SMTP)
    fn community_settings_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette, is_zh: bool) {
        crate::theme::row_centered(ui, 34.0, |ui| {
            ui.label(
                egui::RichText::new(if is_zh { "设置" } else { "Settings" })
                    .size(TEXT_LG)
                    .strong()
                    .color(p.ink),
            );
            ui.add_space(12.0);
            for (st, lbl) in [
                (CommunitySettingsTab::Verification, "高校认证"),
                (CommunitySettingsTab::Messages, "消息通知"),
                (CommunitySettingsTab::Smtp, "发信邮箱"),
            ] {
                if ui
                    .selectable_label(self.community.settings_tab == st, lbl)
                    .clicked()
                {
                    self.community.settings_tab = st;
                }
            }
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(10.0);
        match self.community.settings_tab {
            CommunitySettingsTab::Verification => self.community_verification_view(ui, p, is_zh),
            CommunitySettingsTab::Messages => self.community_message_settings_panel(ui, p),
            CommunitySettingsTab::Smtp => self.community_smtp_settings_view(ui, p),
        }
    }

    fn community_smtp_settings_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        egui::Frame::NONE
            .fill(p.sidebar)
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

    /// Shared University Verification view (used inside both Community Settings and Main Window Settings).
    pub(super) fn community_verification_view(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        is_zh: bool,
    ) {
        let _ = is_zh;
        egui::ScrollArea::vertical()
            .id_salt("community_verification_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    // Channel 1: .edu.cn
                    egui::Frame::NONE
                        .fill(p.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                        .inner_margin(egui::Margin::symmetric(18, 16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                crate::theme::row_centered(ui, 24.0, |ui| {
                                    ui.label(
                                        egui::RichText::new("通道 1 · .edu.cn 教育邮箱认证")
                                            .size(TEXT_MD)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    if self.community.profile.edu_verified {
                                        crate::theme::status_pill(
                                            ui,
                                            &format!(
                                                "已认证 · {}",
                                                self.community.profile.edu_university
                                            ),
                                            p.success,
                                            p.success_tint,
                                            p.success,
                                        );
                                    }
                                });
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
                                        egui::TextEdit::singleline(
                                            &mut self.community.edu_code_draft,
                                        )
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

                    // Channel 2: Alumni Invite Code WITH Delete/Revoke button (Image #2 fix!)
                    egui::Frame::NONE
                        .fill(p.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                        .inner_margin(egui::Margin::symmetric(18, 16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                crate::theme::row_centered(ui, 24.0, |ui| {
                                    ui.label(
                                        egui::RichText::new("通道 2 · 校友邀请码")
                                            .size(TEXT_MD)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    if self.community.profile.endorsed {
                                        crate::theme::status_pill(
                                            ui,
                                            &format!(
                                                "校友 · {}",
                                                self.community.profile.endorsed_university
                                            ),
                                            p.accent_teal,
                                            p.accent_teal_tint,
                                            p.accent_teal,
                                        );
                                    }
                                });
                                ui.add_space(10.0);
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
                                ui.add_space(10.0);
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    ui.label("签发次数");
                                    ui.add(
                                        egui::DragValue::new(
                                            &mut self.community.endorse_max_uses_draft,
                                        )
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

                    ui.add_space(12.0);

                    // Channel 3: Unverified + 3,240 Chinese schools 1-char typeahead (NO 本科/专科 label!) + optional Campus
                    egui::Frame::NONE
                        .fill(p.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                        .inner_margin(egui::Margin::symmetric(18, 16))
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
                                let mut uni_changed = false;
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    ui.label("高校");
                                    let te = ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.community.self_uni_draft,
                                        )
                                        .desired_width(220.0),
                                    );
                                    if te.changed() {
                                        uni_changed = true;
                                        self.community.show_school_popup = true;
                                    }
                                    ui.label("校区（选填）");
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.community.self_campus_draft,
                                        )
                                        .desired_width(140.0),
                                    );
                                });
                                // Instant 1-character typeahead dropdown for all 3,240 Chinese universities & colleges!
                                if self.community.show_school_popup
                                    && !self.community.self_uni_draft.trim().is_empty()
                                {
                                    let matches =
                                        search_cn_schools(&self.community.self_uni_draft, 8);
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
                                let _ = uni_changed;
                                ui.add_space(8.0);
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    ui.label("院系");
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.community.self_dept_draft,
                                        )
                                        .desired_width(220.0),
                                    );
                                    if secondary_button(ui, p, "保存").clicked() {
                                        self.community.show_school_popup = false;
                                        let uid = self.identity.user_id.clone();
                                        self.community.save_self_affiliation(&uid);
                                    }
                                });
                            });
                        });
                });
            });
    }
}
