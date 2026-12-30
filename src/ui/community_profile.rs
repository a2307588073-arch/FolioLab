//! GitHub + Weibo/Douyin inspired Academic Profile page, Bookmarks view, and Browsing History view.
//! - Verification badge (`edu.cn 已认证` / `校友认证`) is revealed ONLY here and inside Settings.
//! - Supports full academic profile fields (college/department, campus, role, lab, location, links),
//!   GitHub-style `Profile README` (Markdown), and live Visitor Layout Preview.

use super::*;
use crate::collab::community_proto::VerificationProfile;
use crate::community::{
    format_short_time, BlogSubTab, CommunitySettingsTab, CommunityTab, MessageCategory, ProfileTab,
};

fn profile_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    crate::theme::row_centered(ui, 28.0, |ui| {
        ui.add_sized(
            [86.0, 22.0],
            egui::Label::new(egui::RichText::new(label).size(TEXT_SM)),
        );
        ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
    });
}

fn open_external_url(raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_owned()
    } else if trimmed.contains('@') && !trimmed.contains('/') {
        format!("mailto:{trimmed}")
    } else {
        format!("https://{trimmed}")
    };
    let _ = open::that(url);
}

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
        let display_name = if is_self && self.community.profile_preview_mode {
            let draft = self.community.nickname_draft.trim();
            if draft.is_empty() {
                self.identity.user_name.clone()
            } else {
                draft.to_owned()
            }
        } else {
            self.community
                .viewing_user_name
                .clone()
                .unwrap_or_else(|| self.identity.user_name.clone())
        };

        // Build snapshot of profile to display (live unsaved drafts when previewing own profile!)
        let view_profile: VerificationProfile = if is_self && self.community.profile_preview_mode {
            let mut pr = self.community.profile.clone();
            pr.self_department = self.community.self_dept_draft.trim().to_owned();
            pr.self_campus = self.community.self_campus_draft.trim().to_owned();
            pr.academic_role = self.community.academic_role_draft.trim().to_owned();
            pr.lab_name = self.community.lab_name_draft.trim().to_owned();
            pr.location = self.community.location_draft.trim().to_owned();
            pr.website_url = self.community.website_url_draft.trim().to_owned();
            pr.github_url = self.community.github_url_draft.trim().to_owned();
            pr.scholar_url = self.community.scholar_url_draft.trim().to_owned();
            pr.orcid = self.community.orcid_draft.trim().to_owned();
            pr.public_email = self.community.public_email_draft.trim().to_owned();
            pr.bio = self.community.bio_draft.trim().to_owned();
            pr.research_interests = self.community.interests_draft.trim().to_owned();
            pr.profile_readme = self.community.profile_readme_draft.clone();
            pr
        } else if is_self {
            self.community.profile.clone()
        } else {
            // Best-effort synthesis for another user from known posts/pools
            let mut pr = VerificationProfile::default();
            if let Some(post) = self
                .community
                .posts
                .iter()
                .find(|x| x.author_name == display_name)
            {
                pr.edu_verified = post.author_edu_verified;
                pr.endorsed = post.author_endorsed;
                if post.author_edu_verified {
                    pr.edu_university = post.author_university.clone();
                } else if post.author_endorsed {
                    pr.endorsed_university = post.author_university.clone();
                } else {
                    pr.self_university = post.author_university.clone();
                }
            } else if let Some(pool) = self
                .community
                .pools
                .iter()
                .find(|x| x.owner_name == display_name)
            {
                pr.edu_verified = pool.owner_edu_verified;
                if pool.owner_edu_verified {
                    pr.edu_university = pool.university.clone();
                } else {
                    pr.self_university = pool.university.clone();
                }
                pr.self_department = pool.department.clone();
            }
            pr
        };

        let acting_as_visitor = !is_self || self.community.profile_preview_mode;

        egui::ScrollArea::vertical()
            .id_salt("community_profile_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    if is_self && self.community.profile_preview_mode {
                        egui::Frame::NONE
                            .fill(p.primary_tint)
                            .stroke(egui::Stroke::new(1.0_f32, p.primary))
                            .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                            .inner_margin(egui::Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                crate::theme::row_centered(ui, 26.0, |ui| {
                                    ui.label(
                                        egui::RichText::new("访客视角预览模式 · 以下为他人查看你主页时的实际布局（含当前未保存草稿）")
                                            .size(TEXT_SM)
                                            .color(p.ink),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if primary_button(ui, p, "返回编辑").clicked() {
                                                self.community.profile_preview_mode = false;
                                                self.community.profile_tab = ProfileTab::Edit;
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(10.0);
                    }

                    // GitHub-inspired Academic Profile Banner Card
                    egui::Frame::NONE
                        .fill(p.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                        .inner_margin(egui::Margin::symmetric(20, 18))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                crate::theme::row_centered(ui, 52.0, |ui| {
                                    let (av, _) = ui.allocate_exact_size(
                                        egui::vec2(48.0, 48.0),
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
                                            23.0,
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
                                            egui::FontId::proportional(19.0),
                                            egui::Color32::WHITE,
                                        );
                                    }
                                    ui.add_space(8.0);
                                    let info_w = (ui.available_width() - 280.0).max(200.0);
                                    ui.allocate_ui(egui::vec2(info_w, 52.0), |ui| {
                                        ui.vertical(|ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&display_name)
                                                        .size(19.0)
                                                        .strong()
                                                        .color(p.ink),
                                                );
                                                if view_profile.edu_verified {
                                                    crate::theme::status_pill(
                                                        ui,
                                                        &format!(
                                                            "edu.cn 已认证 · {}",
                                                            view_profile.edu_university
                                                        ),
                                                        p.success,
                                                        p.success_tint,
                                                        p.success,
                                                    );
                                                } else if view_profile.endorsed {
                                                    crate::theme::status_pill(
                                                        ui,
                                                        &format!(
                                                            "校友认证 · {}",
                                                            view_profile.endorsed_university
                                                        ),
                                                        p.accent_teal,
                                                        p.accent_teal_tint,
                                                        p.accent_teal,
                                                    );
                                                } else if !view_profile.self_university.is_empty() {
                                                    crate::theme::status_pill(
                                                        ui,
                                                        &format!(
                                                            "{} · 未认证",
                                                            view_profile.self_university
                                                        ),
                                                        p.muted,
                                                        p.surface_card,
                                                        p.hairline,
                                                    );
                                                }
                                            });
                                            let sub: Vec<&str> = [
                                                view_profile.self_department.as_str(),
                                                view_profile.self_campus.as_str(),
                                                view_profile.academic_role.as_str(),
                                                view_profile.lab_name.as_str(),
                                                view_profile.location.as_str(),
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
                                        });
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if !acting_as_visitor {
                                                if secondary_button(ui, p, "高校认证").clicked() {
                                                    self.community.settings_tab =
                                                        CommunitySettingsTab::Verification;
                                                    self.community.show_settings_modal = true;
                                                }
                                                if secondary_button(ui, p, "编辑资料与主页")
                                                    .clicked()
                                                {
                                                    self.community.nickname_draft =
                                                        self.identity.user_name.clone();
                                                    self.community.sync_profile_drafts_from_loaded();
                                                    self.community.profile_tab = ProfileTab::Edit;
                                                }
                                                if compact_button(ui, p, "预览主页").clicked() {
                                                    self.community.nickname_draft =
                                                        self.identity.user_name.clone();
                                                    self.community.sync_profile_drafts_from_loaded();
                                                    self.community.profile_preview_mode = true;
                                                    self.community.profile_tab =
                                                        ProfileTab::Overview;
                                                }
                                            } else if !is_self {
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
                                                    self.community.profile_tab =
                                                        ProfileTab::Overview;
                                                }
                                            }
                                        },
                                    );
                                });

                                if !view_profile.bio.is_empty() {
                                    ui.add_space(8.0);
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&view_profile.bio)
                                                .size(TEXT_SM)
                                                .color(p.body),
                                        )
                                        .wrap(),
                                    );
                                }

                                // Research interests & external GitHub/Scholar/ORCID/Website/Email links
                                let has_interests = !view_profile.research_interests.is_empty();
                                let links: Vec<(&str, &str)> = [
                                    ("主页", view_profile.website_url.as_str()),
                                    ("GitHub", view_profile.github_url.as_str()),
                                    ("Scholar", view_profile.scholar_url.as_str()),
                                    ("ORCID", view_profile.orcid.as_str()),
                                    ("邮箱", view_profile.public_email.as_str()),
                                ]
                                .into_iter()
                                .filter(|(_, v)| !v.trim().is_empty())
                                .collect();

                                if has_interests || !links.is_empty() {
                                    ui.add_space(8.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if has_interests {
                                            for kw in view_profile
                                                .research_interests
                                                .split([',', '，', ';', '；'])
                                                .map(str::trim)
                                                .filter(|s| !s.is_empty())
                                                .take(6)
                                            {
                                                crate::theme::status_pill(
                                                    ui,
                                                    kw,
                                                    p.primary,
                                                    p.primary_tint,
                                                    p.primary_tint,
                                                );
                                            }
                                        }
                                        for (label, url) in links {
                                            if compact_button(ui, p, label)
                                                .on_hover_text(url)
                                                .clicked()
                                            {
                                                open_external_url(url);
                                            }
                                        }
                                    });
                                }

                                ui.add_space(10.0);
                                let pool_count = self
                                    .community
                                    .pools
                                    .iter()
                                    .filter(|x| x.owner_name == display_name)
                                    .count();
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
                                        egui::RichText::new(format!("{pool_count} 公开文库"))
                                            .size(TEXT_SM)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    ui.add_space(14.0);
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
                                    if !acting_as_visitor {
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

                    // Profile Navigation Tabs (GitHub Overview / Pools / Blog + self tabs)
                    crate::theme::row_centered(ui, 28.0, |ui| {
                        let tabs: Vec<(ProfileTab, &str)> = if !acting_as_visitor {
                            vec![
                                (ProfileTab::Overview, "主页概览"),
                                (ProfileTab::Pools, "公开文库"),
                                (ProfileTab::Posts, "发布的博客"),
                                (ProfileTab::Bookmarks, "收藏"),
                                (ProfileTab::Comments, "留言记录"),
                                (ProfileTab::Edit, "资料与主页编辑"),
                            ]
                        } else {
                            vec![
                                (ProfileTab::Overview, "主页概览"),
                                (ProfileTab::Pools, "Ta 的公开文库"),
                                (ProfileTab::Posts, "Ta 发布的博客"),
                            ]
                        };
                        for (pt, lbl) in tabs {
                            if ui
                                .selectable_label(self.community.profile_tab == pt, lbl)
                                .clicked()
                            {
                                if pt == ProfileTab::Edit {
                                    self.community.nickname_draft = self.identity.user_name.clone();
                                    self.community.sync_profile_drafts_from_loaded();
                                }
                                self.community.profile_tab = pt;
                            }
                        }
                    });
                    ui.separator();
                    ui.add_space(10.0);

                    match self.community.profile_tab {
                        ProfileTab::Overview => {
                            // 1. GitHub-style Profile README (Markdown)
                            egui::Frame::NONE
                                .fill(p.surface_input)
                                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                                .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                                .inner_margin(egui::Margin::symmetric(18, 14))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.vertical(|ui| {
                                        crate::theme::row_centered(ui, 22.0, |ui| {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{display_name} / README.md"
                                                ))
                                                .monospace()
                                                .size(TEXT_XS)
                                                .color(p.muted),
                                            );
                                            if !acting_as_visitor {
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if compact_button(ui, p, "编辑 README")
                                                            .clicked()
                                                        {
                                                            self.community.nickname_draft =
                                                                self.identity.user_name.clone();
                                                            self.community
                                                                .sync_profile_drafts_from_loaded();
                                                            self.community.profile_tab =
                                                                ProfileTab::Edit;
                                                        }
                                                    },
                                                );
                                            }
                                        });
                                        ui.add_space(6.0);
                                        ui.separator();
                                        ui.add_space(8.0);
                                        if view_profile.profile_readme.trim().is_empty() {
                                            ui.weak(if is_self {
                                                "还没有编写个人主页 README.md，点击右上角「编辑 README」向同行介绍你的研究方向、代表工作与合作意向。"
                                            } else {
                                                "该用户尚未填写个人主页 README。"
                                            });
                                        } else {
                                            crate::theme::render_markdown_notes(
                                                ui,
                                                p,
                                                &view_profile.profile_readme,
                                            );
                                        }
                                    });
                                });

                            ui.add_space(14.0);

                            // 2. Pinned / Featured Public Pools (2-column GitHub repository cards)
                            ui.label(
                                egui::RichText::new("公开文库池")
                                    .size(TEXT_MD)
                                    .strong()
                                    .color(p.ink),
                            );
                            ui.add_space(6.0);
                            self.profile_pools_grid(ui, p, &display_name, 4);

                            ui.add_space(14.0);

                            // 3. Recent Published Blogs
                            ui.label(
                                egui::RichText::new("近期博客")
                                    .size(TEXT_MD)
                                    .strong()
                                    .color(p.ink),
                            );
                            ui.add_space(6.0);
                            self.profile_posts_list(ui, p, &display_name, Some(4));
                        }
                        ProfileTab::Pools => {
                            self.profile_pools_grid(ui, p, &display_name, 50);
                        }
                        ProfileTab::Posts => {
                            self.profile_posts_list(ui, p, &display_name, None);
                        }
                        ProfileTab::Bookmarks => self.community_bookmarks_list(ui, p),
                        ProfileTab::Comments => self.community_my_comments_list(ui, p),
                        ProfileTab::Edit => {
                            self.community_profile_edit_form(ui, p);
                        }
                    }
                    let _ = is_zh;
                });
            });
    }

    fn profile_pools_grid(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        owner_name: &str,
        limit: usize,
    ) {
        let pools: Vec<_> = self
            .community
            .pools
            .iter()
            .filter(|x| x.owner_name == owner_name)
            .take(limit)
            .cloned()
            .collect();
        if pools.is_empty() {
            ui.weak("暂无公开文库池");
            return;
        }
        let cols = if ui.available_width() >= 560.0 { 2 } else { 1 };
        let gap = 10.0;
        let card_w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).max(200.0);
        for chunk in pools.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for pool in chunk {
                    let resp = ui
                        .scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                            egui::Frame::NONE
                                .fill(p.surface_input)
                                .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                                .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                .inner_margin(egui::Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.set_width((card_w - 28.0).max(160.0));
                                    ui.set_min_height(64.0);
                                    ui.vertical(|ui| {
                                        crate::theme::row_centered(ui, 22.0, |ui| {
                                            let (ir, _) = ui.allocate_exact_size(
                                                egui::vec2(15.0, 15.0),
                                                egui::Sense::hover(),
                                            );
                                            paint_icon(ui.painter(), ir, Icon::Folder, p.primary);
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
                                        if !pool.description.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(&pool.description)
                                                        .size(TEXT_XS)
                                                        .color(p.muted),
                                                )
                                                .truncate(),
                                            );
                                        }
                                        ui.add_space(4.0);
                                        crate::theme::row_centered(ui, 20.0, |ui| {
                                            if pool.visibility == "campus_verified" {
                                                crate::theme::status_pill(
                                                    ui,
                                                    "校内私密",
                                                    p.warning,
                                                    p.warning_tint,
                                                    p.warning_tint,
                                                );
                                            } else {
                                                crate::theme::status_pill(
                                                    ui,
                                                    "公开",
                                                    p.primary,
                                                    p.primary_tint,
                                                    p.primary_tint,
                                                );
                                            }
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} 篇",
                                                    pool.paper_count
                                                ))
                                                .size(TEXT_XS)
                                                .color(p.muted),
                                            );
                                            if !pool.university.is_empty() {
                                                ui.label(
                                                    egui::RichText::new(&pool.university)
                                                        .size(TEXT_XS)
                                                        .color(if pool.owner_edu_verified {
                                                            p.primary
                                                        } else {
                                                            p.muted_soft
                                                        }),
                                                );
                                            }
                                        });
                                    });
                                });
                        })
                        .response;
                    if resp.clicked() {
                        let uid = self.identity.user_id.clone();
                        self.community.profile_preview_mode = false;
                        self.community.tab = CommunityTab::Pools;
                        self.community.selected_pool_id = Some(pool.id.clone());
                        self.community.expanded_pool_ids.insert(pool.id.clone());
                        self.community.load_pool_folders(&pool.id);
                        self.community.load_pool_papers(&pool.id);
                        self.community.load_pool_comments(&pool.id, &uid);
                    }
                }
            });
            ui.add_space(8.0);
        }
    }

    fn profile_posts_list(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        author_name: &str,
        limit: Option<usize>,
    ) {
        let mut posts: Vec<_> = self
            .community
            .posts
            .iter()
            .filter(|x| x.author_name == author_name && x.visibility != "draft")
            .cloned()
            .collect();
        if let Some(n) = limit {
            posts.truncate(n);
        }
        if posts.is_empty() {
            ui.weak("暂无发布博客");
            return;
        }
        for post in posts {
            let resp = ui
                .scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                    egui::Frame::NONE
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
                                    egui::RichText::new(format!(
                                        "{} · {} 赞 · {} 评论",
                                        format_short_time(&post.created_at),
                                        post.likes_count,
                                        post.comment_count
                                    ))
                                    .size(10.5)
                                    .color(p.muted_soft),
                                );
                            });
                        });
                })
                .response;
            if resp.clicked() {
                let uid = self.identity.user_id.clone();
                self.community.profile_preview_mode = false;
                self.community.tab = CommunityTab::Blog;
                self.community.blog_sub_tab = BlogSubTab::Plaza;
                self.community.selected_post_id = Some(post.id.clone());
                self.community.load_post_comments(&post.id, &uid);
            }
            ui.add_space(6.0);
        }
    }

    fn community_profile_edit_form(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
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
                            egui::RichText::new("基本与学术资料")
                                .size(TEXT_MD)
                                .strong()
                                .color(p.ink),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if primary_button(ui, p, "保存全部资料").clicked() {
                                let nick = self.community.nickname_draft.trim().to_owned();
                                if !nick.is_empty() {
                                    self.identity.user_name = nick.clone();
                                    self.set_pref("user_name", &nick);
                                }
                                let uid = self.identity.user_id.clone();
                                self.community.save_self_affiliation(&uid);
                            }
                            if secondary_button(ui, p, "访客视角预览主页").clicked() {
                                self.community.profile_preview_mode = true;
                                self.community.profile_tab = ProfileTab::Overview;
                            }
                        });
                    });
                    ui.add_space(10.0);
                    let c = &mut self.community;
                    ui.columns(2, |cols| {
                        profile_field(&mut cols[0], "显示昵称", &mut c.nickname_draft);
                        cols[0].add_space(6.0);
                        profile_field(&mut cols[0], "学院 / 院系", &mut c.self_dept_draft);
                        cols[0].add_space(6.0);
                        profile_field(&mut cols[0], "校区（选填）", &mut c.self_campus_draft);
                        cols[0].add_space(6.0);
                        profile_field(&mut cols[0], "身份 / 职称", &mut c.academic_role_draft);
                        cols[0].add_space(6.0);
                        profile_field(&mut cols[0], "实验室/课题组", &mut c.lab_name_draft);
                        cols[0].add_space(6.0);
                        profile_field(&mut cols[0], "所在城市", &mut c.location_draft);

                        profile_field(&mut cols[1], "研究方向", &mut c.interests_draft);
                        cols[1].add_space(6.0);
                        profile_field(&mut cols[1], "一句话简介", &mut c.bio_draft);
                        cols[1].add_space(6.0);
                        profile_field(&mut cols[1], "个人网站", &mut c.website_url_draft);
                        cols[1].add_space(6.0);
                        profile_field(&mut cols[1], "GitHub", &mut c.github_url_draft);
                        cols[1].add_space(6.0);
                        profile_field(&mut cols[1], "Google Scholar", &mut c.scholar_url_draft);
                        cols[1].add_space(6.0);
                        profile_field(&mut cols[1], "ORCID / 邮箱", &mut c.public_email_draft);
                    });

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(10.0);
                    crate::theme::row_centered(ui, 26.0, |ui| {
                        ui.label(
                            egui::RichText::new("个人主页介绍（GitHub 风格 README.md · 支持 Markdown）")
                                .size(TEXT_MD)
                                .strong()
                                .color(p.ink),
                        );
                    });
                    ui.add_space(6.0);
                    let half_w = ((ui.available_width() - 16.0) * 0.5).max(200.0);
                    let editor_h = 220.0;
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui(egui::vec2(half_w, editor_h), |ui| {
                            ui.vertical(|ui| {
                                ui.add_sized(
                                    egui::vec2(half_w, editor_h),
                                    egui::TextEdit::multiline(
                                        &mut self.community.profile_readme_draft,
                                    ),
                                );
                            });
                        });
                        let (div, _) =
                            ui.allocate_exact_size(egui::vec2(1.0, editor_h), egui::Sense::hover());
                        ui.painter().line_segment(
                            [div.center_top(), div.center_bottom()],
                            egui::Stroke::new(1.0_f32, p.hairline_soft),
                        );
                        ui.add_space(8.0);
                        ui.allocate_ui(egui::vec2(half_w, editor_h), |ui| {
                            egui::Frame::NONE
                                .fill(p.canvas)
                                .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                                .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                .inner_margin(egui::Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    egui::ScrollArea::vertical()
                                        .id_salt("profile_readme_live_preview")
                                        .max_height(editor_h - 20.0)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                                if self
                                                    .community
                                                    .profile_readme_draft
                                                    .trim()
                                                    .is_empty()
                                                {
                                                    ui.weak("右侧实时预览个人主页 Markdown 排版效果");
                                                } else {
                                                    crate::theme::render_markdown_notes(
                                                        ui,
                                                        p,
                                                        &self.community.profile_readme_draft,
                                                    );
                                                }
                                            });
                                        });
                                });
                        });
                    });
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
            let resp = ui
                .scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                    egui::Frame::NONE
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
                        });
                })
                .response;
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
            let resp = ui
                .scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                    egui::Frame::NONE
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
                                                egui::RichText::new(format_short_time(
                                                    &entry.created_at,
                                                ))
                                                .size(TEXT_XS)
                                                .color(p.muted_soft),
                                            );
                                        },
                                    );
                                });
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(&entry.content).color(p.body));
                            });
                        });
                })
                .response;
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
                        let resp = ui
                            .scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                                egui::Frame::NONE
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
                                    });
                            })
                            .response;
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
