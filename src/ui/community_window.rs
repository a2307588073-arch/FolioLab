//! Standalone OS window (`egui::ViewportId`) for FolioLab's Public Library Pools,
//! Academic Blog & Comments, and Three-Channel University Verification Center.
//! Designed with restrained editorial typography, clear surface hierarchy, and zero clutter.

use super::*;
use crate::collab::community_proto::{BlogPost, PublicPool};
use crate::community::{CommunityTab, PoolFilter};

impl PaperApp {
    pub(super) fn draw_community_window(
        &mut self,
        ctx: &egui::Context,
        p: &ThemePalette,
        is_zh: bool,
    ) {
        if !self.community.open {
            return;
        }
        let vp_id = egui::ViewportId::from_hash_of("foliolab_public_community_window");
        let title = if is_zh {
            "FolioLab · 公开文库与学术社区"
        } else {
            "FolioLab · Public Library & Academic Blog"
        };
        let builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([1140.0, 760.0])
            .with_min_inner_size([840.0, 560.0]);

        let dark = self.dark_mode;
        let accent = self.accent_preset;
        ctx.show_viewport_immediate(vp_id, builder, |child, _| {
            if child.input(|i| i.viewport().close_requested()) {
                self.community.open = false;
                return;
            }
            let cp = apply_theme_with_accent(child, dark, accent);
            let _ = p;

            // Left editorial navigation rail
            egui::SidePanel::left("community_rail")
                .resizable(false)
                .exact_width(232.0)
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(cp.sidebar)
                        .stroke(egui::Stroke::new(1.0_f32, cp.hairline_soft))
                        .inner_margin(egui::Margin::symmetric(16, 18)),
                )
                .show(child, |ui| {
                    ui.label(
                        egui::RichText::new(if is_zh {
                            "公开文库与社区"
                        } else {
                            "Public Community"
                        })
                        .size(17.0)
                        .strong()
                        .color(cp.ink),
                    );
                    ui.label(
                        egui::RichText::new(if is_zh {
                            "跨校文库池 · 学术博客 · 三通道认证"
                        } else {
                            "Pools · Blog · Verification"
                        })
                        .size(TEXT_XS)
                        .color(cp.muted),
                    );
                    ui.add_space(14.0);

                    // Identity & Verification summary card
                    egui::Frame::NONE
                        .fill(cp.canvas)
                        .stroke(egui::Stroke::new(1.0_f32, cp.hairline))
                        .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(&self.identity.user_name)
                                    .size(TEXT_BASE)
                                    .strong()
                                    .color(cp.ink),
                            );
                            let uni = self.community.profile.display_university().to_owned();
                            if !uni.is_empty() {
                                ui.label(
                                    egui::RichText::new(&uni)
                                        .size(TEXT_XS)
                                        .color(cp.muted),
                                );
                            }
                            ui.add_space(6.0);
                            if self.community.profile.edu_verified {
                                crate::theme::status_pill(
                                    ui,
                                    if is_zh {
                                        "edu.cn 已认证"
                                    } else {
                                        "edu.cn Verified"
                                    },
                                    cp.success,
                                    cp.success_tint,
                                    cp.success,
                                );
                            } else if self.community.profile.endorsed {
                                crate::theme::status_pill(
                                    ui,
                                    if is_zh {
                                        "校友背书已通过"
                                    } else {
                                        "Alumni Endorsed"
                                    },
                                    cp.accent_teal,
                                    cp.accent_teal_tint,
                                    cp.accent_teal,
                                );
                            } else {
                                crate::theme::status_pill(
                                    ui,
                                    if is_zh {
                                        "自由访问（未认证）"
                                    } else {
                                        "Unverified"
                                    },
                                    cp.muted,
                                    cp.surface_card,
                                    cp.hairline,
                                );
                            }
                        });

                    ui.add_space(16.0);

                    let nav_items = [
                        (
                            CommunityTab::Pools,
                            Icon::Globe,
                            if is_zh { "公开文库池" } else { "Public Pools" },
                            Some(self.community.pools.len()),
                        ),
                        (
                            CommunityTab::Blog,
                            Icon::MessageSquare,
                            if is_zh {
                                "学术博客与留言"
                            } else {
                                "Blog & Comments"
                            },
                            Some(self.community.posts.len()),
                        ),
                        (
                            CommunityTab::Verification,
                            Icon::ShieldCheck,
                            if is_zh {
                                "高校认证中心"
                            } else {
                                "Verification"
                            },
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

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                        let status_text = if !self.cloud_auth_token.is_empty()
                            && !self.cloud_server_addr.trim().is_empty()
                        {
                            if is_zh {
                                "云端账号已就绪"
                            } else {
                                "Cloud account ready"
                            }
                        } else if is_zh {
                            "本地社区库 · 随时可测试"
                        } else {
                            "Local community preview"
                        };
                        ui.label(
                            egui::RichText::new(status_text)
                                .size(TEXT_XS)
                                .color(cp.muted_soft),
                        );
                    });
                });

            // Main content area
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(cp.canvas)
                        .inner_margin(egui::Margin::symmetric(26, 20)),
                )
                .show(child, |ui| {
                    if let Some((ok, msg)) = self.community.feedback.clone() {
                        let (fg, bg, stroke) = if ok {
                            (cp.success, cp.success_tint, cp.success)
                        } else {
                            (cp.error, cp.error_tint, cp.error)
                        };
                        egui::Frame::NONE
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0_f32, stroke))
                            .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&msg).size(TEXT_SM).color(fg));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("×").clicked() {
                                                self.community.feedback = None;
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(12.0);
                    }

                    match self.community.tab {
                        CommunityTab::Pools => self.community_pools_view(ui, &cp, is_zh),
                        CommunityTab::Blog => self.community_blog_view(ui, &cp, is_zh),
                        CommunityTab::Verification => {
                            self.community_verification_view(ui, &cp, is_zh)
                        }
                    }
                });
        });
    }

    fn community_pools_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette, is_zh: bool) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(if is_zh { "公开文库池" } else { "Public Library Pools" })
                        .size(TEXT_LG)
                        .strong()
                        .color(p.ink),
                );
                ui.label(
                    egui::RichText::new(if is_zh {
                        "全网跨校公开池自由加入；「仅本校已认证」校内私密池需通过通道 1（.edu.cn）认证。"
                    } else {
                        "Public pools are open to all; campus-verified pools require Channel 1 .edu.cn verification."
                    })
                    .size(TEXT_SM)
                    .color(p.muted),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(
                    ui,
                    p,
                    if is_zh { "+ 新建文库池" } else { "+ New Pool" },
                )
                .clicked()
                {
                    self.community.show_create_pool = !self.community.show_create_pool;
                }
            });
        });
        ui.add_space(12.0);

        if self.community.show_create_pool {
            egui::Frame::NONE
                .fill(p.sidebar)
                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                .inner_margin(egui::Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(if is_zh { "创建公开文库池" } else { "Create Library Pool" })
                            .size(TEXT_MD)
                            .strong()
                            .color(p.ink),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(if is_zh { "名称" } else { "Title" });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.new_pool_title)
                                .hint_text("例如：事件相机与脉冲神经网络精读池")
                                .desired_width(280.0),
                        );
                        ui.label(if is_zh { "学科方向" } else { "Discipline" });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.new_pool_discipline)
                                .hint_text("如 计算机视觉 / 芯片设计")
                                .desired_width(180.0),
                        );
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(if is_zh { "高校" } else { "University" });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.new_pool_uni)
                                .hint_text("选填（校内私密池自动绑定认证高校）")
                                .desired_width(220.0),
                        );
                        ui.label(if is_zh { "院系" } else { "Dept" });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.new_pool_dept)
                                .hint_text("选填")
                                .desired_width(180.0),
                        );
                    });
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.community.new_pool_desc)
                            .hint_text("一句话介绍这个文库池收录的文献主题与讨论方向…")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut self.community.new_pool_campus_only,
                            if is_zh {
                                "设为「仅本校已认证成员可见」校内私密池（需通道 1 .edu.cn 认证）"
                            } else {
                                "Campus-verified only (requires Channel 1 .edu.cn)"
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_button(ui, p, if is_zh { "取消" } else { "Cancel" })
                                .clicked()
                            {
                                self.community.show_create_pool = false;
                            }
                            if primary_button(ui, p, if is_zh { "确认创建" } else { "Create" })
                                .clicked()
                            {
                                let uid = self.identity.user_id.clone();
                                let uname = self.identity.user_name.clone();
                                self.community.create_pool(&uid, &uname);
                            }
                        });
                    });
                });
            ui.add_space(12.0);
        }

        // Filter bar
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.community.pool_search)
                    .hint_text(if is_zh {
                        "搜索文库池名称、高校、学科…"
                    } else {
                        "Search pools…"
                    })
                    .desired_width(260.0),
            );
            ui.add_space(8.0);
            for (flt, lbl) in [
                (PoolFilter::All, if is_zh { "全部" } else { "All" }),
                (
                    PoolFilter::PublicOnly,
                    if is_zh {
                        "全网跨校公开"
                    } else {
                        "Public"
                    },
                ),
                (
                    PoolFilter::CampusVerifiedOnly,
                    if is_zh {
                        "仅本校已认证"
                    } else {
                        "Campus Verified"
                    },
                ),
            ] {
                let active = self.community.pool_filter == flt;
                if ui.selectable_label(active, lbl).clicked() {
                    self.community.pool_filter = flt;
                }
            }
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

        let q = self.community.pool_search.trim().to_lowercase();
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
                q.is_empty()
                    || pool.title.to_lowercase().contains(&q)
                    || pool.university.to_lowercase().contains(&q)
                    || pool.discipline.to_lowercase().contains(&q)
                    || pool.description.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        let total_w = ui.available_width();
        let left_w = (total_w * 0.38).clamp(260.0, 360.0);
        let right_w = (total_w - left_w - 18.0).max(320.0);

        ui.horizontal_top(|ui| {
            // Left column: pool list
            ui.allocate_ui(egui::vec2(left_w, ui.available_height()), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("community_pools_list")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if filtered.is_empty() {
                            ui.add_space(32.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new(if is_zh {
                                        "还没有公开文库池"
                                    } else {
                                        "No pools yet"
                                    })
                                    .size(TEXT_MD)
                                    .color(p.ink),
                                );
                                ui.weak(if is_zh {
                                    "点击右上角「+ 新建文库池」创建第一个课题文库。"
                                } else {
                                    "Click + New Pool to create the first one."
                                });
                            });
                        }
                        for pool in &filtered {
                            let sel = self.community.selected_pool_id.as_deref() == Some(&pool.id);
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
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(&pool.title)
                                                .size(TEXT_BASE)
                                                .strong()
                                                .color(p.ink),
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if pool.visibility == "campus_verified" {
                                            crate::theme::status_pill(
                                                ui,
                                                if is_zh { "仅本校已认证" } else { "Campus Only" },
                                                p.warning,
                                                p.warning_tint,
                                                p.warning,
                                            );
                                        } else {
                                            crate::theme::status_pill(
                                                ui,
                                                if is_zh { "全网公开" } else { "Public" },
                                                p.primary,
                                                p.primary_tint,
                                                p.primary,
                                            );
                                        }
                                        if !pool.university.is_empty() {
                                            ui.label(
                                                egui::RichText::new(&pool.university)
                                                    .size(TEXT_XS)
                                                    .color(p.muted),
                                            );
                                        }
                                        ui.label(
                                            egui::RichText::new(format!("{} 篇", pool.paper_count))
                                                .size(TEXT_XS)
                                                .color(p.muted_soft),
                                        );
                                    });
                                })
                                .response
                                .interact(egui::Sense::click());
                            if resp.clicked() {
                                self.community.selected_pool_id = Some(pool.id.clone());
                                self.community.load_pool_papers(&pool.id);
                            }
                            ui.add_space(6.0);
                        }
                    });
            });

            ui.add_space(14.0);

            // Right column: selected pool details & papers
            ui.allocate_ui(egui::vec2(right_w, ui.available_height()), |ui| {
                let Some(pool) = self
                    .community
                    .selected_pool_id
                    .as_deref()
                    .and_then(|id| self.community.pools.iter().find(|x| x.id == id))
                    .cloned()
                else {
                    ui.add_space(64.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(if is_zh {
                                "从左侧选择一个文库池查看文献与讨论"
                            } else {
                                "Select a library pool from the left"
                            })
                            .size(TEXT_MD)
                            .color(p.muted),
                        );
                    });
                    return;
                };

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&pool.title)
                            .size(18.0)
                            .strong()
                            .color(p.ink),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_button(
                            ui,
                            p,
                            if is_zh { "去博客讨论" } else { "Discuss in Blog" },
                        )
                        .clicked()
                        {
                            self.community.tab = CommunityTab::Blog;
                            self.community.show_new_post = true;
                            self.community.new_post_pool_id = Some(pool.id.clone());
                        }
                    });
                });
                if !pool.description.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(&pool.description).color(p.body));
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!("创建者：{}", pool.owner_name))
                            .size(TEXT_XS)
                            .color(p.muted),
                    );
                    if !pool.university.is_empty() {
                        ui.label(
                            egui::RichText::new(format!("高校：{}", pool.university))
                                .size(TEXT_XS)
                                .color(p.muted),
                        );
                    }
                    if !pool.discipline.is_empty() {
                        ui.label(
                            egui::RichText::new(format!("方向：{}", pool.discipline))
                                .size(TEXT_XS)
                                .color(p.muted),
                        );
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);

                // Strict Channel 1 access gate for campus_verified pools
                if !self.community.can_access_pool(&pool) {
                    egui::Frame::NONE
                        .fill(p.warning_tint)
                        .stroke(egui::Stroke::new(1.0_f32, p.warning))
                        .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                        .inner_margin(egui::Margin::symmetric(18, 16))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("该校内私密池仅对本校已认证成员可见")
                                    .size(TEXT_MD)
                                    .strong()
                                    .color(p.ink),
                            );
                            ui.add_space(6.0);
                            ui.label(format!(
                                "此文库池归属「{}」，需完成通道 1（.edu.cn 教育邮箱自动认证）后方可浏览与投稿。",
                                pool.university
                            ));
                            ui.add_space(10.0);
                            if primary_button(ui, p, "前往通道 1 完成 .edu.cn 认证").clicked() {
                                self.community.tab = CommunityTab::Verification;
                            }
                        });
                    return;
                }

                // Contribute currently selected personal library paper
                if let Some(cur_paper) = self.selected.clone() {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("当前选中个人文献：{}", cur_paper.title))
                                .size(TEXT_SM)
                                .color(p.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if primary_button(ui, p, "分享此文献到当前池").clicked() {
                                let uid = self.identity.user_id.clone();
                                let uname = self.identity.user_name.clone();
                                self.community.contribute_paper_to_pool(
                                    &pool.id,
                                    &cur_paper,
                                    &uid,
                                    &uname,
                                );
                            }
                        });
                    });
                    ui.add_space(8.0);
                }

                egui::ScrollArea::vertical()
                    .id_salt(("pool_papers_scroll", &pool.id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.community.pool_papers.is_empty() {
                            ui.add_space(28.0);
                            ui.vertical_centered(|ui| {
                                ui.weak("当前文库池还没有文献，可在主窗口选中一篇文献后点击上方「分享此文献到当前池」。");
                            });
                        }
                        for paper in self.community.pool_papers.clone() {
                            egui::Frame::NONE
                                .fill(p.surface_input)
                                .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                                .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                .inner_margin(egui::Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        egui::RichText::new(&paper.title)
                                            .size(TEXT_BASE)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    ui.add_space(3.0);
                                    let meta = [
                                        paper.authors.as_str(),
                                        paper.year.as_str(),
                                        paper.journal.as_str(),
                                    ]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join("  |  ");
                                    if !meta.is_empty() {
                                        ui.label(
                                            egui::RichText::new(meta)
                                                .size(TEXT_XS)
                                                .color(p.muted),
                                        );
                                    }
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "由 {} 分享",
                                                paper.contributor_name
                                            ))
                                            .size(TEXT_XS)
                                            .color(p.muted_soft),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if compact_button(ui, p, "收入我的文库").clicked() {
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
                                                    match res {
                                                        Ok(_) => {
                                                            let _ = self.reload();
                                                            self.community.feedback = Some((
                                                                true,
                                                                format!(
                                                                    "已将「{}」导入你的个人文库（待读）。",
                                                                    paper.title
                                                                ),
                                                            ));
                                                        }
                                                        Err(e) => {
                                                            self.community.feedback =
                                                                Some((false, format!("导入失败：{e}")));
                                                        }
                                                    }
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    });
            });
        });
    }

    fn community_blog_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette, is_zh: bool) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(if is_zh {
                        "学术博客与留言板"
                    } else {
                        "Academic Blog & Discussions"
                    })
                    .size(TEXT_LG)
                    .strong()
                    .color(p.ink),
                );
                ui.label(
                    egui::RichText::new(if is_zh {
                        "分享论文精读笔记、复现心得与公开讨论，支持 Markdown 排版与楼层留言回复。"
                    } else {
                        "Share reading notes, reproduction logs, and threaded comments."
                    })
                    .size(TEXT_SM)
                    .color(p.muted),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(
                    ui,
                    p,
                    if is_zh { "+ 发布博客" } else { "+ New Post" },
                )
                .clicked()
                {
                    self.community.show_new_post = !self.community.show_new_post;
                }
            });
        });
        ui.add_space(12.0);

        if self.community.show_new_post {
            egui::Frame::NONE
                .fill(p.sidebar)
                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                .inner_margin(egui::Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(if is_zh { "撰写新学术博客" } else { "Write Blog Post" })
                            .size(TEXT_MD)
                            .strong()
                            .color(p.ink),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.new_post_title)
                                .hint_text("输入文章标题…")
                                .desired_width(360.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.community.new_post_tags)
                                .hint_text("标签（逗号分隔，如 SPAD, 论文精读）")
                                .desired_width(220.0),
                        );
                    });
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut self.community.new_post_body)
                            .hint_text("支持 Markdown（# 标题、**加粗**、- 列表、`代码`）…")
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_button(ui, p, if is_zh { "取消" } else { "Cancel" })
                                .clicked()
                            {
                                self.community.show_new_post = false;
                            }
                            if primary_button(ui, p, if is_zh { "立即发布" } else { "Publish" })
                                .clicked()
                            {
                                let uid = self.identity.user_id.clone();
                                let uname = self.identity.user_name.clone();
                                self.community.publish_post(&uid, &uname);
                            }
                        });
                    });
                });
            ui.add_space(12.0);
        }

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.community.blog_search)
                    .hint_text(if is_zh {
                        "搜索博客标题、标签、作者或高校…"
                    } else {
                        "Search posts…"
                    })
                    .desired_width(300.0),
            );
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

        let q = self.community.blog_search.trim().to_lowercase();
        let posts: Vec<BlogPost> = self
            .community
            .posts
            .iter()
            .filter(|post| {
                q.is_empty()
                    || post.title.to_lowercase().contains(&q)
                    || post.tags.to_lowercase().contains(&q)
                    || post.author_name.to_lowercase().contains(&q)
                    || post.author_university.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        let total_w = ui.available_width();
        let left_w = (total_w * 0.36).clamp(250.0, 340.0);
        let right_w = (total_w - left_w - 18.0).max(340.0);

        ui.horizontal_top(|ui| {
            // Left: article index
            ui.allocate_ui(egui::vec2(left_w, ui.available_height()), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("community_blog_list")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if posts.is_empty() {
                            ui.add_space(32.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new("暂无学术博客")
                                        .size(TEXT_MD)
                                        .color(p.ink),
                                );
                                ui.weak("点击右上角「+ 发布博客」写下第一篇精读笔记或讨论帖。");
                            });
                        }
                        for post in &posts {
                            let sel = self.community.selected_post_id.as_deref() == Some(&post.id);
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
                                    ui.label(
                                        egui::RichText::new(&post.title)
                                            .size(TEXT_BASE)
                                            .strong()
                                            .color(p.ink),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            egui::RichText::new(&post.author_name)
                                                .size(TEXT_XS)
                                                .color(p.muted),
                                        );
                                        if post.author_edu_verified {
                                            crate::theme::status_pill(
                                                ui,
                                                "已认证",
                                                p.success,
                                                p.success_tint,
                                                p.success,
                                            );
                                        } else if post.author_endorsed {
                                            crate::theme::status_pill(
                                                ui,
                                                "校友背书",
                                                p.accent_teal,
                                                p.accent_teal_tint,
                                                p.accent_teal,
                                            );
                                        }
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "赞 {}  留言 {}",
                                                post.likes_count, post.comment_count
                                            ))
                                            .size(TEXT_XS)
                                            .color(p.muted_soft),
                                        );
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

            ui.add_space(14.0);

            // Right: full blog reader + threaded comments
            ui.allocate_ui(egui::vec2(right_w, ui.available_height()), |ui| {
                let Some(post) = self
                    .community
                    .selected_post_id
                    .as_deref()
                    .and_then(|id| self.community.posts.iter().find(|x| x.id == id))
                    .cloned()
                else {
                    ui.add_space(64.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("从左侧选择一篇文章阅读与留言")
                                .size(TEXT_MD)
                                .color(p.muted),
                        );
                    });
                    return;
                };

                egui::ScrollArea::vertical()
                    .id_salt(("blog_reader_scroll", &post.id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&post.title)
                                .size(20.0)
                                .strong()
                                .color(p.ink),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(&post.author_name)
                                    .size(TEXT_SM)
                                    .strong()
                                    .color(p.body),
                            );
                            if !post.author_university.is_empty() {
                                ui.label(
                                    egui::RichText::new(&post.author_university)
                                        .size(TEXT_XS)
                                        .color(p.muted),
                                );
                            }
                            if post.author_edu_verified {
                                crate::theme::status_pill(
                                    ui,
                                    "edu.cn 已认证",
                                    p.success,
                                    p.success_tint,
                                    p.success,
                                );
                            } else if post.author_endorsed {
                                crate::theme::status_pill(
                                    ui,
                                    "校友背书",
                                    p.accent_teal,
                                    p.accent_teal_tint,
                                    p.accent_teal,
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
                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(12.0);

                        crate::theme::render_markdown_notes(ui, p, &post.content_md);

                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            let like_lbl = if post.liked_by_me {
                                format!("已点赞 ({})", post.likes_count)
                            } else {
                                format!("点赞 ({})", post.likes_count)
                            };
                            if secondary_button(ui, p, &like_lbl).clicked() {
                                let uid = self.identity.user_id.clone();
                                self.community.toggle_like(&post.id, &uid);
                            }
                            ui.label(
                                egui::RichText::new(format!("{} 条留言", self.community.comments.len()))
                                    .size(TEXT_SM)
                                    .color(p.muted),
                            );
                        });

                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(10.0);

                        ui.label(
                            egui::RichText::new("留言讨论")
                                .size(TEXT_MD)
                                .strong()
                                .color(p.ink),
                        );
                        ui.add_space(8.0);

                        for c in self.community.comments.clone() {
                            let is_reply = c.parent_comment_id.is_some();
                            ui.horizontal(|ui| {
                                if is_reply {
                                    ui.add_space(22.0);
                                }
                                egui::Frame::NONE
                                    .fill(p.surface_input)
                                    .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                                    .corner_radius(egui::CornerRadius::same(RADIUS_MD))
                                    .inner_margin(egui::Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                egui::RichText::new(&c.author_name)
                                                    .size(TEXT_SM)
                                                    .strong()
                                                    .color(p.ink),
                                            );
                                            if !c.author_university.is_empty() {
                                                ui.label(
                                                    egui::RichText::new(&c.author_university)
                                                        .size(TEXT_XS)
                                                        .color(p.muted),
                                                );
                                            }
                                            if c.author_edu_verified {
                                                crate::theme::status_pill(
                                                    ui,
                                                    "已认证",
                                                    p.success,
                                                    p.success_tint,
                                                    p.success,
                                                );
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui.small_button("回复").clicked() {
                                                        self.community.reply_to_comment_id =
                                                            Some(c.id.clone());
                                                    }
                                                },
                                            );
                                        });
                                        ui.add_space(4.0);
                                        ui.label(egui::RichText::new(&c.content).color(p.body));
                                    });
                            });
                            ui.add_space(6.0);
                        }

                        ui.add_space(8.0);
                        if self.community.reply_to_comment_id.is_some() {
                            ui.horizontal(|ui| {
                                ui.colored_label(p.primary, "正在回复指定留言");
                                if ui.small_button("取消回复").clicked() {
                                    self.community.reply_to_comment_id = None;
                                }
                            });
                        }
                        ui.add(
                            egui::TextEdit::multiline(&mut self.community.new_comment_draft)
                                .hint_text("写下你的学术讨论、问题或复现反馈…")
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if primary_button(ui, p, "发表留言").clicked() {
                                let uid = self.identity.user_id.clone();
                                let uname = self.identity.user_name.clone();
                                self.community.post_comment(&post.id, &uid, &uname);
                            }
                        });
                    });
            });
        });
    }

    fn community_verification_view(&mut self, ui: &mut egui::Ui, p: &ThemePalette, is_zh: bool) {
        ui.label(
            egui::RichText::new(if is_zh {
                "三通道高校分级认证中心"
            } else {
                "Three-Channel Academic Verification"
            })
            .size(TEXT_LG)
            .strong()
            .color(p.ink),
        );
        ui.label(
            egui::RichText::new(
                "零隐私证件上传、无学信网爬虫：仅「仅本校已认证成员可见」的校内私密池要求通道 1（.edu.cn）认证。",
            )
            .size(TEXT_SM)
            .color(p.muted),
        );
        ui.add_space(14.0);

        egui::ScrollArea::vertical()
            .id_salt("community_verification_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Channel 1: .edu.cn education email
                egui::Frame::NONE
                    .fill(p.sidebar)
                    .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                    .inner_margin(egui::Margin::symmetric(18, 16))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("通道 1 · .edu.cn 教育邮箱自动认证（秒过）")
                                    .size(TEXT_MD)
                                    .strong()
                                    .color(p.ink),
                            );
                            if self.community.profile.edu_verified {
                                crate::theme::status_pill(
                                    ui,
                                    &format!("已认证 · {}", self.community.profile.edu_university),
                                    p.success,
                                    p.success_tint,
                                    p.success,
                                );
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "输入国内高校 .edu.cn（或中科院 ucas.ac.cn）邮箱收取 6 位数字验证码（10 分钟过期），自动匹配高校并点亮「已认证」徽章，解锁本校私密文库池。",
                            )
                            .size(TEXT_SM)
                            .color(p.muted),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.edu_email_draft)
                                    .hint_text("例如：zhangsan@mails.tsinghua.edu.cn")
                                    .desired_width(300.0),
                            );
                            if secondary_button(ui, p, "发送 6 位验证码").clicked() {
                                self.community.send_edu_code();
                            }
                        });
                        if !self.community.edu_sent_hint.is_empty() {
                            ui.add_space(4.0);
                            ui.colored_label(p.primary, &self.community.edu_sent_hint);
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.edu_code_draft)
                                    .hint_text("输入 6 位数字验证码")
                                    .char_limit(6)
                                    .desired_width(180.0),
                            );
                            if primary_button(ui, p, "验证并绑定高校").clicked() {
                                let uid = self.identity.user_id.clone();
                                self.community.verify_edu_code(&uid);
                            }
                        });
                    });

                ui.add_space(14.0);

                // Channel 2: Alumni / Lab Endorsement Code
                egui::Frame::NONE
                    .fill(p.sidebar)
                    .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                    .inner_margin(egui::Margin::symmetric(18, 16))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("通道 2 · 同校/实验室成员「校友背书邀请码」")
                                    .size(TEXT_MD)
                                    .strong()
                                    .color(p.ink),
                            );
                            if self.community.profile.endorsed {
                                crate::theme::status_pill(
                                    ui,
                                    &format!(
                                        "已背书 · {} {}",
                                        self.community.profile.endorsed_university,
                                        self.community.profile.endorsed_lab
                                    ),
                                    p.accent_teal,
                                    p.accent_teal_tint,
                                    p.accent_teal,
                                );
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "覆盖没开通学校邮箱的在校生与已毕业校友：无需学校邮箱或证件，凭已认证同门/管理员签发的邀请码即可获得高校与实验室归属。",
                            )
                            .size(TEXT_SM)
                            .color(p.muted),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.endorse_redeem_draft)
                                    .hint_text("输入同门分享的邀请码，如 FL-A1B2-C3D4")
                                    .desired_width(260.0),
                            );
                            if primary_button(ui, p, "兑换背书邀请码").clicked() {
                                let uid = self.identity.user_id.clone();
                                self.community.redeem_endorse_code(&uid);
                            }
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("签发本校/本实验室背书邀请码（需已完成通道 1 认证）")
                                .size(TEXT_SM)
                                .strong()
                                .color(p.body),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.endorse_lab_draft)
                                    .hint_text("实验室/课题组名称（如 智能视觉实验室）")
                                    .desired_width(240.0),
                            );
                            ui.label("可用次数");
                            ui.add(
                                egui::DragValue::new(&mut self.community.endorse_max_uses_draft)
                                    .range(1..=100),
                            );
                            if primary_button_state(
                                ui,
                                p,
                                "生成邀请码",
                                self.community.profile.edu_verified,
                                Some("需先完成通道 1 .edu.cn 邮箱认证"),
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
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(&rec.code)
                                            .monospace()
                                            .strong()
                                            .color(p.primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} {} · 已用 {}/{}",
                                            rec.university, rec.lab_name, rec.used_count, rec.max_uses
                                        ))
                                        .size(TEXT_XS)
                                        .color(p.muted),
                                    );
                                    if ui.small_button("复制").clicked() {
                                        ui.ctx().copy_text(rec.code.clone());
                                        self.community.feedback =
                                            Some((true, format!("已复制邀请码 {}", rec.code)));
                                    }
                                });
                            }
                        }
                    });

                ui.add_space(14.0);

                // Channel 3: Free self-declared affiliation
                egui::Frame::NONE
                    .fill(p.sidebar)
                    .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(egui::CornerRadius::same(RADIUS_LG))
                    .inner_margin(egui::Margin::symmetric(18, 16))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            egui::RichText::new("通道 3 · 自由注册与高校/院系标签（零门槛）")
                                .size(TEXT_MD)
                                .strong()
                                .color(p.ink),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "无需认证即可自选高校与院系标签，自由搜索、加入所有「全网跨校公开」文库池，并在学术博客中发帖留言。",
                            )
                            .size(TEXT_SM)
                            .color(p.muted),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label("高校");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.self_uni_draft)
                                    .hint_text("例如：浙江大学")
                                    .desired_width(200.0),
                            );
                            ui.label("院系");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.community.self_dept_draft)
                                    .hint_text("例如：信息与电子工程学院")
                                    .desired_width(220.0),
                            );
                            if secondary_button(ui, p, "保存标签").clicked() {
                                let uid = self.identity.user_id.clone();
                                self.community.save_self_affiliation(&uid);
                            }
                        });
                    });
            });
    }
}
