//! Standalone OS window (`egui::ViewportId`) for FolioLab's Public Library Pools,
//! Blog Plaza & Comments, Comment History, Notifications, and University Verification.

use super::*;
use crate::collab::community_proto::{BlogPost, PublicPool};
use crate::community::{BlogSubTab, CommunityTab, PoolFilter};

fn trunc_chars(s: &str, max: usize) -> String {
    if s.chars().count() > max {
        format!("{}…", s.chars().take(max.saturating_sub(1)).collect::<String>())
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
                    .map(|s| [s.x.max(820.0), s.y.max(540.0)])
                    .unwrap_or([1140.0, 760.0]),
            )
            .with_min_inner_size([820.0, 540.0]);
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
            // Wait 3 frames before recording outer_rect so initial OS placement never overwrites saved pos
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
            // Cache theme per viewport to eliminate multi-monitor drag lag (Item 1)
            let cp = if self.community.applied_theme != Some((dark, accent)) {
                self.community.applied_theme = Some((dark, accent));
                apply_theme_with_accent(child, dark, accent)
            } else {
                ThemePalette::for_mode_with_accent(dark, accent)
            };

            // Bottom auto-dismiss toast bar (Item 13)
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
                        crate::theme::row_centered(ui, 28.0, |ui| {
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

            // Left editorial navigation rail
            egui::SidePanel::left("community_rail")
                .resizable(false)
                .exact_width(224.0)
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(cp.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, cp.hairline_soft))
                        .inner_margin(egui::Margin::symmetric(14, 16)),
                )
                .show(child, |ui| {
                    // Account card matching main window style (Item 10)
                    egui::Frame::NONE
                        .fill(cp.canvas)
                        .stroke(egui::Stroke::new(1.0_f32, cp.hairline))
                        .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if self.community.editing_nickname {
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.community.nickname_draft)
                                            .desired_width((ui.available_width() - 56.0).max(60.0)),
                                    );
                                    if compact_button(ui, &cp, "保存").clicked() {
                                        let next = self.community.nickname_draft.trim().to_owned();
                                        if !next.is_empty() {
                                            self.identity.user_name = next.clone();
                                            let _ = self.db.execute(
                                                "UPDATE app_prefs SET value=?1 WHERE key='user_name'",
                                                [&next],
                                            );
                                            let _ = self.db.execute(
                                                "INSERT OR REPLACE INTO app_prefs(key, value) VALUES('user_name', ?1)",
                                                [&next],
                                            );
                                        }
                                        self.community.editing_nickname = false;
                                    }
                                });
                            } else {
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    let (dot, _) = ui.allocate_exact_size(
                                        egui::vec2(10.0, 10.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(
                                        dot.center(),
                                        4.5,
                                        parse_hex_color(&self.identity.user_color),
                                    );
                                    ui.label(
                                        egui::RichText::new(&self.identity.user_name)
                                            .size(TEXT_BASE)
                                            .strong()
                                            .color(cp.ink),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .small_button("改名")
                                                .on_hover_text("修改显示昵称")
                                                .clicked()
                                            {
                                                self.community.nickname_draft =
                                                    self.identity.user_name.clone();
                                                self.community.editing_nickname = true;
                                            }
                                        },
                                    );
                                });
                            }
                            let uni = self.community.profile.display_university().to_owned();
                            if !uni.is_empty() {
                                ui.add_space(3.0);
                                let uni_color = if self.community.profile.edu_verified {
                                    cp.primary
                                } else if self.community.profile.endorsed {
                                    cp.accent_teal
                                } else {
                                    cp.muted_soft
                                };
                                ui.label(egui::RichText::new(&uni).size(TEXT_XS).color(uni_color));
                            }
                            ui.add_space(6.0);
                            if self.community.profile.edu_verified {
                                crate::theme::status_pill(
                                    ui,
                                    "edu.cn 已认证",
                                    cp.success,
                                    cp.success_tint,
                                    cp.success,
                                );
                            } else if self.community.profile.endorsed {
                                crate::theme::status_pill(
                                    ui,
                                    "校友认证",
                                    cp.accent_teal,
                                    cp.accent_teal_tint,
                                    cp.accent_teal,
                                );
                            } else {
                                crate::theme::status_pill(
                                    ui,
                                    "未认证",
                                    cp.muted,
                                    cp.surface_card,
                                    cp.hairline,
                                );
                            }
                        });

                    ui.add_space(14.0);

                    let unread = self.community.unread_notification_count();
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
                            Some(self.community.posts.len()),
                        ),
                        (
                            CommunityTab::MyComments,
                            Icon::FileText,
                            if is_zh { "留言记录" } else { "My Comments" },
                            Some(self.community.my_comments.len()),
                        ),
                        (
                            CommunityTab::Notifications,
                            Icon::Sparkles,
                            if is_zh { "消息通知" } else { "Notifications" },
                            Some(unread),
                        ),
                        (
                            CommunityTab::Verification,
                            Icon::ShieldCheck,
                            if is_zh { "高校认证" } else { "Verification" },
                            None,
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
                        ui.add_space(3.0);
                    }
                });

            // Main content area
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(cp.canvas)
                        .inner_margin(egui::Margin::symmetric(22, 18)),
                )
                .show(child, |ui| {
                    match self.community.tab {
                        CommunityTab::Pools => self.community_pools_view(ui, &cp, is_zh),
                        CommunityTab::Blog => self.community_blog_view(ui, &cp, is_zh),
                        CommunityTab::MyComments => self.community_my_comments_view(ui, &cp, is_zh),
                        CommunityTab::Notifications => {
                            self.community_notifications_view(ui, &cp, is_zh)
                        }
                        CommunityTab::Verification => {
                            self.community_verification_view(ui, &cp, is_zh)
                        }
                    }
                });
        });
    }

    /// Standalone OS windows for individually detached blog articles (Item 15: like opening a web tab).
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
                                    crate::theme::row_centered(ui, 28.0, |ui| {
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
                                    });
                                    ui.add_space(12.0);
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

    fn community_pools_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette, is_zh: bool) {
        // Top header bar with strictly aligned right CTA
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 34.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(if is_zh { "公开文库池" } else { "Public Pools" })
                        .size(TEXT_LG)
                        .strong()
                        .color(p.ink),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, p, if is_zh { "+ 新建文库池" } else { "+ New Pool" })
                        .clicked()
                    {
                        self.community.show_create_pool = !self.community.show_create_pool;
                    }
                });
            },
        );
        ui.add_space(10.0);

        if self.community.show_create_pool {
            egui::Frame::NONE
                .fill(p.sidebar)
                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                .inner_margin(egui::Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        crate::theme::row_centered(ui, 28.0, |ui| {
                            ui.label("名称");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.new_pool_title)
                                    .desired_width(220.0),
                            );
                            ui.label("标签");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.new_pool_tags)
                                    .desired_width(180.0),
                            );
                        });
                        ui.add_space(6.0);
                        crate::theme::row_centered(ui, 28.0, |ui| {
                            ui.label("高校");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.new_pool_uni)
                                    .desired_width(180.0),
                            );
                            ui.label("简介");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.new_pool_desc)
                                    .desired_width((ui.available_width() - 36.0).max(120.0)),
                            );
                        });
                        ui.add_space(8.0);
                        crate::theme::row_centered(ui, 28.0, |ui| {
                            ui.checkbox(
                                &mut self.community.new_pool_campus_only,
                                "仅本校已认证成员可见",
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if secondary_button(ui, p, "取消").clicked() {
                                        self.community.show_create_pool = false;
                                    }
                                    if primary_button(ui, p, "创建").clicked() {
                                        let uid = self.identity.user_id.clone();
                                        let uname = self.identity.user_name.clone();
                                        self.community.create_pool(&uid, &uname);
                                    }
                                },
                            );
                        });
                    });
                });
            ui.add_space(10.0);
        }

        // Search + visibility filter + tag filter strip
        crate::theme::row_centered(ui, 28.0, |ui| {
            ui.label("搜索");
            ui.add(
                egui::TextEdit::singleline(&mut self.community.pool_search).desired_width(200.0),
            );
            ui.add_space(6.0);
            for (flt, lbl) in [
                (PoolFilter::All, "全部"),
                (PoolFilter::PublicOnly, "全网公开"),
                (PoolFilter::CampusVerifiedOnly, "校内私密"),
            ] {
                if ui
                    .selectable_label(self.community.pool_filter == flt, lbl)
                    .clicked()
                {
                    self.community.pool_filter = flt;
                }
            }
        });

        // Tag chips (capped length)
        let mut all_tags: Vec<String> = self
            .community
            .pools
            .iter()
            .flat_map(|pl| pl.tags.split(','))
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .collect();
        all_tags.sort();
        all_tags.dedup();
        if !all_tags.is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(self.community.pool_tag_filter.is_none(), "全部标签")
                    .clicked()
                {
                    self.community.pool_tag_filter = None;
                }
                for tag in all_tags.iter().take(12) {
                    let short = trunc_chars(tag, 12);
                    let active = self.community.pool_tag_filter.as_deref() == Some(tag.as_str());
                    if ui.selectable_label(active, format!("#{short}")).clicked() {
                        self.community.pool_tag_filter = if active { None } else { Some(tag.clone()) };
                    }
                }
            });
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        let q = self.community.pool_search.trim().to_lowercase();
        let tag_f = self.community.pool_tag_filter.clone();
        let filtered: Vec<PublicPool> = self
            .community
            .pools
            .iter()
            .filter(|pool| match self.community.pool_filter {
                PoolFilter::All => true,
                PoolFilter::PublicOnly => pool.visibility != "campus_verified",
                PoolFilter::CampusVerifiedOnly => pool.visibility == "campus_verified",
            })
            .filter(|pool| {
                tag_f.as_ref().is_none_or(|tf| {
                    pool.tags
                        .split(',')
                        .any(|t| t.trim().eq_ignore_ascii_case(tf))
                })
            })
            .filter(|pool| {
                q.is_empty()
                    || pool.title.to_lowercase().contains(&q)
                    || pool.university.to_lowercase().contains(&q)
                    || pool.tags.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        let total_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = (total_w * 0.34).clamp(210.0, 310.0);
        let right_w = (total_w - left_w - 21.0).max(260.0);

        ui.horizontal_top(|ui| {
            // Left column: folder-like pool list
            ui.allocate_ui(egui::vec2(left_w, avail_h), |ui| {
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("community_pools_list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                if filtered.is_empty() {
                                    ui.add_space(28.0);
                                    ui.weak("暂无文库池");
                                }
                                for pool in &filtered {
                                    let sel = self.community.selected_pool_id.as_deref()
                                        == Some(&pool.id);
                                    let resp = egui::Frame::NONE
                                        .fill(if sel { p.primary_tint } else { p.surface_input })
                                        .stroke(egui::Stroke::new(
                                            1.0_f32,
                                            if sel { p.primary } else { p.hairline_soft },
                                        ))
                                        .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                        .inner_margin(egui::Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.vertical(|ui| {
                                                crate::theme::row_centered(ui, 28.0, |ui| {
                                                    let (ic, _) = ui.allocate_exact_size(
                                                        egui::vec2(14.0, 14.0),
                                                        egui::Sense::hover(),
                                                    );
                                                    paint_icon(
                                                        ui.painter(),
                                                        ic,
                                                        Icon::Folder,
                                                        if sel { p.primary } else { p.muted },
                                                    );
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&pool.title)
                                                                .size(TEXT_BASE)
                                                                .strong()
                                                                .color(p.ink),
                                                        )
                                                        .truncate(),
                                                    );
                                                });
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    if pool.visibility == "campus_verified" {
                                                        crate::theme::status_pill(
                                                            ui,
                                                            "校内私密",
                                                            p.warning,
                                                            p.warning_tint,
                                                            p.warning,
                                                        );
                                                    } else {
                                                        crate::theme::status_pill(
                                                            ui,
                                                            "公开",
                                                            p.primary,
                                                            p.primary_tint,
                                                            p.primary,
                                                        );
                                                    }
                                                    for t in pool.tags.split(',').filter(|s| !s.trim().is_empty()).take(2) {
                                                        ui.label(
                                                            egui::RichText::new(format!(
                                                                "#{}",
                                                                trunc_chars(t.trim(), 10)
                                                            ))
                                                            .size(TEXT_XS)
                                                            .color(p.muted),
                                                        );
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{} 篇",
                                                            pool.paper_count
                                                        ))
                                                        .size(TEXT_XS)
                                                        .color(p.muted_soft),
                                                    );
                                                });
                                            });
                                        })
                                        .response
                                        .interact(egui::Sense::click());
                                    if resp.clicked() {
                                        self.community.selected_pool_id = Some(pool.id.clone());
                                        self.community.selected_pool_paper_id = None;
                                        self.community.load_pool_papers(&pool.id);
                                        self.community.load_pool_comments(&pool.id);
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                        });
                });
            });

            // Crisp 1px vertical divider between Pool list and Papers pane (Item 16)
            let (div_rect, _) = ui.allocate_exact_size(egui::vec2(1.0, avail_h), egui::Sense::hover());
            ui.painter().line_segment(
                [div_rect.center_top(), div_rect.center_bottom()],
                egui::Stroke::new(1.0_f32, p.hairline_soft),
            );
            ui.add_space(12.0);

            // Right column: papers + upload + write blog + pool comments
            ui.allocate_ui(egui::vec2(right_w, avail_h), |ui| {
                ui.vertical(|ui| {
                    let Some(pool) = self
                        .community
                        .selected_pool_id
                        .as_deref()
                        .and_then(|id| self.community.pools.iter().find(|x| x.id == id))
                        .cloned()
                    else {
                        ui.add_space(48.0);
                        ui.weak("从左侧选择一个文库池");
                        return;
                    };

                    // Right pane header (strictly aligned, never clipped)
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 32.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&pool.title)
                                        .size(17.0)
                                        .strong()
                                        .color(p.ink),
                                )
                                .truncate(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let selected_paper = self
                                        .community
                                        .selected_pool_paper_id
                                        .as_deref()
                                        .and_then(|pid| {
                                            self.community
                                                .pool_papers
                                                .iter()
                                                .find(|pp| pp.id == pid)
                                        })
                                        .cloned();
                                    let can_access = self.community.can_access_pool(&pool);
                                    if primary_button_state(
                                        ui,
                                        p,
                                        "上传 PDF",
                                        can_access,
                                        None,
                                        None,
                                    )
                                    .clicked()
                                    {
                                        let uid = self.identity.user_id.clone();
                                        let uname = self.identity.user_name.clone();
                                        self.community.upload_pdfs_to_pool(&pool.id, &uid, &uname);
                                    }
                                    // Write Blog button: requires selecting a paper (Item 16)
                                    if secondary_button_state(
                                        ui,
                                        p,
                                        "写博客",
                                        can_access && selected_paper.is_some(),
                                        Some("请先选中一篇文献"),
                                    )
                                    .clicked()
                                    {
                                        if let Some(sp) = selected_paper {
                                            self.community.tab = CommunityTab::Blog;
                                            self.community.blog_sub_tab = BlogSubTab::Compose;
                                            self.community.new_post_title =
                                                format!("精读：{}", sp.title);
                                            self.community.new_post_pool_id =
                                                Some(pool.id.clone());
                                            self.community.new_post_ref_paper_title =
                                                sp.title.clone();
                                            self.community.new_post_notify_user =
                                                Some(sp.contributor_name.clone());
                                            if self.community.new_post_body.is_empty() {
                                                self.community.new_post_body = format!(
                                                    "@{}\n\n# {}\n\n",
                                                    sp.contributor_name, sp.title
                                                );
                                            }
                                        }
                                    }
                                },
                            );
                        },
                    );
                    if !pool.description.is_empty() {
                        ui.add_space(3.0);
                        ui.label(egui::RichText::new(&pool.description).size(TEXT_SM).color(p.muted));
                    }
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(8.0);

                    if !self.community.can_access_pool(&pool) {
                        egui::Frame::NONE
                            .fill(p.warning_tint)
                            .stroke(egui::Stroke::new(1.0_f32, p.warning))
                            .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                            .inner_margin(egui::Margin::symmetric(16, 14))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "仅「{}」通过 .edu.cn 邮箱认证的成员可见",
                                            pool.university
                                        ))
                                        .strong()
                                        .color(p.ink),
                                    );
                                    ui.add_space(8.0);
                                    if primary_button(ui, p, "前往高校认证").clicked() {
                                        self.community.tab = CommunityTab::Verification;
                                    }
                                });
                            });
                        return;
                    }

                    egui::ScrollArea::vertical()
                        .id_salt(("pool_detail_scroll", &pool.id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                if self.community.pool_papers.is_empty() {
                                    ui.add_space(16.0);
                                    ui.weak("暂无文献，点击右上角「上传 PDF」或从个人文库右键上传。");
                                }
                                for paper in self.community.pool_papers.clone() {
                                    let sel = self.community.selected_pool_paper_id.as_deref()
                                        == Some(&paper.id);
                                    let card = egui::Frame::NONE
                                        .fill(if sel { p.primary_tint } else { p.surface_input })
                                        .stroke(egui::Stroke::new(
                                            1.0_f32,
                                            if sel { p.primary } else { p.hairline_soft },
                                        ))
                                        .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                        .inner_margin(egui::Margin::symmetric(12, 9))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&paper.title)
                                                        .size(TEXT_BASE)
                                                        .strong()
                                                        .color(p.ink),
                                                );
                                                ui.add_space(3.0);
                                                crate::theme::row_centered(ui, 28.0, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{} · {}",
                                                            paper.contributor_name,
                                                            if paper.year.is_empty() {
                                                                &paper.journal
                                                            } else {
                                                                &paper.year
                                                            }
                                                        ))
                                                        .size(TEXT_XS)
                                                        .color(p.muted),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if compact_button(ui, p, "收入文库")
                                                                .clicked()
                                                            {
                                                                let res = self.db.execute(
                                                                    "INSERT INTO papers(title, authors, year, journal, doi, abstract_text, pdf_path, reading_status)
                                                                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, '', 'To read')",
                                                                    params![
                                                                        paper.title,
                                                                        paper.authors,
                                                                        paper.year,
                                                                        paper.journal,
                                                                        paper.doi,
                                                                        paper.abstract_text
                                                                    ],
                                                                );
                                                                if res.is_ok() {
                                                                    let _ = self.reload();
                                                                    self.community.set_feedback(
                                                                        true,
                                                                        "已收入个人文库",
                                                                    );
                                                                }
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                        })
                                        .response
                                        .interact(egui::Sense::click());
                                    if card.clicked() {
                                        self.community.selected_pool_paper_id =
                                            Some(paper.id.clone());
                                    }
                                    card.context_menu(|ui| {
                                        crate::theme::apply_context_menu_style(ui, p);
                                        if crate::theme::ctx_menu_item(
                                            ui,
                                            p,
                                            "写博客讨论此文献",
                                            None,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            self.community.tab = CommunityTab::Blog;
                                            self.community.blog_sub_tab = BlogSubTab::Compose;
                                            self.community.new_post_title =
                                                format!("精读：{}", paper.title);
                                            self.community.new_post_pool_id =
                                                Some(pool.id.clone());
                                            self.community.new_post_ref_paper_title =
                                                paper.title.clone();
                                            self.community.new_post_notify_user =
                                                Some(paper.contributor_name.clone());
                                            ui.close_menu();
                                        }
                                        if crate::theme::ctx_menu_item(
                                            ui,
                                            p,
                                            "收入我的文库",
                                            None,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            let _ = self.db.execute(
                                                "INSERT INTO papers(title, authors, year, journal, doi, abstract_text, pdf_path, reading_status)
                                                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, '', 'To read')",
                                                params![
                                                    paper.title,
                                                    paper.authors,
                                                    paper.year,
                                                    paper.journal,
                                                    paper.doi,
                                                    paper.abstract_text
                                                ],
                                            );
                                            let _ = self.reload();
                                            self.community.set_feedback(true, "已收入个人文库");
                                            ui.close_menu();
                                        }
                                    });
                                    ui.add_space(6.0);
                                }

                                // Pool Comments / Suggestions section (Item 16)
                                ui.add_space(12.0);
                                ui.separator();
                                ui.add_space(8.0);
                                ui.label(
                                    egui::RichText::new("文库留言与建议")
                                        .size(TEXT_BASE)
                                        .strong()
                                        .color(p.ink),
                                );
                                ui.add_space(6.0);
                                let is_pool_admin = pool.owner_id == self.identity.user_id;
                                for c in self.community.pool_comments.clone() {
                                    egui::Frame::NONE
                                        .fill(p.surface_input)
                                        .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                                        .corner_radius(egui::CornerRadius::same(RADIUS_SM))
                                        .inner_margin(egui::Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.vertical(|ui| {
                                                crate::theme::row_centered(ui, 28.0, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(&c.author_name)
                                                            .size(TEXT_XS)
                                                            .strong()
                                                            .color(p.ink),
                                                    );
                                                    if !c.author_university.is_empty() {
                                                        let ucol = if c.author_edu_verified {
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
                                                    if is_pool_admin {
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                if ui
                                                                    .small_button(
                                                                        egui::RichText::new("删除")
                                                                            .color(p.error),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    let uid = self
                                                                        .identity
                                                                        .user_id
                                                                        .clone();
                                                                    self.community
                                                                        .delete_pool_comment(
                                                                            &c.id, &uid,
                                                                        );
                                                                }
                                                            },
                                                        );
                                                    }
                                                });
                                                ui.add_space(2.0);
                                                ui.label(
                                                    egui::RichText::new(&c.content)
                                                        .size(TEXT_SM)
                                                        .color(p.body),
                                                );
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
                                ui.add_space(6.0);
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.community.pool_comment_draft,
                                        )
                                        .desired_width((ui.available_width() - 88.0).max(120.0)),
                                    );
                                    if primary_button(ui, p, "留言").clicked() {
                                        let uid = self.identity.user_id.clone();
                                        let uname = self.identity.user_name.clone();
                                        self.community.add_pool_comment(&pool.id, &uid, &uname);
                                    }
                                });
                            });
                        });
                });
            });
        });
    }

    fn community_blog_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette, is_zh: bool) {
        // Header with Blog sub-tabs: 博客广场 | 我的发布 | 写博客
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 34.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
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
                    (BlogSubTab::Compose, "写博客"),
                ] {
                    if ui
                        .selectable_label(self.community.blog_sub_tab == sub, lbl)
                        .clicked()
                    {
                        self.community.blog_sub_tab = sub;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.community.blog_sub_tab != BlogSubTab::Compose {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.blog_search)
                                .desired_width(180.0),
                        );
                        ui.label("搜索");
                    }
                });
            },
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(10.0);

        // Separate Blog Composer view (Item 15: Markdown mode + Plain text mode + file attachments)
        if self.community.blog_sub_tab == BlogSubTab::Compose {
            ui.vertical(|ui| {
                crate::theme::row_centered(ui, 28.0, |ui| {
                    ui.label("标题");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.community.new_post_title)
                            .desired_width(320.0),
                    );
                    ui.label("标签");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.community.new_post_tags)
                            .desired_width(160.0),
                    );
                });
                ui.add_space(8.0);
                crate::theme::row_centered(ui, 28.0, |ui| {
                    ui.label("编辑模式");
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
                    }
                    ui.add_space(12.0);
                    if secondary_button(ui, p, "+ 添加附件").clicked() {
                        if let Some(files) = rfd::FileDialog::new().pick_files() {
                            for f in files {
                                self.community
                                    .new_post_attachments
                                    .push(f.to_string_lossy().into_owned());
                            }
                        }
                    }
                    if !self.community.new_post_ref_paper_title.is_empty() {
                        crate::theme::status_pill(
                            ui,
                            &format!(
                                "关联文献：{}",
                                trunc_chars(&self.community.new_post_ref_paper_title, 20)
                            ),
                            p.primary,
                            p.primary_tint,
                            p.primary,
                        );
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
                ui.add_sized(
                    egui::vec2(ui.available_width(), body_h),
                    egui::TextEdit::multiline(&mut self.community.new_post_body),
                );
                ui.add_space(10.0);
                crate::theme::row_centered(ui, 28.0, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, p, "发布").clicked() {
                            let uid = self.identity.user_id.clone();
                            let uname = self.identity.user_name.clone();
                            self.community.publish_post(&uid, &uname);
                        }
                        if secondary_button(ui, p, "返回").clicked() {
                            self.community.blog_sub_tab = BlogSubTab::Plaza;
                        }
                    });
                });
            });
            return;
        }

        // Plaza / MyPosts list + vertical article reader
        let q = self.community.blog_search.trim().to_lowercase();
        let my_uid = self.identity.user_id.clone();
        let posts: Vec<BlogPost> = self
            .community
            .posts
            .iter()
            .filter(|post| {
                self.community.blog_sub_tab == BlogSubTab::Plaza || post.author_id == my_uid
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
        let left_w = (total_w * 0.34).clamp(210.0, 310.0);
        let right_w = (total_w - left_w - 21.0).max(280.0);

        ui.horizontal_top(|ui| {
            // Left column: post cards
            ui.allocate_ui(egui::vec2(left_w, avail_h), |ui| {
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("community_blog_list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                if posts.is_empty() {
                                    ui.add_space(28.0);
                                    ui.weak("暂无博客");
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
                                                ui.add_space(4.0);
                                                crate::theme::row_centered(ui, 28.0, |ui| {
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
                                        self.community.selected_post_id = Some(post.id.clone());
                                        self.community.load_post_comments(&post.id);
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                        });
                });
            });

            // Crisp 1px vertical divider
            let (div_rect, _) = ui.allocate_exact_size(egui::vec2(1.0, avail_h), egui::Sense::hover());
            ui.painter().line_segment(
                [div_rect.center_top(), div_rect.center_bottom()],
                egui::Stroke::new(1.0_f32, p.hairline_soft),
            );
            ui.add_space(12.0);

            // Right column: strictly VERTICAL article reader + bottom icon bar + comments (Fixes Image #4!)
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

                    egui::ScrollArea::vertical()
                        .id_salt(("blog_reader_scroll", &post.id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width());
                                crate::theme::row_centered(ui, 28.0, |ui| {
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
                                        },
                                    );
                                });
                                ui.add_space(6.0);
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    ui.label(
                                        egui::RichText::new(&post.author_name)
                                            .size(TEXT_SM)
                                            .strong()
                                            .color(p.body),
                                    );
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
                                    if !post.tags.is_empty() {
                                        ui.label(
                                            egui::RichText::new(format!("# {}", post.tags))
                                                .size(TEXT_XS)
                                                .color(p.primary),
                                        );
                                    }
                                });

                                // Clickable hyperlink back to referenced pool/paper (Item 16)
                                if let Some(ref_pid) = post.pool_id.clone() {
                                    ui.add_space(6.0);
                                    let link_text = if post.ref_paper_title.is_empty() {
                                        "跳转至关联文库池".to_owned()
                                    } else {
                                        format!("关联文献：{}（点击跳转文库池）", post.ref_paper_title)
                                    };
                                    if ui
                                        .link(
                                            egui::RichText::new(link_text)
                                                .size(TEXT_SM)
                                                .color(p.primary),
                                        )
                                        .clicked()
                                    {
                                        self.community.tab = CommunityTab::Pools;
                                        self.community.selected_pool_id = Some(ref_pid.clone());
                                        self.community.load_pool_papers(&ref_pid);
                                        self.community.load_pool_comments(&ref_pid);
                                    }
                                }

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(12.0);

                                // Formatted Markdown or plain body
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

                                // Attachments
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

                                // Bottom icon action bar (Item 18: icons for Like & Comment!)
                                ui.add_space(16.0);
                                crate::theme::row_centered(ui, 28.0, |ui| {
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
                                        self.community.toggle_like(&post.id, &uid);
                                    }
                                    ui.label(
                                        egui::RichText::new(post.likes_count.to_string())
                                            .size(TEXT_SM)
                                            .color(p.muted),
                                    );
                                    ui.add_space(12.0);
                                    if icon_button(
                                        ui,
                                        Icon::MessageSquare,
                                        p.muted,
                                        p.surface_card,
                                        None,
                                        28.0,
                                    )
                                    .on_hover_text("留言")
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
                                });

                                ui.add_space(12.0);
                                ui.separator();
                                ui.add_space(10.0);

                                // Comments list
                                for c in self.community.comments.clone() {
                                    let is_reply = c.parent_comment_id.is_some();
                                    ui.horizontal_top(|ui| {
                                        if is_reply {
                                            ui.add_space(20.0);
                                        }
                                        egui::Frame::NONE
                                            .fill(p.surface_input)
                                            .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                                            .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                            .inner_margin(egui::Margin::symmetric(12, 8))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.vertical(|ui| {
                                                    crate::theme::row_centered(ui, 28.0, |ui| {
                                                        ui.label(
                                                            egui::RichText::new(&c.author_name)
                                                                .size(TEXT_SM)
                                                                .strong()
                                                                .color(p.ink),
                                                        );
                                                        if !c.author_university.is_empty() {
                                                            let ucol = if c.author_edu_verified {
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
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                if compact_button(ui, p, "回复")
                                                                    .clicked()
                                                                {
                                                                    self.community
                                                                        .reply_to_comment_id =
                                                                        Some(c.id.clone());
                                                                    self.community
                                                                        .reply_to_author =
                                                                        Some(c.author_name.clone());
                                                                    self.community
                                                                        .focus_comment_input = true;
                                                                }
                                                            },
                                                        );
                                                    });
                                                    ui.add_space(4.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&c.content)
                                                                .size(TEXT_SM)
                                                                .color(p.body),
                                                        )
                                                        .wrap(),
                                                    );
                                                });
                                            });
                                    });
                                    ui.add_space(6.0);
                                }

                                // Comment composer
                                ui.add_space(8.0);
                                if let Some(target_author) = self.community.reply_to_author.clone() {
                                    crate::theme::row_centered(ui, 28.0, |ui| {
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
                                crate::theme::row_centered(ui, 28.0, |ui| {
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

    fn community_my_comments_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette, is_zh: bool) {
        ui.label(
            egui::RichText::new(if is_zh { "我的留言记录" } else { "My Comments" })
                .size(TEXT_LG)
                .strong()
                .color(p.ink),
        );
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);
        egui::ScrollArea::vertical()
            .id_salt("my_comments_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    if self.community.my_comments.is_empty() {
                        ui.weak("暂无留言记录");
                    }
                    for entry in self.community.my_comments.clone() {
                        let resp = egui::Frame::NONE
                            .fill(p.surface_input)
                            .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                            .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                            .inner_margin(egui::Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical(|ui| {
                                    crate::theme::row_centered(ui, 28.0, |ui| {
                                        crate::theme::status_pill(
                                            ui,
                                            if entry.kind == "blog" { "博客" } else { "文库池" },
                                            p.primary,
                                            p.primary_tint,
                                            p.primary,
                                        );
                                        ui.label(
                                            egui::RichText::new(&entry.target_title)
                                                .size(TEXT_SM)
                                                .strong()
                                                .color(p.ink),
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.label(egui::RichText::new(&entry.content).color(p.body));
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            if entry.kind == "blog" {
                                self.community.tab = CommunityTab::Blog;
                                self.community.blog_sub_tab = BlogSubTab::Plaza;
                                self.community.selected_post_id = Some(entry.target_id.clone());
                                self.community.load_post_comments(&entry.target_id);
                            } else {
                                self.community.tab = CommunityTab::Pools;
                                self.community.selected_pool_id = Some(entry.target_id.clone());
                                self.community.load_pool_papers(&entry.target_id);
                                self.community.load_pool_comments(&entry.target_id);
                            }
                        }
                        ui.add_space(6.0);
                    }
                });
            });
    }

    fn community_notifications_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette, is_zh: bool) {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 34.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(if is_zh { "消息通知" } else { "Notifications" })
                        .size(TEXT_LG)
                        .strong()
                        .color(p.ink),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, p, "全部已读").clicked() {
                        let uid = self.identity.user_id.clone();
                        self.community.mark_all_notifications_read(&uid);
                    }
                });
            },
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(10.0);
        egui::ScrollArea::vertical()
            .id_salt("community_notifications_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    if self.community.notifications.is_empty() {
                        ui.weak("暂无消息通知");
                    }
                    for item in self.community.notifications.clone() {
                        let resp = egui::Frame::NONE
                            .fill(if item.read {
                                p.surface_input
                            } else {
                                p.primary_tint
                            })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if item.read { p.hairline_soft } else { p.primary },
                            ))
                            .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                            .inner_margin(egui::Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&item.title)
                                            .size(TEXT_SM)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    ui.add_space(3.0);
                                    ui.label(
                                        egui::RichText::new(&item.content)
                                            .size(TEXT_SM)
                                            .color(p.body),
                                    );
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            if let Some(post_id) = item.ref_post_id {
                                self.community.tab = CommunityTab::Blog;
                                self.community.blog_sub_tab = BlogSubTab::Plaza;
                                self.community.selected_post_id = Some(post_id.clone());
                                self.community.load_post_comments(&post_id);
                            } else if let Some(pool_id) = item.ref_pool_id {
                                self.community.tab = CommunityTab::Pools;
                                self.community.selected_pool_id = Some(pool_id.clone());
                                self.community.load_pool_papers(&pool_id);
                                self.community.load_pool_comments(&pool_id);
                            }
                        }
                        ui.add_space(6.0);
                    }
                });
            });
    }

    pub(super) fn community_verification_view(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        is_zh: bool,
    ) {
        ui.label(
            egui::RichText::new(if is_zh { "高校认证" } else { "University Verification" })
                .size(TEXT_LG)
                .strong()
                .color(p.ink),
        );
        ui.add_space(12.0);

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
                                crate::theme::row_centered(ui, 28.0, |ui| {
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
                                ui.add_space(8.0);
                                egui::CollapsingHeader::new("SMTP 发信配置（真实发送邮件）")
                                    .id_salt("edu_smtp_cfg")
                                    .show(ui, |ui| {
                                        crate::theme::row_centered(ui, 28.0, |ui| {
                                            ui.label("SMTP 主机");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.community.smtp_host,
                                                )
                                                .desired_width(180.0),
                                            );
                                            ui.label("端口");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.community.smtp_port,
                                                )
                                                .desired_width(60.0),
                                            );
                                        });
                                        ui.add_space(6.0);
                                        crate::theme::row_centered(ui, 28.0, |ui| {
                                            ui.label("发信账号");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.community.smtp_user,
                                                )
                                                .desired_width(180.0),
                                            );
                                            ui.label("授权码");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.community.smtp_pass,
                                                )
                                                .password(true)
                                                .desired_width(140.0),
                                            );
                                        });
                                    });
                            });
                        });

                    ui.add_space(12.0);

                    // Channel 2: Alumni Invite Code (simplified, no lab requirement - Item 9)
                    egui::Frame::NONE
                        .fill(p.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                        .inner_margin(egui::Margin::symmetric(18, 16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                crate::theme::row_centered(ui, 28.0, |ui| {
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
                                        crate::theme::row_centered(ui, 28.0, |ui| {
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
                                        });
                                    }
                                }
                            });
                        });

                    ui.add_space(12.0);

                    // Channel 3: Unverified (clear limitation + visual distinction)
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
                                crate::theme::row_centered(ui, 28.0, |ui| {
                                    ui.label("高校");
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.community.self_uni_draft,
                                        )
                                        .desired_width(170.0),
                                    );
                                    ui.label("院系");
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.community.self_dept_draft,
                                        )
                                        .desired_width(170.0),
                                    );
                                    if secondary_button(ui, p, "保存").clicked() {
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
