use super::*;

impl PaperApp {
    pub(super) fn paper_list(&mut self, ctx: &egui::Context, p: ThemePalette, is_zh: bool) {
        // Central warm-ivory paper table
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.canvas)
                    .inner_margin(egui::Margin::symmetric(22, 16)),
            )
            .show(ctx, |ui| {
                self.wallpaper.paint_on_region(
                    ctx,
                    ui.painter(),
                    ui.max_rect().expand2(egui::vec2(22.0, 16.0)),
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
                        ui.allocate_ui_with_layout(
                            egui::vec2(170.0, 26.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                egui::ComboBox::from_id_salt("sort_order")
                                    .selected_text(match self.sort_order {
                                        SortOrder::Title => tr(self.language, "sort_title"),
                                        SortOrder::YearNewest => tr(self.language, "sort_year"),
                                        SortOrder::RecentlyAdded => tr(self.language, "sort_recent"),
                                        SortOrder::Rating => tr(self.language, "sort_rating"),
                                    })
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
                            },
                        );
                    });
                });

                ui.add_space(10.0);

                if !self.selected_ids.is_empty() {
                    egui::Frame::NONE
                        .fill(p.surface_card)
                        .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} {}",
                                        self.selected_ids.len(),
                                        tr(self.language, "selected")
                                    ))
                                    .strong()
                                    .size(12.5)
                                    .color(p.ink),
                                );
                                ui.separator();
                                if secondary_button(
                                    ui,
                                    &p,
                                    if is_zh {
                                        "插入 WordCraft"
                                    } else {
                                        "WordCraft"
                                    },
                                )
                                .clicked()
                                {
                                    let targets = self.papers_for_action();
                                    self.cite_in_wordcraft(&targets);
                                }
                                if secondary_button(
                                    ui,
                                    &p,
                                    if is_zh { "插入 Word" } else { "Word" },
                                )
                                .clicked()
                                {
                                    let targets = self.papers_for_action();
                                    self.cite_in_ms_word(&targets);
                                }
                                ui.menu_button(
                                    egui::RichText::new(if is_zh { "导出" } else { "Export" })
                                        .size(12.5)
                                        .color(p.ink),
                                    |ui| {
                                        if ui
                                            .button(if is_zh {
                                                "导出 EndNote"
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
                                ui.menu_button(
                                    egui::RichText::new(if is_zh { "设状态" } else { "Status" })
                                        .size(12.5)
                                        .color(p.ink),
                                    |ui| {
                                        for (status, key) in [
                                            ("To read", "status_to_read"),
                                            ("Reading", "status_reading"),
                                            ("Read", "status_read"),
                                        ] {
                                            if ui.button(tr(self.language, key)).clicked() {
                                                if let Err(error) = self.batch_set_status(status) {
                                                    self.set_notice(NoticeKind::Error, error);
                                                }
                                                ui.close_menu();
                                            }
                                        }
                                    },
                                );
                                if self.show_trash {
                                    if secondary_button(ui, &p, tr(self.language, "restore_item"))
                                        .clicked()
                                    {
                                        for id in self.selected_ids.clone() {
                                            if let Err(error) = self.restore_from_trash(id) {
                                                self.set_notice(NoticeKind::Error, error);
                                            }
                                        }
                                        self.selected_ids.clear();
                                    }
                                    if danger_button(ui, &p, tr(self.language, "delete_forever"))
                                        .clicked()
                                    {
                                        if let Err(error) = self.request_delete(None) {
                                            self.set_notice(NoticeKind::Error, error);
                                        }
                                    }
                                } else if secondary_button(ui, &p, tr(self.language, "move_trash"))
                                    .clicked()
                                {
                                    if let Err(error) = self.batch_trash() {
                                        self.set_notice(NoticeKind::Error, error);
                                    }
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .small_button("×")
                                            .on_hover_text(if is_zh {
                                                "取消选择"
                                            } else {
                                                "Clear selection"
                                            })
                                            .clicked()
                                        {
                                            self.selected_ids.clear();
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }

                let avail_w = ui.available_width();
                let active_cid = self.selected_collection;
                let any_pending_in_view = active_cid.is_some_and(|cid| {
                    self.papers
                        .iter()
                        .any(|paper| self.ai.pending_ai_links.contains(&(paper.id, cid)))
                });
                let review_w = if any_pending_in_view { 62.0 } else { 0.0 };
                // Reserve the same margins, checkbox and spacing in header and
                // rows. At narrow widths keep the entire record in two lines.
                let compact = avail_w < 645.;
                let free = (avail_w - 110. - 46. - 75. - 68. - review_w).max(220.);
                let [title_w, author_w, year_w, journal_w, status_w, rating_w] =
                    [free * 0.48, free * 0.25, 46., free * 0.27, 75., 68.];
                if !compact {
                    let hdr = egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_min_width((avail_w - 18.).max(0.));
                            ui.horizontal(|ui| {
                                ui.allocate_exact_size(egui::vec2(18., 20.), egui::Sense::hover());
                                for (key, w, center) in [
                                    ("title", title_w, false),
                                    ("authors", author_w, false),
                                    ("year", year_w, true),
                                    ("journal", journal_w, false),
                                    ("status", status_w, true),
                                    ("rating", rating_w, true),
                                ] {
                                    let layout = if center {
                                        egui::Layout::left_to_right(egui::Align::Center)
                                            .with_main_align(egui::Align::Center)
                                    } else {
                                        egui::Layout::left_to_right(egui::Align::Center)
                                    };
                                    ui.allocate_ui_with_layout(egui::vec2(w, 20.), layout, |ui| {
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
                                    });
                                }
                            });
                        });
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
                egui::ScrollArea::vertical()
                    .id_salt("personal_papers")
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
                            let row_inner = egui::Frame::NONE
                                .fill(row_bg)
                                .stroke(row_stroke)
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(8, 7))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.set_min_width((avail_w - 18.).max(0.));
                                        // Keep checkbox OUTSIDE the row click-interact area so it always toggles cleanly!
                                        if ui.checkbox(&mut checked, "").changed() {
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
                                                        status_badge(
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
                                                for (text, width, center) in [
                                                    (&paper.title, title_w, false),
                                                    (&paper.authors, author_w, false),
                                                    (&paper.year, year_w, true),
                                                    (&paper.journal, journal_w, false),
                                                ] {
                                                    let rich = if width == title_w {
                                                        egui::RichText::new(text)
                                                            .strong()
                                                            .size(13.5)
                                                            .color(p.ink)
                                                    } else {
                                                        egui::RichText::new(text)
                                                            .size(12.5)
                                                            .color(p.muted)
                                                    };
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
                                                                egui::Label::new(rich)
                                                                    .truncate()
                                                                    .selectable(false),
                                                            );
                                                        },
                                                    );
                                                }
                                                ui.allocate_ui_with_layout(
                                                    egui::vec2(status_w, 24.),
                                                    egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    )
                                                    .with_main_align(egui::Align::Center),
                                                    |ui| {
                                                        ui.set_min_size(egui::vec2(status_w, 24.));
                                                        ui.set_max_width(status_w);
                                                        status_badge(
                                                            ui,
                                                            &p,
                                                            &paper.reading_status,
                                                            tr(self.language, status),
                                                        );
                                                    },
                                                );
                                                ui.allocate_ui_with_layout(
                                                    egui::vec2(rating_w, 24.),
                                                    egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    )
                                                    .with_main_align(egui::Align::Center),
                                                    |ui| {
                                                        ui.set_min_size(egui::vec2(rating_w, 24.));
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
                                        });
                                        let row_resp = ui.interact(
                                            cells.response.rect,
                                            ui.id().with(("paper_row_click", paper.id)),
                                            egui::Sense::click(),
                                        );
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
                                if self.show_trash {
                                    if ui.button(tr(self.language, "restore_item")).clicked() {
                                        if let Err(error) = self.restore_from_trash(paper.id) {
                                            self.set_notice(NoticeKind::Error, error);
                                        }
                                        ui.close_menu();
                                    }
                                    if ui.button(tr(self.language, "delete_forever")).clicked() {
                                        if let Err(error) = self.request_delete(Some(paper.id)) {
                                            self.set_notice(NoticeKind::Error, error);
                                        }
                                        ui.close_menu();
                                    }
                                } else if ui.button(tr(self.language, "move_trash")).clicked() {
                                    if let Err(error) = self.remove_to_trash(paper.id) {
                                        self.set_notice(NoticeKind::Error, error);
                                    }
                                    ui.close_menu();
                                }
                            });
                            if response.clicked() {
                                row_clicked = true;
                            }
                            if response.double_clicked() {
                                row_double_clicked = true;
                            }
                            if row_clicked {
                                if let Err(error) = self.select_for_edit(Some(paper.clone())) {
                                    self.set_notice(NoticeKind::Error, error);
                                    continue;
                                }
                                self.show_details_panel = true;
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
