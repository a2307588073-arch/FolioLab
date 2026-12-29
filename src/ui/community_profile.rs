//! Weibo / Douyin inspired User Profile Detail page, Bookmarks view, and Browsing History view.
//! Verification badge (`edu.cn 已认证` / `校友认证`) is revealed ONLY inside this profile view and Settings.

use super::*;
use crate::community::{
    format_short_time, BlogSubTab, CommunitySettingsTab, CommunityTab, MessageCategory, ProfileTab,
};

impl PaperApp {
    pub(super) fn community_profile_view(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        is_zh: bool,
    ) {
        let is_self = self
            .community
            .viewing_user_name
            .as_deref()
            .is_none_or(|n| n == self.identity.user_name);
        let display_name = self
            .community
            .viewing_user_name
            .clone()
            .unwrap_or_else(|| self.identity.user_name.clone());

        egui::ScrollArea::vertical()
            .id_salt("community_profile_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    // Weibo / Douyin style profile banner card
                    egui::Frame::NONE
                        .fill(p.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                        .inner_margin(egui::Margin::symmetric(20, 18))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                crate::theme::row_centered(ui, 44.0, |ui| {
                                    // Circular avatar
                                    let (av, _) = ui.allocate_exact_size(
                                        egui::vec2(40.0, 40.0),
                                        egui::Sense::hover(),
                                    );
                                    if is_self {
                                        self.ensure_avatar_texture(ctx);
                                    }
                                    if is_self && self.avatar_texture.is_some() {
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
                                        }
                                    } else {
                                        ui.painter().circle_filled(
                                            av.center(),
                                            19.0,
                                            parse_hex_color(&self.identity.user_color),
                                        );
                                        let ch = display_name
                                            .chars()
                                            .next()
                                            .unwrap_or('U')
                                            .to_uppercase()
                                            .to_string();
                                        ui.painter().text(
                                            av.center(),
                                            egui::Align2::CENTER_CENTER,
                                            ch,
                                            egui::FontId::proportional(16.0),
                                            egui::Color32::WHITE,
                                        );
                                    }
                                    ui.add_space(6.0);
                                    let info_w = (ui.available_width() - 210.0).max(180.0);
                                    ui.allocate_ui(egui::vec2(info_w, 44.0), |ui| {
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&display_name)
                                                        .size(18.0)
                                                        .strong()
                                                        .color(p.ink),
                                                );
                                                if is_self {
                                                    // Verification badge revealed inside User Profile Detail!
                                                    if self.community.profile.edu_verified {
                                                        crate::theme::status_pill(
                                                            ui,
                                                            &format!(
                                                                "edu.cn 已认证 · {}",
                                                                self.community
                                                                    .profile
                                                                    .edu_university
                                                            ),
                                                            p.success,
                                                            p.success_tint,
                                                            p.success,
                                                        );
                                                    } else if self.community.profile.endorsed {
                                                        crate::theme::status_pill(
                                                            ui,
                                                            &format!(
                                                                "校友认证 · {}",
                                                                self.community
                                                                    .profile
                                                                    .endorsed_university
                                                            ),
                                                            p.accent_teal,
                                                            p.accent_teal_tint,
                                                            p.accent_teal,
                                                        );
                                                    } else if !self
                                                        .community
                                                        .profile
                                                        .self_university
                                                        .is_empty()
                                                    {
                                                        crate::theme::status_pill(
                                                            ui,
                                                            &format!(
                                                                "{} · 未认证",
                                                                self.community
                                                                    .profile
                                                                    .self_university
                                                            ),
                                                            p.muted,
                                                            p.surface_card,
                                                            p.hairline,
                                                        );
                                                    }
                                                }
                                            });
                                            if is_self {
                                                let sub: Vec<&str> = [
                                                    self.community.profile.self_department.as_str(),
                                                    self.community.profile.self_campus.as_str(),
                                                    self.community
                                                        .profile
                                                        .research_interests
                                                        .as_str(),
                                                ]
                                                .into_iter()
                                                .filter(|s| !s.trim().is_empty())
                                                .collect();
                                                if !sub.is_empty() {
                                                    ui.label(
                                                        egui::RichText::new(sub.join(" · "))
                                                            .size(TEXT_XS)
                                                            .color(p.muted),
                                                    );
                                                }
                                            }
                                        });
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if is_self {
                                                if secondary_button(ui, p, "高校认证").clicked() {
                                                    self.community.tab = CommunityTab::Settings;
                                                    self.community.settings_tab =
                                                        CommunitySettingsTab::Verification;
                                                }
                                                if secondary_button(ui, p, "编辑资料").clicked() {
                                                    self.community.nickname_draft =
                                                        self.identity.user_name.clone();
                                                    self.community.profile_tab = ProfileTab::Edit;
                                                }
                                            } else {
                                                if primary_button(ui, p, "发私信").clicked() {
                                                    self.community.tab = CommunityTab::Messages;
                                                    self.community.msg_category =
                                                        MessageCategory::DirectMessages;
                                                    self.community.active_dm_peer =
                                                        Some(display_name.clone());
                                                }
                                                if secondary_button(ui, p, "返回我的主页").clicked()
                                                {
                                                    self.community.viewing_user_name = None;
                                                }
                                            }
                                        },
                                    );
                                });
                                if is_self && !self.community.profile.bio.is_empty() {
                                    ui.add_space(8.0);
                                    ui.label(
                                        egui::RichText::new(&self.community.profile.bio)
                                            .size(TEXT_SM)
                                            .color(p.body),
                                    );
                                }
                                ui.add_space(10.0);
                                let post_count = self
                                    .community
                                    .posts
                                    .iter()
                                    .filter(|x| {
                                        x.author_name == display_name && x.visibility != "draft"
                                    })
                                    .count();
                                let like_sum: usize = self
                                    .community
                                    .posts
                                    .iter()
                                    .filter(|x| x.author_name == display_name)
                                    .map(|x| x.likes_count)
                                    .sum();
                                let bookmark_count = self
                                    .community
                                    .posts
                                    .iter()
                                    .filter(|x| x.bookmarked_by_me)
                                    .count();
                                crate::theme::row_centered(ui, 24.0, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{post_count} 博客"))
                                            .size(TEXT_SM)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    ui.add_space(14.0);
                                    ui.label(
                                        egui::RichText::new(format!("{like_sum} 获赞"))
                                            .size(TEXT_SM)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    if is_self {
                                        ui.add_space(14.0);
                                        ui.label(
                                            egui::RichText::new(format!("{bookmark_count} 收藏"))
                                                .size(TEXT_SM)
                                                .strong()
                                                .color(p.ink),
                                        );
                                        ui.add_space(14.0);
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} 留言记录",
                                                self.community.my_comments.len()
                                            ))
                                            .size(TEXT_SM)
                                            .strong()
                                            .color(p.ink),
                                        );
                                    }
                                });
                            });
                        });

                    ui.add_space(12.0);

                    // Profile sub-tabs
                    crate::theme::row_centered(ui, 28.0, |ui| {
                        let tabs: Vec<(ProfileTab, &str)> = if is_self {
                            vec![
                                (ProfileTab::Posts, "发布的博客"),
                                (ProfileTab::Bookmarks, "收藏"),
                                (ProfileTab::Comments, "留言记录"),
                                (ProfileTab::Edit, "资料编辑"),
                            ]
                        } else {
                            vec![(ProfileTab::Posts, "Ta 发布的博客")]
                        };
                        for (pt, lbl) in tabs {
                            if ui
                                .selectable_label(self.community.profile_tab == pt, lbl)
                                .clicked()
                            {
                                if pt == ProfileTab::Edit {
                                    self.community.nickname_draft = self.identity.user_name.clone();
                                }
                                self.community.profile_tab = pt;
                            }
                        }
                    });
                    ui.separator();
                    ui.add_space(10.0);

                    match self.community.profile_tab {
                        ProfileTab::Posts => {
                            let posts: Vec<_> = self
                                .community
                                .posts
                                .iter()
                                .filter(|x| {
                                    x.author_name == display_name && x.visibility != "draft"
                                })
                                .cloned()
                                .collect();
                            if posts.is_empty() {
                                ui.weak("暂无发布内容");
                            }
                            for post in posts {
                                let resp = egui::Frame::NONE
                                    .fill(p.surface_input)
                                    .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                                    .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                    .inner_margin(egui::Margin::symmetric(14, 10))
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
                                                ui.label(
                                                    egui::RichText::new(&post.summary)
                                                        .size(TEXT_XS)
                                                        .color(p.muted),
                                                );
                                            }
                                            ui.label(
                                                egui::RichText::new(format_short_time(
                                                    &post.created_at,
                                                ))
                                                .size(10.0)
                                                .color(p.muted_soft),
                                            );
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if resp.clicked() {
                                    let uid = self.identity.user_id.clone();
                                    self.community.tab = CommunityTab::Blog;
                                    self.community.blog_sub_tab = BlogSubTab::Plaza;
                                    self.community.selected_post_id = Some(post.id.clone());
                                    self.community.load_post_comments(&post.id, &uid);
                                }
                                ui.add_space(6.0);
                            }
                        }
                        ProfileTab::Bookmarks => self.community_bookmarks_list(ui, p),
                        ProfileTab::Comments => self.community_my_comments_list(ui, p),
                        ProfileTab::Edit => {
                            egui::Frame::NONE
                                .fill(p.sidebar)
                                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                                .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                                .inner_margin(egui::Margin::symmetric(18, 16))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.vertical(|ui| {
                                        crate::theme::row_centered(ui, 28.0, |ui| {
                                            ui.label("显示昵称");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.community.nickname_draft,
                                                )
                                                .desired_width(220.0),
                                            );
                                        });
                                        ui.add_space(8.0);
                                        crate::theme::row_centered(ui, 28.0, |ui| {
                                            ui.label("个人简介");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.community.bio_draft,
                                                )
                                                .desired_width(360.0),
                                            );
                                        });
                                        ui.add_space(8.0);
                                        crate::theme::row_centered(ui, 28.0, |ui| {
                                            ui.label("研究方向");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.community.interests_draft,
                                                )
                                                .desired_width(360.0),
                                            );
                                        });
                                        ui.add_space(8.0);
                                        crate::theme::row_centered(ui, 28.0, |ui| {
                                            ui.label("校区（选填）");
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.community.self_campus_draft,
                                                )
                                                .desired_width(220.0),
                                            );
                                        });
                                        ui.add_space(12.0);
                                        crate::theme::row_centered(ui, 28.0, |ui| {
                                            if primary_button(ui, p, "保存个人资料").clicked() {
                                                let nick =
                                                    self.community.nickname_draft.trim().to_owned();
                                                if !nick.is_empty() {
                                                    self.identity.user_name = nick.clone();
                                                    self.set_pref("user_name", &nick);
                                                }
                                                let uid = self.identity.user_id.clone();
                                                self.community.save_self_affiliation(&uid);
                                            }
                                        });
                                    });
                                });
                        }
                    }
                    let _ = is_zh;
                });
            });
    }

    pub(super) fn community_bookmarks_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        ui.label(
            egui::RichText::new("我的收藏")
                .size(TEXT_LG)
                .strong()
                .color(p.ink),
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(10.0);
        egui::ScrollArea::vertical()
            .id_salt("community_bookmarks_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| self.community_bookmarks_list(ui, p));
            });
    }

    fn community_bookmarks_list(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        let posts: Vec<_> = self
            .community
            .posts
            .iter()
            .filter(|x| x.bookmarked_by_me)
            .cloned()
            .collect();
        if posts.is_empty() {
            ui.weak("暂无收藏内容");
            return;
        }
        for post in posts {
            let resp = egui::Frame::NONE
                .fill(p.surface_input)
                .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(&post.title)
                                .size(TEXT_BASE)
                                .strong()
                                .color(p.ink),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · {}",
                                post.author_name,
                                format_short_time(&post.created_at)
                            ))
                            .size(TEXT_XS)
                            .color(p.muted),
                        );
                    });
                })
                .response
                .interact(egui::Sense::click());
            if resp.clicked() {
                let uid = self.identity.user_id.clone();
                self.community.tab = CommunityTab::Blog;
                self.community.blog_sub_tab = BlogSubTab::Plaza;
                self.community.selected_post_id = Some(post.id.clone());
                self.community.load_post_comments(&post.id, &uid);
            }
            ui.add_space(6.0);
        }
    }

    fn community_my_comments_list(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        if self.community.my_comments.is_empty() {
            ui.weak("暂无留言记录");
            return;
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
                        crate::theme::row_centered(ui, 22.0, |ui| {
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
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format_short_time(&entry.created_at))
                                            .size(TEXT_XS)
                                            .color(p.muted_soft),
                                    );
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(&entry.content).color(p.body));
                    });
                })
                .response
                .interact(egui::Sense::click());
            if resp.clicked() {
                let uid = self.identity.user_id.clone();
                if entry.kind == "blog" {
                    self.community.tab = CommunityTab::Blog;
                    self.community.blog_sub_tab = BlogSubTab::Plaza;
                    self.community.selected_post_id = Some(entry.target_id.clone());
                    self.community.load_post_comments(&entry.target_id, &uid);
                } else {
                    self.community.tab = CommunityTab::Pools;
                    self.community.selected_pool_id = Some(entry.target_id.clone());
                    self.community.load_pool_folders(&entry.target_id);
                    self.community.load_pool_papers(&entry.target_id);
                    self.community.load_pool_comments(&entry.target_id, &uid);
                }
            }
            ui.add_space(6.0);
        }
    }

    pub(super) fn community_history_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        ui.label(
            egui::RichText::new("浏览历史")
                .size(TEXT_LG)
                .strong()
                .color(p.ink),
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(10.0);
        egui::ScrollArea::vertical()
            .id_salt("community_history_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    if self.community.history.is_empty() {
                        ui.weak("暂无浏览记录");
                        return;
                    }
                    for h in self.community.history.clone() {
                        let resp = egui::Frame::NONE
                            .fill(p.surface_input)
                            .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                            .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                            .inner_margin(egui::Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                crate::theme::row_centered(ui, 22.0, |ui| {
                                    crate::theme::status_pill(
                                        ui,
                                        if h.kind == "blog" { "博客" } else { "文献" },
                                        p.primary,
                                        p.primary_tint,
                                        p.primary,
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&h.title)
                                                .size(TEXT_SM)
                                                .color(p.ink),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new(format_short_time(
                                                    &h.visited_at,
                                                ))
                                                .size(TEXT_XS)
                                                .color(p.muted_soft),
                                            );
                                        },
                                    );
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() && h.kind == "blog" {
                            let uid = self.identity.user_id.clone();
                            self.community.tab = CommunityTab::Blog;
                            self.community.blog_sub_tab = BlogSubTab::Plaza;
                            self.community.selected_post_id = Some(h.target_id.clone());
                            self.community.load_post_comments(&h.target_id, &uid);
                        }
                        ui.add_space(5.0);
                    }
                });
            });
    }
}
