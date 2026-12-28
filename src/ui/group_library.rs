use super::*;
use crate::app::lan::{Dialog, Download};
use crate::collab::protocol::SyncPayload;
use crate::models::{now, GroupFolder, GroupPaper};

struct DragPaper(GroupPaper);

pub(super) fn folder_label(folders: &[GroupFolder], id: Option<&str>) -> String {
    let mut path = Vec::new();
    let mut current = id;
    for _ in 0..32 {
        let Some(item) = folders.iter().find(|f| Some(f.id.as_str()) == current) else {
            break;
        };
        path.push(item.name.as_str());
        current = item.parent_id.as_deref();
    }
    path.reverse();
    if path.is_empty() {
        "根目录".into()
    } else {
        path.join(" / ")
    }
}

fn shortened(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        format!(
            "{}…",
            text.chars().take(max.saturating_sub(1)).collect::<String>()
        )
    } else {
        text.to_owned()
    }
}

impl PaperApp {
    pub(super) fn group_sidebar(&mut self, ui: &mut egui::Ui, p: &ThemePalette, zh: bool) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.scope(|ui| {
                    let v = ui.visuals_mut();
                    v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                    v.widgets.inactive.bg_fill = egui::Color32::TRANSPARENT;
                    v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
                    ui.menu_button(
                        egui::RichText::new("+").size(14.0).strong().color(p.muted),
                        |ui| {
                            if ui.button(if zh { "创建群组" } else { "Create group" }).clicked() {
                                self.lan.health_feedback = None;
                                self.lan.dialog = Some(Dialog::Create {
                                    name: String::new(),
                                    use_cloud: true,
                                    server_addr: self.cloud_server_addr.clone(),
                                    server_key: String::new(),
                                });
                                ui.close_menu();
                            }
                            if ui.button(if zh { "加入群组" } else { "Join group" }).clicked() {
                                self.lan.join_dialog(None, &self.cloud_server_addr);
                                ui.close_menu();
                            }
                        },
                    )
                    .response
                    .on_hover_text(if zh {
                        "创建或加入云端/局域网共读群组"
                    } else {
                        "Create or join a cloud or LAN reading group"
                    });
                });
                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 22.0),
                    egui::Sense::click(),
                );
                if ui.is_rect_visible(rect) {
                    let cx = rect.left() + 5.0;
                    let cy = rect.center().y;
                    let stroke = egui::Stroke::new(
                        1.3_f32,
                        if resp.hovered() { p.ink } else { p.muted_soft },
                    );
                    if self.sidebar_groups_open {
                        ui.painter().line_segment(
                            [egui::pos2(cx - 3.0, cy - 1.5), egui::pos2(cx, cy + 2.0)],
                            stroke,
                        );
                        ui.painter().line_segment(
                            [egui::pos2(cx, cy + 2.0), egui::pos2(cx + 3.0, cy - 1.5)],
                            stroke,
                        );
                    } else {
                        ui.painter().line_segment(
                            [egui::pos2(cx - 1.5, cy - 3.0), egui::pos2(cx + 2.0, cy)],
                            stroke,
                        );
                        ui.painter().line_segment(
                            [egui::pos2(cx + 2.0, cy), egui::pos2(cx - 1.5, cy + 3.0)],
                            stroke,
                        );
                    }
                    ui.painter().text(
                        egui::pos2(rect.left() + 14.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        if zh { "群组" } else { "GROUPS" },
                        egui::FontId::proportional(11.5),
                        if resp.hovered() { p.ink } else { p.muted },
                    );
                }
                if resp.clicked() {
                    self.sidebar_groups_open = !self.sidebar_groups_open;
                }
            });
        });
        if !self.sidebar_groups_open {
            return;
        }
        ui.add_space(3.);
        if self.groups.is_empty() {
            ui.label(
                egui::RichText::new(if zh {
                    "点右侧 + 创建或加入群组"
                } else {
                    "Click + to create or join"
                })
                .size(11.5)
                .color(p.muted_soft),
            );
            return;
        }
        for g in self.groups.clone() {
            let selected = self.lan.active.as_ref() == Some(&g.id);
            let connected = self.lan.online.contains(&g.id);
            let response = sidebar_nav_item(
                ui,
                p,
                Icon::Group,
                selected,
                &shortened(&g.name, 11),
                self.lan.members.get(&g.id).map(Vec::len),
            );
            ui.painter().circle_filled(
                egui::pos2(response.rect.right() - 35., response.rect.center().y),
                3.5,
                if connected { p.success } else { p.muted_soft },
            );
            if response.clicked() {
                self.select_group(&g.id, None, false);
            }
            response.clone().on_hover_text(format!(
                "{} · {}",
                g.name,
                self.lan.status.get(&g.id).map_or("在线", String::as_str)
            ));
            response.context_menu(|ui| {
                if ui.button("连接信息").clicked() {
                    self.lan.dialog = Some(Dialog::Info(g.id.clone()));
                    ui.close_menu();
                }
                if ui.button("修改本群用户名…").clicked() {
                    let current = self
                        .group_nicknames
                        .get(&g.id)
                        .cloned()
                        .unwrap_or_default();
                    self.lan.dialog = Some(Dialog::GroupNickname {
                        group_id: g.id.clone(),
                        name: current,
                    });
                    ui.close_menu();
                }
                if matches!(g.role.as_str(), "member" | "cloud_host")
                    && ui.button("更新地址并重连").clicked()
                {
                    self.lan.join_dialog(Some(&g), &self.cloud_server_addr);
                    ui.close_menu();
                }
                ui.separator();
                let is_owner = matches!(g.role.as_str(), "host" | "cloud_host");
                let label = if is_owner {
                    "解散群组…"
                } else {
                    "退出群组…"
                };
                if ui
                    .button(egui::RichText::new(label).color(p.error))
                    .clicked()
                {
                    self.lan.dialog = Some(Dialog::Dissolve(g.id.clone()));
                    ui.close_menu();
                }
            });
            if selected {
                ui.indent(("group_tree", &g.id), |ui| {
                    let root = sidebar_nav_item(
                        ui,
                        p,
                        Icon::Library,
                        !self.lan.trash && self.lan.folder.is_none(),
                        if zh {
                            "全部群组文献"
                        } else {
                            "All papers"
                        },
                        None,
                    );
                    if root.clicked() {
                        self.select_group(&g.id, None, false);
                    }
                    self.drop_paper(&root, &g.id, None);
                    let mut nodes: Vec<_> = self
                        .lan
                        .folders
                        .iter()
                        .filter(|f| f.parent_id.is_none())
                        .rev()
                        .map(|f| (f.clone(), 0usize))
                        .collect();
                    let mut shown = HashSet::new();
                    while let Some((folder, depth)) = nodes.pop() {
                        if !shown.insert(folder.id.clone()) {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            if depth > 0 {
                                ui.add_space((depth.min(5) * 10) as f32);
                            }
                            let resp = sidebar_nav_item(
                                ui,
                                p,
                                Icon::Folder,
                                self.lan.folder.as_ref() == Some(&folder.id) && !self.lan.trash,
                                &shortened(&folder.name, 11 - depth.min(6)),
                                None,
                            );
                            if resp.clicked() {
                                self.select_group(&g.id, Some(folder.id.clone()), false);
                            }
                            self.drop_paper(&resp, &g.id, Some(folder.id.clone()));
                            resp.clone()
                                .on_hover_text(folder_label(&self.lan.folders, Some(&folder.id)));
                            resp.context_menu(|ui| {
                                if ui.button("新建子文件夹").clicked() {
                                    self.lan.dialog = Some(Dialog::Folder {
                                        group: g.id.clone(),
                                        id: None,
                                        parent: Some(folder.id.clone()),
                                        name: String::new(),
                                    });
                                    ui.close_menu();
                                }
                                if ui.button("重命名").clicked() {
                                    self.lan.dialog = Some(Dialog::Folder {
                                        group: g.id.clone(),
                                        id: Some(folder.id.clone()),
                                        parent: folder.parent_id.clone(),
                                        name: folder.name.clone(),
                                    });
                                    ui.close_menu();
                                }
                            });
                        });
                        nodes.extend(
                            self.lan
                                .folders
                                .iter()
                                .filter(|f| f.parent_id.as_ref() == Some(&folder.id))
                                .rev()
                                .map(|f| (f.clone(), depth + 1)),
                        );
                    }
                    if sidebar_nav_item(
                        ui,
                        p,
                        Icon::Trash,
                        self.lan.trash,
                        if zh { "群组回收站" } else { "Group trash" },
                        None,
                    )
                    .clicked()
                    {
                        self.select_group(&g.id, None, true);
                    }
                });
            }
        }
    }

    fn drop_paper(&mut self, target: &egui::Response, group: &str, folder: Option<String>) {
        if let Some(dragged) = target.dnd_release_payload::<DragPaper>() {
            if dragged.0.group_id == group {
                self.move_group_paper(&dragged.0, folder);
            }
        }
    }

    fn move_group_paper(&mut self, paper: &GroupPaper, target: Option<String>) {
        if paper.folder_id == target {
            return;
        }
        let mut moved = paper.clone();
        moved.folder_id = target;
        self.submit_notice(&paper.group_id, SyncPayload::PaperUpsert { paper: moved });
    }

    pub(super) fn group_toolbar(&mut self, ctx: &egui::Context, p: &ThemePalette, zh: bool) {
        egui::TopBottomPanel::top("group_toolbar")
            .frame(
                egui::Frame::NONE
                    .fill(p.sidebar)
                    .inner_margin(egui::Margin::symmetric(12, 7)),
            )
            .show(ctx, |ui| {
                let bar_rect = ui.max_rect().expand2(egui::vec2(12.0, 7.0));
                crate::theme::titlebar_drag_behavior(ctx, bar_rect, ui);
                ui.horizontal(|ui| {
                    if icon_button(
                        ui,
                        Icon::PanelLeft {
                            open: !self.sidebar_collapsed,
                        },
                        p.ink,
                        p.surface_card,
                        None,
                        30.,
                    )
                    .clicked()
                    {
                        self.sidebar_collapsed = !self.sidebar_collapsed;
                    }
                    if secondary_button(
                        ui,
                        p,
                        if zh {
                            "返回我的文库"
                        } else {
                            "My library"
                        },
                    )
                    .clicked()
                    {
                        self.lan.personal();
                    }
                    ui.separator();
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::hover());
                    paint_icon(ui.painter(), rect, Icon::Search, p.muted);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.lan.search)
                            .hint_text(if zh {
                                "搜索群组论文…"
                            } else {
                                "Search group…"
                            })
                            .desired_width(270.),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        crate::theme::window_controls(ui, ctx, p);
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(2.0);
                        if icon_button(ui, Icon::Settings, p.muted, p.surface_card, None, 30.)
                            .clicked()
                        {
                            self.show_settings_modal = true;
                        }
                        if icon_button(
                            ui,
                            if self.dark_mode {
                                Icon::Sun
                            } else {
                                Icon::Moon
                            },
                            p.muted,
                            p.surface_card,
                            None,
                            30.,
                        )
                        .clicked()
                        {
                            self.dark_mode = !self.dark_mode;
                            self.save_prefs();
                        }
                        if let Some(id) = &self.lan.active {
                            if secondary_button(ui, p, if zh { "连接信息" } else { "Connection" })
                                .clicked()
                            {
                                self.lan.dialog = Some(Dialog::Info(id.clone()));
                            }
                        }
                    });
                });
            });
    }

    pub(super) fn pick_group_files(&mut self) {
        let Some(g) = self.lan.active.clone() else {
            return;
        };
        if self.lan.trash {
            return;
        }
        if let Some(files) = rfd::FileDialog::new()
            .set_title("上传到群组公共论文库")
            .add_filter("PDF", &["pdf"])
            .pick_files()
        {
            self.upload_files(&g, self.lan.folder.clone(), files);
        }
    }

    pub(super) fn group_library(&mut self, ctx: &egui::Context, p: &ThemePalette, zh: bool) {
        let Some(g) = self
            .groups
            .iter()
            .find(|g| Some(&g.id) == self.lan.active.as_ref())
            .cloned()
        else {
            return;
        };
        let online = self.lan.online.contains(&g.id);
        let path = if self.lan.trash {
            "群组回收站".to_string()
        } else if self.lan.folder.is_none() {
            "全部群组文献".into()
        } else {
            folder_label(&self.lan.folders, self.lan.folder.as_deref())
        };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.canvas)
                    .inner_margin(egui::Margin::symmetric(24, 18)),
            )
            .show(ctx, |ui| {
                self.wallpaper.paint_on_region(
                    ctx,
                    ui.painter(),
                    ui.max_rect().expand2(egui::vec2(24.0, 18.0)),
                    crate::wallpaper::WallpaperRegion::Center,
                    p,
                    self.dark_mode,
                );
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(shortened(&g.name, 18))
                            .size(24.)
                            .color(p.ink)
                            .strong(),
                    )
                    .on_hover_text(&g.name);
                    if online {
                        ui.colored_label(p.success, if zh { "已连接" } else { "Online" });
                    } else {
                        ui.colored_label(
                            p.warning,
                            self.lan.status.get(&g.id).map_or("离线", String::as_str),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !self.lan.trash {
                            if primary_button_state(
                                ui,
                                p,
                                if zh { "上传 PDF" } else { "Upload PDF" },
                                online,
                                Some("连接成功后可上传"),
                                None,
                            )
                            .clicked()
                            {
                                self.pick_group_files();
                            }
                            if secondary_button(ui, p, if zh { "新建文件夹" } else { "New folder" })
                                .clicked()
                            {
                                self.lan.dialog = Some(Dialog::Folder {
                                    group: g.id.clone(),
                                    id: None,
                                    parent: self.lan.folder.clone(),
                                    name: String::new(),
                                });
                            }
                        }
                    });
                });
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(p.muted, &path);
                    ui.separator();
                    ui.weak(match g.role.as_str() {
                        "cloud_host" => "云端群主",
                        "host" => "群主",
                        _ => "成员",
                    });
                    self.ensure_avatar_texture(ctx);
                    if let Some(members) = self.lan.members.get(&g.id) {
                        ui.label(format!("{} 人在线", members.len()));
                        for member in members {
                            if member.user_id == self.identity.user_id {
                                if let Some(tex) = &self.avatar_texture {
                                    let (av, _) = ui.allocate_exact_size(
                                        egui::vec2(16., 16.),
                                        egui::Sense::hover(),
                                    );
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
                                    let (dot, _) = ui.allocate_exact_size(
                                        egui::vec2(10., 10.),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(
                                        dot.center(),
                                        4.,
                                        parse_hex_color(&member.user_color),
                                    );
                                }
                            } else {
                                let (dot, _) = ui.allocate_exact_size(
                                    egui::vec2(10., 10.),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(
                                    dot.center(),
                                    4.,
                                    parse_hex_color(&member.user_color),
                                );
                            }
                            let mut text = member.user_name.clone();
                            if let Some(paper) = self
                                .lan
                                .papers
                                .iter()
                                .find(|p| member.active_paper_id.as_ref() == Some(&p.id))
                            {
                                text.push_str(&format!(
                                    " · {} p.{}",
                                    shortened(&paper.title, 15),
                                    member.active_page.unwrap_or(0) + 1
                                ));
                            }
                            ui.label(egui::RichText::new(text).color(p.muted).size(12.));
                        }
                    }
                });
                ui.add_space(8.);
                ui.separator();
                let q = self.lan.search.trim().to_lowercase();
                let display: Vec<_> = self
                    .lan
                    .papers
                    .iter()
                    .enumerate()
                    .filter(|(_, paper)| {
                        paper.deleted_at.is_some() == self.lan.trash
                            && (self.lan.folder.is_none() || paper.folder_id == self.lan.folder)
                            && (q.is_empty()
                                || [
                                    &paper.title,
                                    &paper.authors,
                                    &paper.year,
                                    &paper.journal,
                                    &paper.doi,
                                ]
                                .iter()
                                .any(|s| s.to_lowercase().contains(&q)))
                    })
                    .map(|(index, _)| index)
                    .collect();
                if display.is_empty() {
                    ui.add_space(56.);
                    ui.vertical_centered(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(36., 36.), egui::Sense::hover());
                        paint_icon(
                            ui.painter(),
                            rect,
                            if self.lan.trash {
                                Icon::Trash
                            } else {
                                Icon::Upload
                            },
                            p.primary,
                        );
                        ui.add_space(12.);
                        ui.label(
                            egui::RichText::new(if !q.is_empty() {
                                "没有符合搜索条件的论文"
                            } else if self.lan.trash {
                                "回收站为空"
                            } else {
                                "此处还没有共享论文"
                            })
                            .size(18.)
                            .color(p.ink),
                        );
                        if !self.lan.trash {
                            ui.weak("所有成员都可以上传 PDF，或从个人文库右键分享到群组。");
                        }
                    });
                }
                egui::ScrollArea::vertical()
                    .id_salt(("shelf", &g.id, &self.lan.folder, self.lan.trash))
                    .auto_shrink([false, false])
                    .show_rows(ui, 76., display.len(), |ui, range| {
                        for index in range {
                            let paper = &self.lan.papers[display[index]].clone();
                            ui.push_id(&paper.id, |ui| {
                                self.group_row(
                                    ui,
                                    p,
                                    paper,
                                    matches!(g.role.as_str(), "host" | "cloud_host")
                                        || self.identity.user_id == paper.uploaded_by_id,
                                );
                            });
                        }
                    });
            });
    }

    fn group_row(&mut self, ui: &mut egui::Ui, p: &ThemePalette, paper: &GroupPaper, owner: bool) {
        let cached = !paper.local_cached_path.is_empty();
        let busy = self.lan.jobs.contains_key(&format!("pdf:{}", paper.id));
        let trash = self.lan.trash;
        egui::Frame::NONE
            .fill(p.surface_input)
            .stroke(egui::Stroke::new(1_f32, p.hairline_soft))
            .corner_radius(8)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let icon = if cached {
                        Icon::BookOpen
                    } else {
                        Icon::Download
                    };
                    if icon_button(
                        ui,
                        icon,
                        if cached { p.accent_teal } else { p.primary },
                        p.surface_card,
                        None,
                        28.,
                    )
                    .on_hover_text(if cached {
                        "已缓存，可离线阅读"
                    } else {
                        "缓存离线"
                    })
                    .clicked()
                        && !trash
                        && !busy
                    {
                        self.download_pdf(
                            paper.clone(),
                            if cached {
                                Download::Read
                            } else {
                                Download::Cache
                            },
                        );
                    }
                    let width = (ui.available_width() - 204.).max(100.);
                    let info = ui.allocate_ui(egui::vec2(width, 48.), |ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width(width);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&paper.title)
                                        .strong()
                                        .size(15.)
                                        .color(p.ink),
                                )
                                .truncate()
                                .selectable(false),
                            );
                            let folder =
                                folder_label(&self.lan.folders, paper.folder_id.as_deref());
                            let caption = [
                                paper.authors.as_str(),
                                &paper.year,
                                &paper.journal,
                                &folder,
                                &format!("{} 上传", paper.uploaded_by_name),
                            ]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join("  ·  ");
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(caption).size(12.).color(p.muted),
                                )
                                .truncate()
                                .selectable(false),
                            );
                        });
                    });
                    let response = ui.interact(
                        info.response.rect,
                        ui.id().with("group_row"),
                        egui::Sense::click_and_drag(),
                    );
                    if !trash {
                        response.dnd_set_drag_payload(DragPaper(paper.clone()));
                        if response.double_clicked() && !busy {
                            self.download_pdf(paper.clone(), Download::Read);
                        }
                    }
                    response.clone().on_hover_text(&paper.title);
                    response.context_menu(|ui| {
                        if self.paper_actions(ui, paper, owner) {
                            ui.close_menu();
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let more_btn = secondary_button(ui, p, "更多");
                        let more_popup_id = ui.make_persistent_id(("group_more_popup", &paper.id));
                        if more_btn.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(more_popup_id));
                        }
                        if ui.memory(|m| m.is_popup_open(more_popup_id)) {
                            let area_resp = egui::Area::new(more_popup_id)
                                .order(egui::Order::Foreground)
                                .pivot(egui::Align2::RIGHT_TOP)
                                .fixed_pos(egui::pos2(
                                    more_btn.rect.right(),
                                    more_btn.rect.bottom() + 4.0,
                                ))
                                .show(ui.ctx(), |ui| {
                                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                                        ui.set_min_width(140.0);
                                        if self.paper_actions(ui, paper, owner) {
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                    });
                                });
                            if ui.input(|i| i.key_pressed(egui::Key::Escape))
                                || (!more_btn.clicked() && area_resp.response.clicked_elsewhere())
                            {
                                ui.memory_mut(|m| m.close_popup());
                            }
                        }
                        if trash {
                            if owner && secondary_button(ui, p, "恢复").clicked() {
                                self.group_trash(paper, false);
                            }
                        } else if busy {
                            ui.spinner();
                        } else if secondary_button(
                            ui,
                            p,
                            if cached { "阅读" } else { "下载并阅读" },
                        )
                        .clicked()
                        {
                            self.download_pdf(paper.clone(), Download::Read);
                        }
                    });
                });
            });
    }

    fn group_trash(&mut self, paper: &GroupPaper, deleted: bool) {
        let mut moved = paper.clone();
        moved.deleted_at = deleted.then(now);
        self.submit_notice(&paper.group_id, SyncPayload::PaperUpsert { paper: moved });
    }

    fn paper_actions(&mut self, ui: &mut egui::Ui, paper: &GroupPaper, owner: bool) -> bool {
        let mut acted = false;
        if paper.deleted_at.is_some() {
            if owner {
                if ui.button("恢复到原文件夹").clicked() {
                    self.group_trash(paper, false);
                    acted = true;
                }
                if ui.button("彻底删除…").clicked() {
                    self.lan.dialog = Some(Dialog::Purge(Box::new(paper.clone())));
                    acted = true;
                }
            } else {
                ui.weak("仅群主或上传者可以恢复和删除。");
            }
            return acted;
        }
        for (label, action) in [
            ("打开 PDF", Download::Read),
            ("用外部程序打开", Download::External),
            ("缓存离线", Download::Cache),
            ("复制到我的文库", Download::Collect),
        ] {
            if ui.button(label).clicked() {
                self.download_pdf(paper.clone(), action);
                acted = true;
            }
        }
        ui.collapsing("移动到…", |ui| {
            if ui.button("根目录").clicked() {
                self.move_group_paper(paper, None);
                acted = true;
            }
            for folder in self.lan.folders.clone() {
                if ui
                    .button(folder_label(&self.lan.folders, Some(&folder.id)))
                    .clicked()
                {
                    self.move_group_paper(paper, Some(folder.id));
                    acted = true;
                }
            }
        });
        if owner && ui.button("移到群组回收站").clicked() {
            self.group_trash(paper, true);
            acted = true;
        }
        acted
    }
}
