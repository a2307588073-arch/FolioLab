//! Frame orchestration. Each panel owns its widget layout and actions.
use super::*;

mod ai_tools;
mod citation_panel;
mod details_panel;
mod group_dialogs;
mod group_library;
mod invitations;
mod modals;
mod paper_list;
mod sidebar;
mod toolbar;

fn parse_hex_color(value: &str) -> egui::Color32 {
    let hex = value.trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return egui::Color32::from_rgb(79, 134, 198);
    }
    let channel = |index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap_or(79);
    egui::Color32::from_rgb(channel(0), channel(2), channel(4))
}

fn percent_encode_path(input: &str) -> String {
    let mut encoded = String::new();
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || b"/.-_()".contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

impl eframe::App for PaperApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        ThemePalette::for_mode(self.dark_mode)
            .canvas
            .to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw_frame(ctx);
    }
}

impl PaperApp {
    fn search_field(
        ui: &mut egui::Ui,
        p: &ThemePalette,
        text: &mut String,
        expanded: &mut bool,
        hint: &str,
    ) {
        let clicked = icon_button(ui, Icon::Search, p.muted, p.surface_card, None, 26.)
            .on_hover_text(hint)
            .clicked();
        if clicked {
            *expanded = !*expanded;
            if !*expanded {
                text.clear();
            }
        }
        if *expanded || !text.is_empty() {
            let width = (ui.available_width() - 320.).clamp(62., 290.);
            let response = ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(hint)
                    .desired_width(width),
            );
            if clicked {
                response.request_focus();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape))
                || (response.lost_focus() && text.is_empty())
            {
                text.clear();
                *expanded = false;
            }
        }
    }

    fn workspace_buttons(&mut self, ui: &mut egui::Ui, p:&ThemePalette, is_zh:bool) {
        use crate::theme::Workspace;
        let current = if self.lan.active.is_some() { Workspace::Groups } else { Workspace::Library };
        match crate::theme::workspace_buttons(ui,p,is_zh,Some(current)) {
            Some(Workspace::Library) => self.lan.personal(),
            Some(Workspace::Groups) => self.go_to_group(),
            None => {}
        }
        if icon_button(ui,Icon::PanelLeft{open:!self.sidebar_collapsed},
            if self.sidebar_collapsed {p.muted} else {p.ink},p.surface_card,None,28.)
            .on_hover_text(match (is_zh,self.sidebar_collapsed){
                (true,true)=>"展开左侧边栏",(true,false)=>"收起左侧边栏",
                (false,true)=>"Show sidebar",(false,false)=>"Hide sidebar",
            }).clicked(){ self.sidebar_collapsed=!self.sidebar_collapsed; }
    }
    pub(super) fn draw_frame(&mut self, ctx: &egui::Context) {
        crate::theme::handle_window_resize_edges(ctx);
        let title = tr(self.language, "window_title");
        if self.applied_window_title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.to_owned()));
            self.applied_window_title = title.to_owned();
        }
        let p = if self.applied_theme_mode != Some(self.dark_mode) {
            self.applied_theme_mode = Some(self.dark_mode);
            apply_theme(ctx, self.dark_mode)
        } else {
            ThemePalette::for_mode(self.dark_mode)
        };
        let is_zh = self.language == Language::Chinese;

        if self.maintenance_frame(ctx, &p) {
            return;
        }
        self.poll_import(ctx);
        // Poll async insertion worker without blocking UI
        if let Some(rx) = &self.insert_rx {
            if let Ok(result) = rx.try_recv() {
                self.inserting = false;
                self.insert_rx = None;
                match result {
                    Ok(res) => {
                        self.save_doc_registry(
                            &res.doc_key,
                            &res.updated_registry,
                            res.reset_registry,
                        );
                        self.record_citation_history(&res);
                        if !self.wordcraft_target_docx.trim().is_empty() {
                            let path_str = self.wordcraft_target_docx.clone();
                            self.remember_recent_doc(&path_str);
                        }
                        self.set_notice(NoticeKind::Success, res.message);
                    }
                    Err(err) => {
                        self.set_notice(NoticeKind::Error, err);
                    }
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }

        // Poll async online metadata lookup worker
        if let Some(rx) = &self.online_rx {
            if let Ok((paper_id, result)) = rx.try_recv() {
                self.searching_online = false;
                self.online_rx = None;
                match result {
                    Ok(meta) => self.apply_online_metadata(paper_id, meta),
                    Err(err) => self.set_notice(NoticeKind::Error, err),
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }

        // Poll async batch online metadata enrichment worker
        self.poll_batch_enrich(ctx);

        // Auto-dismiss success notifications after 5 seconds
        if let Some(exp) = self.notice_expires_at {
            if Instant::now() >= exp {
                self.notice.clear();
                self.notice_expires_at = None;
                self.notice_kind = NoticeKind::Info;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }

        self.poll_ai(ctx);
        self.poll_lan(ctx);
        self.poll_update(ctx);
        self.invitation_bar(ctx, &p, is_zh);
        self.poll_reader_open(ctx);
        self.draw_detached(ctx, &p, is_zh);
        if self.reader.is_some() && !self.reader_hidden {
            if self.ai.job.is_some() {
                egui::TopBottomPanel::bottom("reading_ai_status").show(ctx, |ui| {
                    ui.horizontal(|ui| self.ai_status(ui, &p, is_zh));
                });
            }
            self.reader_ui(ctx, &p, is_zh);
            self.modals(ctx, p, is_zh);
            self.ai_windows(ctx, &p, is_zh);
            return;
        }

        if self.search != self.loaded_search
            || self.selected_collection != self.loaded_collection
            || self.status_filter != self.loaded_status_filter
            || self.sort_order != self.loaded_sort_order
            || self.show_trash != self.loaded_trash
            || self.show_recent != self.loaded_recent
            || self.show_duplicates != self.loaded_duplicates
            || self.tag_filter != self.loaded_tag_filter
        {
            if let Err(e) = self.reload() {
                self.notice = e;
            }
        }
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::O)) {
            if self.lan.active.is_some() {
                self.pick_group_files();
            } else {
                self.import_pdfs();
            }
        }
        if self.lan.active.is_none()
            && ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::S))
        {
            if let Err(error) = self.save_selected() {
                self.notice = error;
            }
        }
        if self.lan.active.is_none() {
            self.paper_shortcuts(ctx);
        }
        let dropped = ctx.input(|input| input.raw.dropped_files.clone());
        let dropped_paths: Vec<PathBuf> = dropped
            .into_iter()
            .filter_map(|file| file.path)
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
            })
            .collect();
        if !dropped_paths.is_empty() {
            if let Some(group) = self.lan.active.clone() {
                if !self.lan.trash {
                    self.upload_files(&group, self.lan.folder.clone(), dropped_paths);
                }
            } else {
                self.queue_import(dropped_paths);
            }
        }

        if self.lan.active.is_some() {
            self.group_toolbar(ctx, &p, is_zh);
        } else {
            self.toolbar(ctx, p, is_zh);
        }
        self.sidebar(ctx, p, is_zh);
        if self.lan.active.is_none() {
            self.details_panel(ctx, p, is_zh);
        }
        self.status_bar(ctx, p, is_zh);
        if let Some(change) = self.pending_moves.last() {
            let label = match change {
                PendingMove::Local {
                    removed, target, ..
                } => format!(
                    "已移动 {} 篇 → {}",
                    removed.len(),
                    self.collections
                        .iter()
                        .find(|c| Some(c.id) == *target)
                        .map_or_else(|| "文库".to_owned(), |c| self.collection_display_name(c))
                ),
                PendingMove::Group(p, _) => format!("群组移动 · {}", p.title),
            };
            egui::TopBottomPanel::bottom("move_review").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("确认").clicked() {
                        self.pending_moves.pop();
                    }
                    if ui.button("撤销").clicked() {
                        if let Err(e) = self.undo_move() {
                            self.set_notice(NoticeKind::Error, e);
                        }
                    }
                    ui.add(egui::Label::new(label).truncate());
                });
            });
        }
        if self.lan.active.is_some() {
            self.group_library(ctx, &p, is_zh);
        } else {
            self.paper_list(ctx, p, is_zh);
        }
        self.modals(ctx, p, is_zh);
        self.group_dialogs(ctx, &p, is_zh);
        self.ai_windows(ctx, &p, is_zh);
        if self.maintenance.is_some()
            || self.reader.is_some()
            || self.open_rx.is_some()
            || self.import_rx.is_some()
            || self.ai.job.is_some()
            || self.inserting
            || self.searching_online
            || self.batch_enrich.is_some()
            || !self.lan.jobs.is_empty()
        {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}
