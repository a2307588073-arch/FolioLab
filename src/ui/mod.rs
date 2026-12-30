//! Frame orchestration. Each panel owns its widget layout and actions.
use super::*;

mod ai_tools;
mod citation_panel;
mod details_panel;
mod group_dialogs;
mod group_library;
mod invitations;
mod history;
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw_frame(ctx);
        self.checkpoint_frame(ctx);
        self.workspace_frame(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if !matches!(self.maintenance, Some(maintenance::Task::Installing(_))) {
            if let Err(e) = self.checkpoint_workspace() {
                eprintln!("Could not save reading workspace: {e}");
            }
            if let Err(e) = self.checkpoint_form() {
                eprintln!("Could not checkpoint editor on exit: {e}");
            }
        }
    }
}

impl PaperApp {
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
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(80)),
                result => {
                    self.searching_online = false;
                    self.online_rx = None;
                    match result {
                        Ok((paper_id, Ok(meta))) => self.apply_online_metadata(paper_id, meta),
                        other => {
                            self.lookup_start=None;
                            let msg = match other {
                                Ok((_,Err(e))) => e,
                                _ => tr(self.language,"lookup_failed").to_owned(),
                            };
                            self.set_notice(NoticeKind::Error,msg);
                        }
                    }
                }
            }
        }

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
        self.poll_workspace(ctx);
        self.poll_source(ctx);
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
        self.clear_stale_selection();
        if self.lan.active.is_none() {
            self.details_panel(ctx, p, is_zh);
        }
        self.status_bar(ctx, p, is_zh);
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
            || !self.lan.jobs.is_empty()
        {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}
