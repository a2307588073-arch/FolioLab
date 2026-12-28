use super::*;

impl PaperApp {
    pub(super) fn details_panel(&mut self, ctx: &egui::Context, p: ThemePalette, is_zh: bool) {
        // Right details + EndNote / Word / WordCraft citation studio (collapsible & width-clamped)
        if self.show_details_panel {
            let panel_resp = egui::SidePanel::right("details")
                .resizable(false)
                .exact_width(self.right_panel_width.clamp(240.0, 560.0))
                .frame(
                    egui::Frame::NONE
                        .fill(p.sidebar)
                        .inner_margin(egui::Margin::symmetric(14, 12)),
                )
                .show(ctx, |ui| {
                    self.wallpaper.paint_on_region(
                        ctx,
                        ui.painter(),
                        ui.max_rect().expand2(egui::vec2(14.0, 12.0)),
                        crate::wallpaper::WallpaperRegion::Right,
                        &p,
                        self.dark_mode,
                    );
                    let p = if self
                        .wallpaper
                        .is_active_on(crate::wallpaper::WallpaperRegion::Right)
                    {
                        crate::theme::apply_wallpaper_panel_visuals(ui, &p, self.dark_mode)
                    } else {
                        p
                    };
                    let panel_w = ui.available_width();
                    ui.set_max_width(panel_w);
                    ui.style_mut().spacing.scroll.floating = true;
                    if self.app_mode == AppMode::AskAi {
                        let (paper_key, paper_title, paper_context, pdf_path) =
                            if let Some(paper) = &self.selected {
                                (
                                    format!("paper:{}", paper.id),
                                    paper.title.clone(),
                                    format!(
                                        "标题：{}\n作者：{}\n期刊/会议：{}\n年份：{}\nDOI：{}\n摘要：{}\n笔记：{}",
                                        paper.title,
                                        paper.authors,
                                        paper.journal,
                                        paper.year,
                                        paper.doi,
                                        paper.abstract_text,
                                        paper.notes
                                    ),
                                    (!paper.pdf_path.trim().is_empty())
                                        .then(|| PathBuf::from(&paper.pdf_path)),
                                )
                            } else {
                                ("general".to_owned(), String::new(), String::new(), None)
                            };
                        ui.horizontal(|ui| {
                            section_header(ui, &p, "AI");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .small_button(if is_zh { "收起" } else { "Hide" })
                                    .clicked()
                                {
                                    self.show_details_panel = false;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        self.ask_ai_panel(
                            ui,
                            &p,
                            is_zh,
                            &paper_key,
                            &paper_title,
                            &paper_context,
                            pdf_path,
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                            )
                            .show(ui, |ui| {
                                ui.set_max_width(panel_w);
                                let form_w = (ui.available_width() - 4.0).max(120.0);
                                match self.app_mode {
                                    AppMode::InsertCitation => {
                                        self.citation_panel(ui, p, is_zh, form_w)
                                    }
                                    AppMode::Details => self.paper_form(ui, p, is_zh, form_w),
                                    AppMode::AskAi => {}
                                }
                            });
                    }
                });
            // Smooth zero-snap-back custom drag-resize handle along the left edge of the right panel
            if !self.show_settings_modal && !self.show_update_modal {
                let edge_x = panel_resp.response.rect.left();
                let edge_rect = egui::Rect::from_min_max(
                    egui::pos2(edge_x - 3.0, panel_resp.response.rect.top()),
                    egui::pos2(edge_x + 3.0, panel_resp.response.rect.bottom()),
                );
                egui::Area::new(egui::Id::new("right_panel_resize_handle"))
                    .order(egui::Order::Middle)
                    .fixed_pos(edge_rect.min)
                    .show(ctx, |ui| {
                        let (_, resp) =
                            ui.allocate_exact_size(edge_rect.size(), egui::Sense::drag());
                        if resp.hovered() || resp.dragged() {
                            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                            ui.painter().vline(
                                edge_x,
                                edge_rect.y_range(),
                                egui::Stroke::new(2.0_f32, p.primary),
                            );
                        }
                        if resp.dragged() {
                            self.right_panel_width =
                                (self.right_panel_width - resp.drag_delta().x).clamp(240.0, 560.0);
                        }
                    });
            }
        }
    }

    pub(super) fn paper_form(
        &mut self,
        ui: &mut egui::Ui,
        p: ThemePalette,
        is_zh: bool,
        input_w: f32,
    ) {
        let mut open_pdf = false;
        let mut open_url: Option<String> = None;
        let mut saved_id = None;
        let mut add_annotation = false;
        let mut delete_annotation_id = None;
        ui.horizontal(|ui| {
            section_header(ui, &p, tr(self.language, "details"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(if is_zh { "收起" } else { "Hide" })
                    .clicked()
                {
                    self.show_details_panel = false;
                }
            });
        });
        ui.add_space(6.0);
        let mut trigger_online_search = false;
        let mut summary = None;
        let is_dirty = self.selected_is_dirty();
        if let Some(paper) = &mut self.selected {
            let can_search_online = !self.searching_online
                && (!paper.doi.trim().is_empty()
                    || (!paper.title.trim().is_empty()
                        && !paper.title.trim().eq_ignore_ascii_case("untitled paper")));
            let online_label = if self.searching_online {
                if is_zh {
                    "正在联网检索…"
                } else {
                    "Searching online…"
                }
            } else if is_zh {
                "联网补全信息"
            } else {
                "Fetch Metadata"
            };
            if secondary_button_state(
                ui,
                &p,
                online_label,
                can_search_online,
                Some(if self.searching_online {
                    if is_zh {
                        "正在联网检索中，请稍候"
                    } else {
                        "Search in progress"
                    }
                } else if is_zh {
                    "请先填写标题或 DOI"
                } else {
                    "Enter a title or DOI first"
                }),
            )
            .on_hover_text(if is_zh {
                "按 DOI 或标题联网检索 OpenAlex + Crossref，自动补全作者、期刊、年份、DOI 与摘要"
            } else {
                "Search OpenAlex & Crossref by DOI or title to fill authors, journal, year, DOI & abstract"
            })
            .clicked()
            {
                trigger_online_search = true;
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(tr(self.language, "title"))
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add(egui::TextEdit::singleline(&mut paper.title).desired_width(input_w));
            ui.label(
                egui::RichText::new(tr(self.language, "authors"))
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add(egui::TextEdit::singleline(&mut paper.authors).desired_width(input_w));
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tr(self.language, "year"))
                        .size(12.0)
                        .color(p.muted),
                );
                ui.add(egui::TextEdit::singleline(&mut paper.year).desired_width(48.0));
                ui.label(
                    egui::RichText::new(tr(self.language, "journal"))
                        .size(12.0)
                        .color(p.muted),
                );
                let rem = (ui.available_width() - 6.0).max(60.0);
                ui.add(egui::TextEdit::singleline(&mut paper.journal).desired_width(rem));
            });
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tr(self.language, "doi"))
                        .size(12.0)
                        .color(p.muted),
                );
                let rem = (ui.available_width() - 6.0).max(100.0);
                ui.add(egui::TextEdit::singleline(&mut paper.doi).desired_width(rem));
            });
            egui::CollapsingHeader::new(
                egui::RichText::new(if is_zh {
                    "更多出版信息"
                } else {
                    "Publication details"
                })
                .size(12.0)
                .color(p.muted),
            )
            .id_salt("more_pub_fields")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr(self.language, "volume"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    ui.add(egui::TextEdit::singleline(&mut paper.volume).desired_width(44.0));
                    ui.label(
                        egui::RichText::new(tr(self.language, "issue"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    ui.add(egui::TextEdit::singleline(&mut paper.issue).desired_width(44.0));
                    ui.label(
                        egui::RichText::new(tr(self.language, "pages"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    let rem = (ui.available_width() - 10.0).max(48.0);
                    ui.add(egui::TextEdit::singleline(&mut paper.pages).desired_width(rem));
                });
                let clean_doi = paper
                    .doi
                    .trim()
                    .trim_start_matches("doi:")
                    .trim_start_matches("https://doi.org/")
                    .trim_start_matches("http://doi.org/")
                    .trim();
                let mut verify_url = if !clean_doi.is_empty() {
                    format!("https://doi.org/{clean_doi}")
                } else if !paper.title.trim().is_empty()
                    && !paper.title.trim().eq_ignore_ascii_case("untitled paper")
                {
                    format!(
                        "https://scholar.google.com/scholar?q={}",
                        percent_encode_path(paper.title.trim())
                    )
                } else {
                    String::new()
                };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(if is_zh { "网址" } else { "URL" })
                            .size(12.0)
                            .color(p.muted),
                    );
                    let rem = (ui.available_width() - 72.0).max(80.0);
                    ui.add_enabled(
                        false,
                        egui::TextEdit::singleline(&mut verify_url)
                            .desired_width(rem)
                            .hint_text(if is_zh {
                                "填写 DOI 或标题后自动生成"
                            } else {
                                "Auto-generated from DOI or title"
                            }),
                    );
                    let has_url = !verify_url.is_empty();
                    if secondary_button_state(
                        ui,
                        &p,
                        if is_zh { "打开" } else { "Open" },
                        has_url,
                        Some(if is_zh {
                            "请先填写标题或 DOI"
                        } else {
                            "Enter a title or DOI first"
                        }),
                    )
                    .clicked()
                    {
                        open_url = Some(verify_url.clone());
                    }
                });
            });
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(
                        egui::RichText::new(tr(self.language, "status"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    egui::ComboBox::from_id_salt("reading_status")
                        .selected_text(match paper.reading_status.as_str() {
                            "To read" => tr(self.language, "status_to_read"),
                            "Reading" => tr(self.language, "status_reading"),
                            _ => tr(self.language, "status_read"),
                        })
                        .width(78.0)
                        .show_ui(ui, |ui| {
                            for (status, key) in [
                                ("To read", "status_to_read"),
                                ("Reading", "status_reading"),
                                ("Read", "status_read"),
                            ] {
                                ui.selectable_value(
                                    &mut paper.reading_status,
                                    status.to_owned(),
                                    tr(self.language, key),
                                );
                            }
                        });
                    ui.label(
                        egui::RichText::new(tr(self.language, "rating"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    ui.spacing_mut().item_spacing.x = 1.0;
                    for value in 1..=5 {
                        let filled = paper.rating >= value;
                        if ui
                            .selectable_label(
                                false,
                                egui::RichText::new(if filled { "★" } else { "☆" }).color(
                                    if filled { p.warning } else { p.muted_soft },
                                ),
                            )
                            .clicked()
                        {
                            paper.rating = if paper.rating == value { 0 } else { value };
                        }
                    }
                },
            );
            ui.label(
                egui::RichText::new(tr(self.language, "tags"))
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add(
                egui::TextEdit::singleline(&mut paper.tags)
                    .desired_width(input_w)
                    .hint_text(if is_zh {
                        "多个标签用逗号分隔…"
                    } else {
                        "Comma-separated tags…"
                    }),
            );
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 28.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(
                        egui::RichText::new(tr(self.language, "notes"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    let ready = self.ai.job.is_none()
                        && !self.show_trash
                        && !(paper.title.trim().is_empty()
                            && paper.abstract_text.trim().is_empty()
                            && paper.pdf_path.trim().is_empty());
                    if secondary_button_state(
                        ui,
                        &p,
                        if is_zh {
                            "AI 总结全文"
                        } else {
                            "AI Summarize Full Paper"
                        },
                        ready,
                        Some("请检查论文内容或正在运行的任务"),
                    )
                    .on_hover_text(if is_zh {
                        "读取整篇 PDF 正文，按「设置 -> AI 模型与 API」中的提示词生成总结并追加到笔记"
                    } else {
                        "Read full PDF text and summarize into notes using your custom prompt in Settings"
                    })
                    .clicked()
                    {
                        summary = Some(paper.clone());
                    }
                },
            );
            ui.add(
                egui::TextEdit::multiline(&mut paper.notes)
                    .desired_width(input_w)
                    .desired_rows(4)
                    .hint_text(if is_zh {
                        "记录想法、摘录和后续问题…"
                    } else {
                        "Ideas, quotes, and follow-up questions…"
                    }),
            );
            ui.label(
                egui::RichText::new(tr(self.language, "abstract"))
                    .size(12.0)
                    .color(p.muted),
            );
            egui::Frame::NONE
                .fill(p.surface_input)
                .stroke(egui::Stroke::new(1.0_f32, p.hairline))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width((input_w - 12.0).max(160.0));
                    ui.style_mut().spacing.scroll.floating = true;
                    ui.style_mut().spacing.scroll.bar_width = 5.0;
                    egui::ScrollArea::vertical()
                        .id_salt("abstract_scroll")
                        .max_height(180.0)
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                        )
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut paper.abstract_text)
                                    .frame(false)
                                    .desired_width(ui.available_width())
                                    .desired_rows(7),
                            );
                        });
                });
            ui.collapsing(if is_zh { "合集" } else { "Collections" }, |ui| {
                let cols = self.collections.clone();
                for collection in &cols {
                    let mut member = paper.collection_ids.contains(&collection.id);
                    let label = if let Some(pid) = collection.parent_id {
                        let parent_name = cols
                            .iter()
                            .find(|c| c.id == pid)
                            .map(|c| c.name.as_str())
                            .unwrap_or("");
                        if parent_name.is_empty() || collection.name.starts_with(parent_name) {
                            collection.name.clone()
                        } else {
                            format!("{parent_name} / {}", collection.name)
                        }
                    } else {
                        collection.name.clone()
                    };
                    if ui.checkbox(&mut member, &label).changed() {
                        if member {
                            paper.collection_ids.push(collection.id);
                        } else {
                            paper.collection_ids.retain(|id| *id != collection.id);
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tr(self.language, "page"))
                        .size(12.0)
                        .color(p.muted),
                );
                ui.add(egui::DragValue::new(&mut paper.current_page).range(1..=99999));
                if let Some(last_read) = &paper.last_read_at {
                    ui.label(
                        egui::RichText::new(last_read)
                            .size(11.0)
                            .color(p.muted_soft),
                    );
                }
            });
            ui.collapsing(
                if is_zh {
                    "批注与摘录"
                } else {
                    "Highlights & annotations"
                },
                |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut self.annotation_page).range(1..=99999));
                        let rem = (ui.available_width() - 10.0).max(80.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.annotation_quote)
                                .desired_width(rem)
                                .hint_text(if is_zh { "摘录文字" } else { "Quoted text" }),
                        );
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut self.annotation_note)
                            .desired_width(input_w - 12.0)
                            .desired_rows(2)
                            .hint_text(if is_zh { "批注" } else { "Annotation" }),
                    );
                    let can_add_note = !self.annotation_quote.trim().is_empty()
                        || !self.annotation_note.trim().is_empty();
                    if secondary_button_state(
                        ui,
                        &p,
                        if is_zh {
                            "添加批注"
                        } else {
                            "Add annotation"
                        },
                        can_add_note,
                        Some(if is_zh {
                            "请先输入摘录或批注内容"
                        } else {
                            "Enter a quote or note first"
                        }),
                    )
                    .clicked()
                    {
                        add_annotation = true;
                    }
                    for annotation in self.annotations.clone() {
                        ui.horizontal(|ui| {
                            ui.label(format!("p.{}  {}", annotation.page, annotation.quote));
                            if ui.small_button("×").clicked() {
                                delete_annotation_id = Some(annotation.id);
                            }
                        });
                        if !annotation.note.is_empty() {
                            ui.label(
                                egui::RichText::new(annotation.note)
                                    .size(11.5)
                                    .color(p.muted),
                            );
                        }
                    }
                },
            );
            ui.add_space(6.0);
            ui.separator();
            let mut save_details = false;
            let has_pdf = !paper.pdf_path.trim().is_empty();
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if primary_button_state(
                    ui,
                    &p,
                    tr(self.language, "save"),
                    is_dirty,
                    Some(if is_zh {
                        "当前没有未保存的修改"
                    } else {
                        "No unsaved changes"
                    }),
                    None,
                )
                .clicked()
                {
                    save_details = true;
                }
                if secondary_button_state(
                    ui,
                    &p,
                    tr(self.language, "open_pdf"),
                    has_pdf,
                    Some(if is_zh {
                        "该文献尚未关联 PDF 附件"
                    } else {
                        "No PDF attached"
                    }),
                )
                .clicked()
                {
                    open_pdf = true;
                }
                if has_pdf {
                    let display_loc = if !paper.source_path.trim().is_empty()
                        && Path::new(paper.source_path.trim()).exists()
                    {
                        format!("原文件：{}", paper.source_path)
                    } else {
                        paper.pdf_path.clone()
                    };
                    let folder_btn = secondary_button(
                        ui,
                        &p,
                        if is_zh { "文件位置" } else { "Folder" },
                    )
                    .on_hover_text(if paper.file_hash.is_empty() {
                        display_loc
                    } else {
                        format!("{display_loc}\nSHA-256 · {}", paper.file_hash)
                    });
                    if folder_btn.clicked() {
                        Self::reveal_paper_location(paper);
                    }
                }
            });
            if save_details {
                saved_id = Some(paper.id);
            }
        } else {
            egui::Frame::NONE
                .fill(p.canvas)
                .stroke(egui::Stroke::new(1.0_f32, p.hairline_soft))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(if is_zh {
                            "从左侧文献列表中点击或勾选文献，即可编辑元数据或一键插入 Word / WordCraft。"
                        } else {
                            "Select or check a paper to edit metadata or cite in Word / WordCraft."
                        })
                        .color(p.muted),
                    );
                });
        }
        if let Some(paper) = summary {
            self.summarize(paper);
        }
        if trigger_online_search {
            self.start_online_metadata_search();
        }
        if let Some(id) = saved_id {
            match self.save_selected() {
                Ok(_) => self.set_notice(
                    NoticeKind::Success,
                    if is_zh {
                        "文献详情已保存。"
                    } else {
                        "Paper details saved."
                    },
                ),
                Err(e) => self.set_notice(NoticeKind::Error, e),
            }
            if let Err(e) = self.load_annotations(id) {
                self.set_notice(NoticeKind::Error, e);
            }
        }
        if let Some(url) = open_url {
            match open::that(&url) {
                Ok(_) => self.set_notice(
                    NoticeKind::Success,
                    if is_zh {
                        format!("已在浏览器中打开：{url}")
                    } else {
                        format!("Opened in browser: {url}")
                    },
                ),
                Err(err) => self.set_notice(NoticeKind::Error, format!("无法打开网址：{err}")),
            }
        }
        if add_annotation {
            if let Err(error) = self.add_annotation() {
                self.set_notice(NoticeKind::Error, error);
            }
        }
        if let Some(id) = delete_annotation_id {
            if let Err(error) = self.delete_annotation(id) {
                self.set_notice(NoticeKind::Error, error);
            }
        }
        if open_pdf {
            if let Some(paper) = self.selected.clone() {
                if paper.pdf_path.trim().is_empty() {
                    self.set_notice(
                        NoticeKind::Error,
                        if is_zh {
                            "该文献尚未关联 PDF 附件。"
                        } else {
                            "No PDF file attached to this paper."
                        },
                    );
                } else if let Err(error) = self.open_paper(&paper) {
                    self.set_notice(NoticeKind::Error, format!("无法打开 PDF：{error}"));
                }
            }
        }
    }
}
