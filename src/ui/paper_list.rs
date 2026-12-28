use super::*;

impl PaperApp {
    pub(super) fn paper_list(&mut self, ctx: &egui::Context, p: ThemePalette, is_zh: bool) {
        // Central warm-ivory paper table
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.canvas)
                    .inner_margin(egui::Margin::symmetric(16, 14)),
            )
            .show(ctx, |ui| {
                self.wallpaper.paint_on_region(
                    ctx,
                    ui.painter(),
                    ui.max_rect().expand2(egui::vec2(16.0, 14.0)),
                    crate::wallpaper::WallpaperRegion::Center,
                    &p,
                    self.dark_mode,
                );
                let p = if self
                    .wallpaper
                    .is_active_on(crate::wallpaper::WallpaperRegion::Center)
                {
                    crate::theme::apply_wallpaper_panel_visuals(ui, &p, self.dark_mode)
                } else {
                    p
                };
                ui.style_mut().spacing.scroll.floating = true;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let view_title = if self.show_trash {
                            tr(self.language, "trash")
                        } else if self.show_duplicates {
                            tr(self.language, "duplicates")
                        } else if self.show_recent {
                            tr(self.language, "recent")
                        } else if let Some(cid) = self.selected_collection {
                            self.collections
                                .iter()
                                .find(|c| c.id == cid)
                                .map(|c| c.name.as_str())
                                .unwrap_or(tr(self.language, "all"))
                        } else {
                            match self.status_filter.as_deref() {
                                Some("To read") => tr(self.language, "to_read"),
                                Some("Reading") => tr(self.language, "reading"),
                                Some("Read") => tr(self.language, "read"),
                                _ => tr(self.language, "all"),
                            }
                        };
                        ui.label(
                            egui::RichText::new(view_title)
                                .size(25.0)
                                .strong()
                                .color(p.ink),
                        );
                        let active_cid = self.selected_collection;
                        let pending_in_col = active_cid.map_or(0, |cid| {
                            self.papers
                                .iter()
                                .filter(|paper| self.ai.pending_ai_links.contains(&(paper.id, cid)))
                                .count()
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {}",
                                    self.papers.len(),
                                    tr(self.language, "count")
                                ))
                                .size(12.5)
                                .color(p.muted),
                            );
                            if let Some(cid) = active_cid.filter(|_| pending_in_col > 0) {
                                ui.label(
                                    egui::RichText::new(if is_zh {
                                        format!("·  {pending_in_col} 篇待确认 AI 归类")
                                    } else {
                                        format!("·  {pending_in_col} pending AI review")
                                    })
                                    .size(12.0)
                                    .color(p.primary_active),
                                );
                                if ui
                                    .small_button(if is_zh { "全部接受" } else { "Accept all" })
                                    .clicked()
                                {
                                    if let Err(err) = self.accept_all_ai_in_collection(cid) {
                                        self.set_notice(NoticeKind::Error, err);
                                    }
                                }
                            }
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.set_min_height(46.0);
                        // Keep Sort always visible on the far right!
                        egui::ComboBox::from_id_salt("sort_order")
                            .selected_text(match self.sort_order {
                                SortOrder::Title => tr(self.language, "sort_title"),
                                SortOrder::YearNewest => tr(self.language, "sort_year"),
                                SortOrder::RecentlyAdded => tr(self.language, "sort_recent"),
                                SortOrder::Rating => tr(self.language, "sort_rating"),
                            })
                            .width(96.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.sort_order,
                                    SortOrder::RecentlyAdded,
                                    tr(self.language, "sort_recent"),
                                );
                                ui.selectable_value(
                                    &mut self.sort_order,
                                    SortOrder::Title,
                                    tr(self.language, "sort_title"),
                                );
                                ui.selectable_value(
                                    &mut self.sort_order,
                                    SortOrder::YearNewest,
                                    tr(self.language, "sort_year"),
                                );
                                ui.selectable_value(
                                    &mut self.sort_order,
                                    SortOrder::Rating,
                                    tr(self.language, "sort_rating"),
                                );
                            });
                        ui.label(
                            egui::RichText::new(tr(self.language, "sort"))
                                .size(12.5)
                                .color(p.muted),
                        );
                        if !self.selected_ids.is_empty() {
                            ui.add_space(10.0);
                            // Compact, auto-hugging batch pill to the left of Sort (no trailing black bar, no ×, zero layout shift!)
                            egui::Frame::NONE
                                .fill(p.surface_card)
                                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} {}",
                                                self.selected_ids.len(),
                                                tr(self.language, "selected")
                                            ))
                                            .strong()
                                            .size(12.0)
                                            .color(p.primary),
                                        );
                                        if self.show_trash {
                                            if secondary_button(
                                                ui,
                                                &p,
                                                tr(self.language, "restore_item"),
                                            )
                                            .clicked()
                                            {
                                                for id in self.selected_ids.clone() {
                                                    if let Err(error) =
                                                        self.restore_from_trash(id)
                                                    {
                                                        self.set_notice(NoticeKind::Error, error);
                                                    }
                                                }
                                                self.selected_ids.clear();
                                            }
                                            if danger_button(
                                                ui,
                                                &p,
                                                tr(self.language, "delete_forever"),
                                            )
                                            .clicked()
                                            {
                                                self.delete_target = None;
                                                self.delete_confirmation = true;
                                            }
                                        } else {
                                            if secondary_button_state(
                                                ui,
                                                &p,
                                                if is_zh { "联网补全" } else { "Enrich" },
                                                self.batch_enrich.is_none()
                                                    && !self.searching_online,
                                                Some(if is_zh {
                                                    "补全任务正在运行中"
                                                } else {
                                                    "Enrichment in progress"
                                                }),
                                            )
                                            .on_hover_text(if is_zh {
                                                "对所选文献批量联网补全（自动跳过信息已完整的文献）"
                                            } else {
                                                "Batch enrich selected papers (skips already complete papers)"
                                            })
                                            .clicked()
                                            {
                                                self.batch_enrich_skip_complete = true;
                                                self.start_batch_online_enrich(
                                                    BatchEnrichScope::Selected,
                                                );
                                            }
                                            ui.menu_button(
                                                egui::RichText::new(if is_zh {
                                                    "设状态"
                                                } else {
                                                    "Status"
                                                })
                                                .size(12.0)
                                                .color(p.ink),
                                                |ui| {
                                                    for (status, key) in [
                                                        ("To read", "status_to_read"),
                                                        ("Reading", "status_reading"),
                                                        ("Read", "status_read"),
                                                    ] {
                                                        if ui
                                                            .button(tr(self.language, key))
                                                            .clicked()
                                                        {
                                                            if let Err(error) =
                                                                self.batch_set_status(status)
                                                            {
                                                                self.set_notice(
                                                                    NoticeKind::Error,
                                                                    error,
                                                                );
                                                            }
                                                            ui.close_menu();
                                                        }
                                                    }
                                                },
                                            );
                                            ui.menu_button(
                                                egui::RichText::new(if is_zh {
                                                    "引用"
                                                } else {
                                                    "Cite"
                                                })
                                                .size(12.0)
                                                .color(p.ink),
                                                |ui| {
                                                    if ui
                                                        .button(if is_zh {
                                                            "插入 WordCraft (.docx)"
                                                        } else {
                                                            "WordCraft (.docx)"
                                                        })
                                                        .clicked()
                                                    {
                                                        let targets = self.papers_for_action();
                                                        self.cite_in_wordcraft(&targets);
                                                        ui.close_menu();
                                                    }
                                                    if ui
                                                        .button(if is_zh {
                                                            "插入 Microsoft Word"
                                                        } else {
                                                            "Microsoft Word"
                                                        })
                                                        .clicked()
                                                    {
                                                        let targets = self.papers_for_action();
                                                        self.cite_in_ms_word(&targets);
                                                        ui.close_menu();
                                                    }
                                                },
                                            );
                                            ui.menu_button(
                                                egui::RichText::new(if is_zh {
                                                    "导出"
                                                } else {
                                                    "Export"
                                                })
                                                .size(12.0)
                                                .color(p.ink),
                                                |ui| {
                                                    if ui
                                                        .button(if is_zh {
                                                            "导出 EndNote (.enw)"
                                                        } else {
                                                            "Export .enw"
                                                        })
                                                        .clicked()
                                                    {
                                                        let targets = self.papers_for_action();
                                                        self.export_endnote_enw(&targets);
                                                        ui.close_menu();
                                                    }
                                                    if ui
                                                        .button(if is_zh {
                                                            "导出 CSV"
                                                        } else {
                                                            "Export CSV"
                                                        })
                                                        .clicked()
                                                    {
                                                        self.export_selected_csv();
                                                        ui.close_menu();
                                                    }
                                                },
                                            );
                                            if secondary_button(
                                                ui,
                                                &p,
                                                tr(self.language, "move_trash"),
                                            )
                                            .clicked()
                                            {
                                                if let Err(error) = self.batch_trash() {
                                                    self.set_notice(NoticeKind::Error, error);
                                                }
                                            }
                                        }
                                    });
                                });
                        }
                    });
                });

                ui.add_space(10.0);

                let avail_w = ui.available_width();
                let active_cid = self.selected_collection;
                let any_pending_in_view = active_cid.is_some_and(|cid| {
                    self.papers
                        .iter()
                        .any(|paper| self.ai.pending_ai_links.contains(&(paper.id, cid)))
                });
                let review_w = if any_pending_in_view { 62.0 } else { 0.0 };
                let compact = avail_w < 560.0;
                let cols = self.table_columns.clone();
                let manage_w = 28.0;
                let item_gap = ui.spacing().item_spacing.x;

                // Build active non-title columns with their clamped widths
                let mut other_cols: Vec<(&'static str, f32, bool)> = Vec::new();
                if cols.show_authors {
                    other_cols.push(("authors", cols.authors_w.clamp(60.0, 360.0), false));
                }
                if cols.show_year {
                    other_cols.push(("year", cols.year_w.clamp(38.0, 90.0), true));
                }
                if cols.show_journal {
                    other_cols.push(("journal", cols.journal_w.clamp(70.0, 360.0), false));
                }
                if cols.show_status {
                    other_cols.push(("status", cols.status_w.clamp(58.0, 110.0), true));
                }
                if cols.show_rating {
                    other_cols.push(("rating", cols.rating_w.clamp(54.0, 110.0), true));
                }

                // Frame inner margin (16) + checkbox (18) + manage button (24) + gaps
                let num_items = 2 + 1 + other_cols.len(); // checkbox + title + other_cols + manage_btn
                let overhead = 16.0 + 18.0 + manage_w + review_w + (num_items.saturating_sub(1) as f32) * item_gap;
                let other_sum: f32 = other_cols.iter().map(|(_, w, _)| *w).sum();
                let min_title_w = 140.0;
                if avail_w - overhead - other_sum < min_title_w && other_sum > 1.0 {
                    let scale = ((avail_w - overhead - min_title_w).max(80.0) / other_sum).min(1.0);
                    for (_, w, _) in &mut other_cols {
                        *w = (*w * scale).max(36.0);
                    }
                }
                let final_other_sum: f32 = other_cols.iter().map(|(_, w, _)| *w).sum();
                let title_w = (avail_w - overhead - final_other_sum).max(120.0);

                let author_w = other_cols
                    .iter()
                    .find(|(k, _, _)| *k == "authors")
                    .map(|(_, w, _)| *w)
                    .unwrap_or(0.0);
                let year_w = other_cols
                    .iter()
                    .find(|(k, _, _)| *k == "year")
                    .map(|(_, w, _)| *w)
                    .unwrap_or(0.0);
                let journal_w = other_cols
                    .iter()
                    .find(|(k, _, _)| *k == "journal")
                    .map(|(_, w, _)| *w)
                    .unwrap_or(0.0);
                let status_w = other_cols
                    .iter()
                    .find(|(k, _, _)| *k == "status")
                    .map(|(_, w, _)| *w)
                    .unwrap_or(0.0);
                let rating_w = other_cols
                    .iter()
                    .find(|(k, _, _)| *k == "rating")
                    .map(|(_, w, _)| *w)
                    .unwrap_or(0.0);

                if !compact {
                    let mut prefs_dirty = false;
                    let mut col_rects: Vec<(&'static str, egui::Rect)> = Vec::new();
                    let mut manage_btn_rect = egui::Rect::NOTHING;
                    let mut manage_btn_clicked = false;
                    let hdr = egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_min_width((avail_w - 16.).max(0.));
                            ui.horizontal(|ui| {
                                let visible_count = self.papers.len();
                                let selected_visible = self
                                    .papers
                                    .iter()
                                    .filter(|paper| self.selected_ids.contains(&paper.id))
                                    .count();
                                let all_selected =
                                    visible_count > 0 && selected_visible == visible_count;
                                let some_selected =
                                    selected_visible > 0 && selected_visible < visible_count;
                                if clean_checkbox(ui, &p, all_selected, some_selected)
                                    .on_hover_text(if is_zh {
                                        if all_selected {
                                            "取消全选"
                                        } else {
                                            "全选当前列表"
                                        }
                                    } else if all_selected {
                                        "Clear selection"
                                    } else {
                                        "Select all"
                                    })
                                    .clicked()
                                {
                                    if all_selected {
                                        for paper in &self.papers {
                                            self.selected_ids.remove(&paper.id);
                                        }
                                    } else {
                                        for paper in &self.papers {
                                            self.selected_ids.insert(paper.id);
                                        }
                                    }
                                }

                                let mut header_cols: Vec<(&'static str, f32, bool)> =
                                    Vec::with_capacity(1 + other_cols.len());
                                header_cols.push(("title", title_w, false));
                                header_cols.extend(other_cols.iter().copied());

                                for (key, w, center) in header_cols {
                                    let layout = if center {
                                        egui::Layout::left_to_right(egui::Align::Center)
                                            .with_main_align(egui::Align::Center)
                                    } else {
                                        egui::Layout::left_to_right(egui::Align::Center)
                                    };
                                    let cell = ui.allocate_ui_with_layout(
                                        egui::vec2(w, 20.),
                                        layout,
                                        |ui| {
                                            ui.set_min_size(egui::vec2(w, 20.));
                                            ui.set_max_width(w);
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(tr(self.language, key))
                                                        .size(12.)
                                                        .strong()
                                                        .color(p.muted),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );
                                    col_rects.push((key, cell.response.rect));
                                }

                                // Column manager button on the far right (replaces the old Rating slot)
                                let (mrect, mresp) = ui.allocate_exact_size(
                                    egui::vec2(manage_w, 20.0),
                                    egui::Sense::click(),
                                );
                                if ui.is_rect_visible(mrect) {
                                    if mresp.hovered() {
                                        ui.painter().rect_filled(
                                            mrect,
                                            egui::CornerRadius::same(5),
                                            p.surface_card,
                                        );
                                    }
                                    let fg = if mresp.hovered() { p.ink } else { p.muted };
                                    let c = mrect.center();
                                    let stroke = egui::Stroke::new(1.3_f32, fg);
                                    // Crisp 3-bar sliders / columns icon
                                    for (dy, knob_dx) in [(-4.0_f32, -2.5_f32), (0.0, 2.5), (4.0, -1.0)] {
                                        ui.painter().line_segment(
                                            [
                                                egui::pos2(c.x - 6.0, c.y + dy),
                                                egui::pos2(c.x + 6.0, c.y + dy),
                                            ],
                                            stroke,
                                        );
                                        ui.painter().circle_filled(
                                            egui::pos2(c.x + knob_dx, c.y + dy),
                                            1.8,
                                            fg,
                                        );
                                    }
                                }
                                let mresp = mresp.on_hover_text(if is_zh {
                                    "管理显示列"
                                } else {
                                    "Manage columns"
                                });
                                manage_btn_rect = mrect;
                                manage_btn_clicked = mresp.clicked();
                            });
                        });

                    // Column drag-resize dividers between every pair of adjacent visible columns
                    for i in 0..col_rects.len().saturating_sub(1) {
                        let (left_key, left_rect) = col_rects[i];
                        let (right_key, right_rect) = col_rects[i + 1];
                        let mid_x = (left_rect.right() + right_rect.left()) * 0.5;
                        let div_rect = egui::Rect::from_min_max(
                            egui::pos2(mid_x - 4.0, left_rect.top()),
                            egui::pos2(mid_x + 4.0, left_rect.bottom()),
                        );
                        let div_resp = ui.interact(
                            div_rect,
                            ui.id().with(("col_resize", left_key, right_key)),
                            egui::Sense::drag(),
                        );
                        if div_resp.hovered() || div_resp.dragged() {
                            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                            ui.painter().vline(
                                mid_x,
                                left_rect.y_range(),
                                egui::Stroke::new(1.5_f32, p.primary),
                            );
                        } else {
                            ui.painter().vline(
                                mid_x,
                                (left_rect.top() + 4.0)..=(left_rect.bottom() - 4.0),
                                egui::Stroke::new(0.8_f32, p.hairline),
                            );
                        }
                        if div_resp.dragged() {
                            let dx = div_resp.drag_delta().x;
                            if left_key == "title" {
                                // Dragging Title's right border adjusts the column immediately to its right
                                match right_key {
                                    "authors" => {
                                        self.table_columns.authors_w =
                                            (self.table_columns.authors_w - dx).clamp(60.0, 360.0);
                                    }
                                    "year" => {
                                        self.table_columns.year_w =
                                            (self.table_columns.year_w - dx).clamp(38.0, 90.0);
                                    }
                                    "journal" => {
                                        self.table_columns.journal_w =
                                            (self.table_columns.journal_w - dx).clamp(70.0, 360.0);
                                    }
                                    "status" => {
                                        self.table_columns.status_w =
                                            (self.table_columns.status_w - dx).clamp(58.0, 110.0);
                                    }
                                    "rating" => {
                                        self.table_columns.rating_w =
                                            (self.table_columns.rating_w - dx).clamp(54.0, 110.0);
                                    }
                                    _ => {}
                                }
                            } else {
                                match left_key {
                                    "authors" => {
                                        self.table_columns.authors_w =
                                            (self.table_columns.authors_w + dx).clamp(60.0, 360.0);
                                    }
                                    "year" => {
                                        self.table_columns.year_w =
                                            (self.table_columns.year_w + dx).clamp(38.0, 90.0);
                                    }
                                    "journal" => {
                                        self.table_columns.journal_w =
                                            (self.table_columns.journal_w + dx).clamp(70.0, 360.0);
                                    }
                                    "status" => {
                                        self.table_columns.status_w =
                                            (self.table_columns.status_w + dx).clamp(58.0, 110.0);
                                    }
                                    "rating" => {
                                        self.table_columns.rating_w =
                                            (self.table_columns.rating_w + dx).clamp(54.0, 110.0);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if div_resp.drag_stopped() {
                            prefs_dirty = true;
                        }
                    }

                    // Column visibility manager popup (right-aligned under the manage button)
                    let col_popup_id = ui.make_persistent_id("paper_columns_manager_popup");
                    if manage_btn_clicked {
                        ui.memory_mut(|m| m.toggle_popup(col_popup_id));
                    }
                    if ui.memory(|m| m.is_popup_open(col_popup_id)) {
                        let area_resp = egui::Area::new(col_popup_id)
                            .order(egui::Order::Foreground)
                            .pivot(egui::Align2::RIGHT_TOP)
                            .fixed_pos(egui::pos2(
                                manage_btn_rect.right(),
                                manage_btn_rect.bottom() + 6.0,
                            ))
                            .show(ctx, |ui| {
                                egui::Frame::popup(ui.style()).show(ui, |ui| {
                                    ui.set_min_width(142.0);
                                    ui.label(
                                        egui::RichText::new(if is_zh {
                                            "显示列"
                                        } else {
                                            "Visible columns"
                                        })
                                        .size(11.5)
                                        .strong()
                                        .color(p.muted),
                                    );
                                    ui.add_space(4.0);
                                    for (key, flag) in [
                                        ("authors", &mut self.table_columns.show_authors),
                                        ("year", &mut self.table_columns.show_year),
                                        ("journal", &mut self.table_columns.show_journal),
                                        ("status", &mut self.table_columns.show_status),
                                        ("rating", &mut self.table_columns.show_rating),
                                    ] {
                                        ui.horizontal(|ui| {
                                            let cb = clean_checkbox(ui, &p, *flag, false);
                                            let lbl = ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(tr(self.language, key))
                                                        .size(12.5)
                                                        .color(p.ink),
                                                )
                                                .sense(egui::Sense::click()),
                                            );
                                            if cb.clicked() || lbl.clicked() {
                                                *flag = !*flag;
                                                prefs_dirty = true;
                                            }
                                        });
                                    }
                                    ui.separator();
                                    if ui
                                        .button(if is_zh {
                                            "恢复默认列"
                                        } else {
                                            "Reset defaults"
                                        })
                                        .clicked()
                                    {
                                        self.table_columns = PaperTableColumns::default();
                                        prefs_dirty = true;
                                        ui.memory_mut(|m| m.close_popup());
                                    }
                                });
                            });
                        if ui.input(|i| i.key_pressed(egui::Key::Escape))
                            || (!manage_btn_clicked && area_resp.response.clicked_elsewhere())
                        {
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }

                    if prefs_dirty {
                        self.save_prefs();
                    }

                    ui.painter().hline(
                        hdr.response.rect.x_range(),
                        hdr.response.rect.bottom(),
                        egui::Stroke::new(1.0_f32, p.hairline),
                    );
                    ui.add_space(4.);
                }
                if self.papers.is_empty() {
                    ui.add_space(48.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(tr(self.language, "empty"))
                                .size(20.0)
                                .strong()
                                .color(p.ink),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(if is_zh {
                                "拖入 PDF 或导入 EndNote / RIS 文件，开始整理你的科研文献。"
                            } else {
                                "Drop PDFs or import EndNote / RIS files to build your library."
                            })
                            .color(p.muted),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.add_space((ui.available_width() - 260.0).max(0.0) * 0.5);
                            if primary_button(ui, &p, &format!("+ {}", tr(self.language, "import")))
                                .clicked()
                            {
                                self.import_pdfs();
                            }
                            if secondary_button(
                                ui,
                                &p,
                                if is_zh {
                                    "导入 EndNote / RIS"
                                } else {
                                    "Import EndNote / RIS"
                                },
                            )
                            .clicked()
                            {
                                self.import_endnote_or_ris_dialog();
                            }
                        });
                    });
                    return;
                }
                let row_height = if compact { 62.0 } else { 42.0 };
                let mut accept_action: Option<(i64, i64)> = None;
                let mut reject_action: Option<(i64, i64)> = None;
                let mut status_change_action: Option<(i64, &'static str)> = None;
                let mut collection_toggle_action: Option<(i64, i64, String)> = None;
                let mut open_summary_action: Option<i64> = None;
                let pending_summary_id = self.ai.pending_summary.as_ref().map(|(pid, _)| *pid);
                egui::ScrollArea::vertical()
                    .id_salt("personal_papers")
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                    )
                    .show_rows(ui, row_height, self.papers.len(), |ui, range| {
                        let visible = self.papers[range].to_vec();
                        for paper in visible {
                            let is_selected =
                                self.selected.as_ref().is_some_and(|sel| sel.id == paper.id);
                            let mut checked = self.selected_ids.contains(&paper.id);
                            let pending_cid = active_cid.filter(|&cid| {
                                self.ai.pending_ai_links.contains(&(paper.id, cid))
                            });

                            let row_bg = if is_selected {
                                p.primary_tint
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            let row_stroke = if is_selected {
                                egui::Stroke::new(1.0_f32, p.primary)
                            } else {
                                egui::Stroke::NONE
                            };

                            let mut row_clicked = false;
                            let mut row_double_clicked = false;
                            let mut badge_rect = egui::Rect::NOTHING;
                            let mut md_badge_rect = egui::Rect::NOTHING;
                            let is_pending_md = pending_summary_id == Some(paper.id);
                            let has_saved_md = self.ai.summary_paper_ids.contains(&paper.id);
                            let row_inner = egui::Frame::NONE
                                .fill(row_bg)
                                .stroke(row_stroke)
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(8, 7))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.set_min_width((avail_w - 18.).max(0.));
                                        // Keep checkbox OUTSIDE the row click-interact area so it always toggles cleanly!
                                        if clean_checkbox(ui, &p, checked, false).clicked() {
                                            checked = !checked;
                                            if checked {
                                                self.selected_ids.insert(paper.id);
                                            } else {
                                                self.selected_ids.remove(&paper.id);
                                            }
                                        }
                                        let cells = ui.horizontal(|ui| {
                                            let status = match paper.reading_status.as_str() {
                                                "To read" => "status_to_read",
                                                "Reading" => "status_reading",
                                                _ => "status_read",
                                            };
                                            let stars =
                                                "★".repeat(paper.rating.clamp(0, 5) as usize);
                                            if compact {
                                                let w = (ui.available_width() - 90. - review_w)
                                                    .max(105.);
                                                ui.allocate_ui_with_layout(
                                                    egui::vec2(w, 44.),
                                                    egui::Layout::top_down(egui::Align::Min),
                                                    |ui| {
                                                        ui.set_width(w);
                                                        ui.spacing_mut().item_spacing.y = 2.;
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(&paper.title)
                                                                    .strong()
                                                                    .size(13.5)
                                                                    .color(p.ink),
                                                            )
                                                            .truncate()
                                                            .selectable(false),
                                                        );
                                                        let metadata = [
                                                            paper.authors.as_str(),
                                                            paper.year.as_str(),
                                                            paper.journal.as_str(),
                                                        ]
                                                        .into_iter()
                                                        .filter(|text| !text.is_empty())
                                                        .collect::<Vec<_>>()
                                                        .join("  ·  ");
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(metadata)
                                                                    .size(11.5)
                                                                    .color(p.muted),
                                                            )
                                                            .truncate()
                                                            .selectable(false),
                                                        );
                                                    },
                                                );
                                                ui.allocate_ui_with_layout(
                                                    egui::vec2(75., 44.),
                                                    egui::Layout::top_down(egui::Align::Center),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.y = 1.;
                                                        badge_rect = status_badge(
                                                            ui,
                                                            &p,
                                                            &paper.reading_status,
                                                            tr(self.language, status),
                                                        );
                                                        if !stars.is_empty() {
                                                            ui.label(
                                                                egui::RichText::new(stars)
                                                                    .size(10.)
                                                                    .color(p.warning),
                                                            );
                                                        }
                                                    },
                                                );
                                            } else {
                                                // Title (always visible)
                                                ui.allocate_ui_with_layout(
                                                    egui::vec2(title_w, 24.),
                                                    egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        ui.set_min_size(egui::vec2(title_w, 24.));
                                                        ui.set_max_width(title_w);
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(&paper.title)
                                                                    .strong()
                                                                    .size(13.5)
                                                                    .color(p.ink),
                                                            )
                                                            .truncate()
                                                            .selectable(false),
                                                        );
                                                    },
                                                );
                                                for (enabled, text, width, center) in [
                                                    (cols.show_authors, &paper.authors, author_w, false),
                                                    (cols.show_year, &paper.year, year_w, true),
                                                    (cols.show_journal, &paper.journal, journal_w, false),
                                                ] {
                                                    if !enabled {
                                                        continue;
                                                    }
                                                    let layout = if center {
                                                        egui::Layout::left_to_right(
                                                            egui::Align::Center,
                                                        )
                                                        .with_main_align(egui::Align::Center)
                                                    } else {
                                                        egui::Layout::left_to_right(
                                                            egui::Align::Center,
                                                        )
                                                    };
                                                    ui.allocate_ui_with_layout(
                                                        egui::vec2(width, 24.),
                                                        layout,
                                                        |ui| {
                                                            ui.set_min_size(egui::vec2(width, 24.));
                                                            ui.set_max_width(width);
                                                            ui.add(
                                                                egui::Label::new(
                                                                    egui::RichText::new(text)
                                                                        .size(12.5)
                                                                        .color(p.muted),
                                                                )
                                                                .truncate()
                                                                .selectable(false),
                                                            );
                                                        },
                                                    );
                                                }
                                                if cols.show_status {
                                                    ui.allocate_ui_with_layout(
                                                        egui::vec2(status_w, 24.),
                                                        egui::Layout::left_to_right(
                                                            egui::Align::Center,
                                                        )
                                                        .with_main_align(egui::Align::Center),
                                                        |ui| {
                                                            ui.set_min_size(egui::vec2(
                                                                status_w, 24.,
                                                            ));
                                                            ui.set_max_width(status_w);
                                                            badge_rect = status_badge(
                                                                ui,
                                                                &p,
                                                                &paper.reading_status,
                                                                tr(self.language, status),
                                                            );
                                                        },
                                                    );
                                                }
                                                if cols.show_rating {
                                                    ui.allocate_ui_with_layout(
                                                        egui::vec2(rating_w, 24.),
                                                        egui::Layout::left_to_right(
                                                            egui::Align::Center,
                                                        )
                                                        .with_main_align(egui::Align::Center),
                                                        |ui| {
                                                            ui.set_min_size(egui::vec2(
                                                                rating_w, 24.,
                                                            ));
                                                            ui.set_max_width(rating_w);
                                                            ui.add(
                                                                egui::Label::new(
                                                                    egui::RichText::new(stars)
                                                                        .color(p.warning)
                                                                        .size(12.5),
                                                                )
                                                                .truncate()
                                                                .selectable(false),
                                                            );
                                                        },
                                                    );
                                                }
                                                // Right-side slot directly below column-manager icon: clickable AI Markdown summary pill
                                                ui.allocate_ui_with_layout(
                                                    egui::vec2(manage_w, 24.),
                                                    egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    )
                                                    .with_main_align(egui::Align::Center),
                                                    |ui| {
                                                        ui.set_min_size(egui::vec2(manage_w, 24.));
                                                        ui.set_max_width(manage_w);
                                                        if is_pending_md || has_saved_md {
                                                            let (fg, bg) = if is_pending_md {
                                                                (p.primary, p.primary_tint)
                                                            } else {
                                                                (p.accent_teal, p.accent_teal_tint)
                                                            };
                                                            let pill = egui::Frame::NONE
                                                                .fill(bg)
                                                                .stroke(egui::Stroke::new(
                                                                    0.9_f32, fg,
                                                                ))
                                                                .corner_radius(
                                                                    egui::CornerRadius::same(5),
                                                                )
                                                                .inner_margin(
                                                                    egui::Margin::symmetric(4, 1),
                                                                )
                                                                .show(ui, |ui| {
                                                                    ui.add(
                                                                        egui::Label::new(
                                                                            egui::RichText::new(
                                                                                "MD",
                                                                            )
                                                                            .size(10.0)
                                                                            .strong()
                                                                            .color(fg),
                                                                        )
                                                                        .selectable(false),
                                                                    );
                                                                })
                                                                .response;
                                                            md_badge_rect = pill.rect;
                                                        } else {
                                                            let (slot_r, _) =
                                                                ui.allocate_exact_size(
                                                                    egui::vec2(26.0, 18.0),
                                                                    egui::Sense::hover(),
                                                                );
                                                            if ui.rect_contains_pointer(slot_r)
                                                                || is_selected
                                                            {
                                                                let hovered = ui
                                                                    .rect_contains_pointer(slot_r);
                                                                ui.painter().rect(
                                                                    slot_r,
                                                                    egui::CornerRadius::same(5),
                                                                    if hovered {
                                                                        p.surface_card
                                                                    } else {
                                                                        egui::Color32::TRANSPARENT
                                                                    },
                                                                    egui::Stroke::new(
                                                                        0.8_f32,
                                                                        if hovered {
                                                                            p.primary
                                                                        } else {
                                                                            p.hairline
                                                                        },
                                                                    ),
                                                                    egui::StrokeKind::Inside,
                                                                );
                                                                ui.painter().text(
                                                                    slot_r.center(),
                                                                    egui::Align2::CENTER_CENTER,
                                                                    "+MD",
                                                                    egui::FontId::proportional(9.5),
                                                                    if hovered {
                                                                        p.primary
                                                                    } else {
                                                                        p.muted_soft
                                                                    },
                                                                );
                                                            }
                                                            md_badge_rect = slot_r;
                                                        }
                                                    },
                                                );
                                            }
                                        });
                                        let row_resp = ui.interact(
                                            cells.response.rect,
                                            ui.id().with(("paper_row_click", paper.id)),
                                            egui::Sense::click(),
                                        );
                                        // Interactive AI Markdown summary badge (takes click priority over row_resp)
                                        if md_badge_rect.is_positive() {
                                            let md_resp = ui
                                                .interact(
                                                    md_badge_rect,
                                                    ui.id().with(("md_badge_click", paper.id)),
                                                    egui::Sense::click(),
                                                )
                                                .on_hover_text(if is_pending_md {
                                                    if is_zh {
                                                        "待确认的 AI Markdown 总结（点击预览/确认/撤销）"
                                                    } else {
                                                        "Pending AI Markdown summary (click to review)"
                                                    }
                                                } else if has_saved_md {
                                                    if is_zh {
                                                        "点击查看 / 编辑 AI Markdown 总结文档"
                                                    } else {
                                                        "Click to view / edit AI Markdown summary"
                                                    }
                                                } else if is_zh {
                                                    "点击新建或 AI 生成该文献的 Markdown 总结"
                                                } else {
                                                    "Click to create or AI-generate Markdown summary"
                                                });
                                            if md_resp.clicked() {
                                                open_summary_action = Some(paper.id);
                                            }
                                        }
                                        // Interactive status pill registered AFTER row_resp so clicks on it take priority.
                                        if badge_rect.is_positive() {
                                            let badge_resp = ui
                                                .interact(
                                                    badge_rect,
                                                    ui.id().with(("status_badge_click", paper.id)),
                                                    egui::Sense::click(),
                                                )
                                                .on_hover_text(if is_zh {
                                                    "点击切换阅读状态"
                                                } else {
                                                    "Click to change reading status"
                                                });
                                            let popup_id =
                                                ui.make_persistent_id(("status_popup", paper.id));
                                            if badge_resp.clicked() {
                                                ui.memory_mut(|m| m.toggle_popup(popup_id));
                                            }
                                            egui::popup::popup_below_widget(
                                                ui,
                                                popup_id,
                                                &badge_resp,
                                                egui::popup::PopupCloseBehavior::CloseOnClickOutside,
                                                |ui| {
                                                    ui.set_min_width(84.0);
                                                    for (raw, key) in [
                                                        ("To read", "status_to_read"),
                                                        ("Reading", "status_reading"),
                                                        ("Read", "status_read"),
                                                    ] {
                                                        let active = paper.reading_status == raw;
                                                        let label = egui::RichText::new(tr(
                                                            self.language,
                                                            key,
                                                        ))
                                                        .color(if active {
                                                            p.primary
                                                        } else {
                                                            p.ink
                                                        });
                                                        if ui
                                                            .selectable_label(active, label)
                                                            .clicked()
                                                        {
                                                            status_change_action =
                                                                Some((paper.id, raw));
                                                            ui.memory_mut(|m| m.close_popup());
                                                        }
                                                    }
                                                },
                                            );
                                        }
                                        // Per-paper AI Organize review buttons: ✓ (accept) & × (reject back to previous place)
                                        if let Some(cid) = pending_cid {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            let (ok_rect, ok_resp) = ui.allocate_exact_size(
                                                egui::vec2(24.0, 24.0),
                                                egui::Sense::click(),
                                            );
                                            ui.painter().rect(
                                                ok_rect,
                                                egui::CornerRadius::same(6),
                                                if ok_resp.hovered() {
                                                    p.success_tint
                                                } else {
                                                    p.surface_card
                                                },
                                                egui::Stroke::new(
                                                    1.0_f32,
                                                    if ok_resp.hovered() {
                                                        p.success
                                                    } else {
                                                        p.hairline
                                                    },
                                                ),
                                                egui::StrokeKind::Inside,
                                            );
                                            let c = ok_rect.center();
                                            let s = egui::Stroke::new(1.8_f32, p.success);
                                            ui.painter().line_segment(
                                                [egui::pos2(c.x - 4.5, c.y + 0.5), egui::pos2(c.x - 1.2, c.y + 3.8)],
                                                s,
                                            );
                                            ui.painter().line_segment(
                                                [egui::pos2(c.x - 1.2, c.y + 3.8), egui::pos2(c.x + 5.0, c.y - 3.5)],
                                                s,
                                            );
                                            if ok_resp
                                                .on_hover_text(if is_zh {
                                                    "接受 AI 归类"
                                                } else {
                                                    "Accept AI classification"
                                                })
                                                .clicked()
                                            {
                                                accept_action = Some((paper.id, cid));
                                            }

                                            let (no_rect, no_resp) = ui.allocate_exact_size(
                                                egui::vec2(24.0, 24.0),
                                                egui::Sense::click(),
                                            );
                                            ui.painter().rect(
                                                no_rect,
                                                egui::CornerRadius::same(6),
                                                if no_resp.hovered() {
                                                    p.error_tint
                                                } else {
                                                    p.surface_card
                                                },
                                                egui::Stroke::new(
                                                    1.0_f32,
                                                    if no_resp.hovered() {
                                                        p.error
                                                    } else {
                                                        p.hairline
                                                    },
                                                ),
                                                egui::StrokeKind::Inside,
                                            );
                                            let c = no_rect.center();
                                            let s = egui::Stroke::new(1.8_f32, p.error);
                                            ui.painter().line_segment(
                                                [egui::pos2(c.x - 3.8, c.y - 3.8), egui::pos2(c.x + 3.8, c.y + 3.8)],
                                                s,
                                            );
                                            ui.painter().line_segment(
                                                [egui::pos2(c.x + 3.8, c.y - 3.8), egui::pos2(c.x - 3.8, c.y + 3.8)],
                                                s,
                                            );
                                            if no_resp
                                                .on_hover_text(if is_zh {
                                                    "拒绝 AI 归类，退回原位置"
                                                } else {
                                                    "Reject & return to previous state"
                                                })
                                                .clicked()
                                            {
                                                reject_action = Some((paper.id, cid));
                                            }
                                        }
                                        row_resp
                                    })
                                    .inner
                                });
                            // Subtle hover highlight & clean editorial hairline divider
                            if !is_selected {
                                if row_inner.inner.hovered() {
                                    ui.painter().rect_filled(
                                        row_inner.response.rect,
                                        egui::CornerRadius::same(8),
                                        p.surface_card.gamma_multiply_u8(120),
                                    );
                                }
                                ui.painter().hline(
                                    (row_inner.response.rect.left() + 8.0)
                                        ..=(row_inner.response.rect.right() - 8.0),
                                    row_inner.response.rect.bottom(),
                                    egui::Stroke::new(0.75_f32, p.hairline_soft),
                                );
                            }

                            let response = row_inner.inner.on_hover_text(format!(
                                "{}\n{} · {} · {}",
                                paper.title, paper.authors, paper.journal, paper.year
                            ));
                            response.context_menu(|ui| {
                                if ui
                                    .button(if is_zh {
                                        "插入到 WordCraft (.docx)"
                                    } else {
                                        "Insert into WordCraft (.docx)"
                                    })
                                    .clicked()
                                {
                                    self.cite_in_wordcraft(std::slice::from_ref(&paper));
                                    ui.close_menu();
                                }
                                if ui
                                    .button(if is_zh {
                                        "插入到当前 Microsoft Word"
                                    } else {
                                        "Insert into active Microsoft Word"
                                    })
                                    .clicked()
                                {
                                    self.cite_in_ms_word(std::slice::from_ref(&paper));
                                    ui.close_menu();
                                }
                                if ui
                                    .button(if is_zh {
                                        "复制 EndNote 临时标记"
                                    } else {
                                        "Copy EndNote temporary tag"
                                    })
                                    .clicked()
                                {
                                    let txt = endnote_temp_citation(&paper);
                                    ctx.copy_text(txt.clone());
                                    self.set_notice(
                                        NoticeKind::Success,
                                        if is_zh {
                                            format!("已复制 EndNote 临时标记：{txt}")
                                        } else {
                                            format!("Copied EndNote tag: {txt}")
                                        },
                                    );
                                    ui.close_menu();
                                }
                                if ui
                                    .button(if is_zh {
                                        "复制格式化参考文献"
                                    } else {
                                        "Copy formatted reference"
                                    })
                                    .clicked()
                                {
                                    let txt = format_reference(&paper, self.citation_style);
                                    ctx.copy_text(txt);
                                    self.set_notice(
                                        NoticeKind::Success,
                                        if is_zh {
                                            "已复制格式化参考文献文本。"
                                        } else {
                                            "Copied formatted reference."
                                        },
                                    );
                                    ui.close_menu();
                                }
                                ui.separator();
                                if !self.show_trash
                                    && !paper.pdf_path.is_empty()
                                    && ui
                                        .button(if is_zh {
                                            "分享到群组…"
                                        } else {
                                            "Share to group…"
                                        })
                                        .clicked()
                                {
                                    if let Some(g) = self.groups.first() {
                                        self.lan.dialog = Some(lan::Dialog::Share {
                                            paper: Box::new(paper.clone()),
                                            group: g.id.clone(),
                                            folder: None,
                                        });
                                    } else {
                                        self.set_notice(
                                            NoticeKind::Info,
                                            "请先从左侧创建或加入群组。",
                                        );
                                    }
                                    ui.close_menu();
                                }
                                if ui.button(tr(self.language, "open_pdf")).clicked() {
                                    if paper.pdf_path.trim().is_empty() {
                                        self.set_notice(
                                            NoticeKind::Error,
                                            if is_zh {
                                                "该文献尚未关联 PDF 附件。"
                                            } else {
                                                "No PDF attached to this paper."
                                            },
                                        );
                                    } else if let Err(error) = self.open_paper(&paper) {
                                        self.set_notice(NoticeKind::Error, error);
                                    }
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(
                                        !paper.pdf_path.trim().is_empty(),
                                        egui::Button::new(if is_zh {
                                            "用外部程序打开"
                                        } else {
                                            "Open externally"
                                        }),
                                    )
                                    .clicked()
                                {
                                    if let Err(err) = self.open_external(&paper) {
                                        self.set_notice(NoticeKind::Error, err);
                                    }
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(
                                        !paper.pdf_path.trim().is_empty()
                                            || !paper.source_path.trim().is_empty(),
                                        egui::Button::new(if is_zh {
                                            "打开所在文件夹"
                                        } else {
                                            "Reveal in folder"
                                        }),
                                    )
                                    .clicked()
                                {
                                    Self::reveal_paper_location(&paper);
                                    ui.close_menu();
                                }
                                if ui
                                    .button(if is_zh { "重命名…" } else { "Rename…" })
                                    .clicked()
                                {
                                    self.rename_paper_id = Some(paper.id);
                                    self.rename_paper_title = paper.title.clone();
                                    self.rename_paper_focus_pending = true;
                                    ui.close_menu();
                                }
                                if !self.show_trash {
                                    ui.menu_button(
                                        if is_zh {
                                            "加入合集"
                                        } else {
                                            "Add to collection"
                                        },
                                        |ui| {
                                            if self.collections.is_empty() {
                                                ui.label(
                                                    egui::RichText::new(if is_zh {
                                                        "暂无合集"
                                                    } else {
                                                        "No collections yet"
                                                    })
                                                    .color(p.muted),
                                                );
                                            } else {
                                                let cols = self.collections.clone();
                                                for col in cols {
                                                    let in_col =
                                                        paper.collection_ids.contains(&col.id);
                                                    let display =
                                                        self.collection_full_path(col.id);
                                                    let label = egui::RichText::new(&display)
                                                        .color(if in_col {
                                                            p.primary
                                                        } else {
                                                            p.ink
                                                        });
                                                    if ui
                                                        .selectable_label(in_col, label)
                                                        .clicked()
                                                    {
                                                        collection_toggle_action =
                                                            Some((paper.id, col.id, display));
                                                        ui.close_menu();
                                                    }
                                                }
                                            }
                                        },
                                    );
                                }
                                ui.separator();
                                if self.show_trash {
                                    if ui.button(tr(self.language, "restore_item")).clicked() {
                                        if let Err(error) = self.restore_from_trash(paper.id) {
                                            self.set_notice(NoticeKind::Error, error);
                                        }
                                        ui.close_menu();
                                    }
                                    if ui
                                        .button(
                                            egui::RichText::new(tr(
                                                self.language,
                                                "delete_forever",
                                            ))
                                            .color(p.error),
                                        )
                                        .clicked()
                                    {
                                        self.delete_target = Some(paper.id);
                                        self.delete_confirmation = true;
                                        ui.close_menu();
                                    }
                                } else {
                                    if ui.button(tr(self.language, "move_trash")).clicked() {
                                        if let Err(error) = self.remove_to_trash(paper.id) {
                                            self.set_notice(NoticeKind::Error, error);
                                        }
                                        ui.close_menu();
                                    }
                                    if ui
                                        .button(
                                            egui::RichText::new(tr(
                                                self.language,
                                                "delete_forever",
                                            ))
                                            .color(p.error),
                                        )
                                        .clicked()
                                    {
                                        self.delete_target = Some(paper.id);
                                        self.delete_confirmation = true;
                                        ui.close_menu();
                                    }
                                }
                            });
                            if response.clicked() {
                                row_clicked = true;
                            }
                            if response.double_clicked() {
                                row_double_clicked = true;
                            }
                            if row_clicked {
                                self.selected = Some(paper.clone());
                                self.annotation_page = paper.current_page.max(1);
                                self.show_details_panel = true;
                                if let Err(error) = self.load_annotations(paper.id) {
                                    self.set_notice(NoticeKind::Error, error);
                                }
                            }
                            if row_double_clicked {
                                if paper.pdf_path.trim().is_empty() {
                                    self.set_notice(
                                        NoticeKind::Error,
                                        if is_zh {
                                            "该文献尚未关联 PDF 附件。"
                                        } else {
                                            "No PDF attached to this paper."
                                        },
                                    );
                                } else if let Err(error) = self.open_paper(&paper) {
                                    self.set_notice(NoticeKind::Error, error);
                                }
                            }
                            ui.add_space(2.0);
                        }
                    });
                if let Some(pid) = open_summary_action {
                    self.open_summary_viewer(pid);
                }
                if let Some((pid, status)) = status_change_action {
                    if let Err(err) = self.set_paper_status(pid, status) {
                        self.set_notice(NoticeKind::Error, err);
                    }
                }
                if let Some((pid, cid, col_name)) = collection_toggle_action {
                    match self.toggle_paper_collection(pid, cid) {
                        Ok(added) => self.set_notice(
                            NoticeKind::Success,
                            if is_zh {
                                if added {
                                    format!("已加入合集「{col_name}」。")
                                } else {
                                    format!("已从合集「{col_name}」移出。")
                                }
                            } else if added {
                                format!("Added to collection \"{col_name}\".")
                            } else {
                                format!("Removed from collection \"{col_name}\".")
                            },
                        ),
                        Err(err) => self.set_notice(NoticeKind::Error, err),
                    }
                }
                if let Some((pid, cid)) = accept_action {
                    if let Err(err) = self.accept_ai_link(pid, cid) {
                        self.set_notice(NoticeKind::Error, err);
                    }
                }
                if let Some((pid, cid)) = reject_action {
                    if let Err(err) = self.reject_ai_link(pid, cid) {
                        self.set_notice(NoticeKind::Error, err);
                    }
                }
            });
    }
}
