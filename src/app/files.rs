use super::*;

#[cfg(windows)]
fn reveal_in_windows_shell(path: &Path) -> bool {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    const COINIT_APARTMENTTHREADED: u32 = 0x2;

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
    }
    #[link(name = "shell32")]
    extern "system" {
        fn ILCreateFromPathW(psz_path: *const u16) -> *mut c_void;
        fn SHOpenFolderAndSelectItems(
            pidl_folder: *const c_void,
            cidl: u32,
            apidl: *const *const c_void,
            dw_flags: u32,
        ) -> i32;
        fn ILFree(pidl: *mut c_void);
    }

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let hr_init = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        let pidl = ILCreateFromPathW(wide.as_ptr());
        let ok = if !pidl.is_null() {
            let hr = SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0);
            ILFree(pidl);
            hr >= 0
        } else {
            false
        };
        if hr_init >= 0 {
            CoUninitialize();
        }
        ok
    }
}

impl PaperApp {
    /// Open OS file manager and highlight/select the paper's original imported file if it still
    /// exists on disk; otherwise open its original folder or fall back to the local vault copy.
    pub(super) fn reveal_paper_location(paper: &Paper) {
        let src = paper.source_path.trim();
        if !src.is_empty() {
            let src_path = Path::new(src);
            if src_path.exists() {
                Self::reveal_in_explorer(src);
                return;
            }
            if let Some(parent) = src_path.parent() {
                if parent.exists() {
                    let _ = open::that(parent);
                    return;
                }
            }
        }
        Self::reveal_in_explorer(&paper.pdf_path);
    }

    /// One-time automatic cleanup for PDFs imported by older versions that prepended
    /// `{12-hex-hash}_` and replaced Unicode characters with `_`.
    pub(super) fn migrate_legacy_pdf_filenames(db: &Connection, data_dir: &Path) {
        let papers_dir = data_dir.join("papers");
        if !papers_dir.exists() {
            return;
        }
        let Ok(mut stmt) =
            db.prepare("SELECT id, title, pdf_path FROM papers WHERE pdf_path != ''")
        else {
            return;
        };
        let rows: Vec<(i64, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .collect();

        for (id, title, pdf_path) in rows {
            let old_path = PathBuf::from(&pdf_path);
            if !old_path.exists() {
                continue;
            }
            let Some(file_name) = old_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            // Detect legacy `{12 lowercase hex chars}_...` prefix
            let bytes = file_name.as_bytes();
            if bytes.len() <= 13
                || bytes[12] != b'_'
                || !bytes[..12]
                    .iter()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
            {
                continue;
            }
            let stripped = file_name[13..].trim_start_matches(['_', ' ']);
            let stem_from_file = Path::new(stripped)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .trim_matches(['_', ' ']);
            let base_stem = if stem_from_file.len() >= 4 {
                stem_from_file.replace('_', " ")
            } else if !title.trim().is_empty() {
                title.trim().to_owned()
            } else {
                continue;
            };
            let clean_stem: String = base_stem
                .chars()
                .map(|c| {
                    if c.is_control()
                        || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                    {
                        ' '
                    } else {
                        c
                    }
                })
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if clean_stem.is_empty() {
                continue;
            }
            // Keep filename reasonably bounded on Windows MAX_PATH
            let bounded_stem: String = clean_stem.chars().take(120).collect();
            let ext = old_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("pdf");
            let parent = old_path.parent().unwrap_or(&papers_dir);
            let mut target = parent.join(format!("{bounded_stem}.{ext}"));
            if target == old_path {
                continue;
            }
            let mut n = 2usize;
            while target.exists() {
                target = parent.join(format!("{bounded_stem} ({n}).{ext}"));
                n += 1;
            }
            if fs::rename(&old_path, &target).is_ok() {
                let _ = db.execute(
                    "UPDATE papers SET pdf_path = ?1 WHERE id = ?2",
                    params![target.to_string_lossy(), id],
                );
            }
        }
    }

    /// Open OS file manager asynchronously via native Win32 Shell API (`SHOpenFolderAndSelectItems`)
    /// so it opens instantaneously with zero lag, normal window placement, and exact file selection.
    pub(super) fn reveal_in_explorer(path: &str) {
        let trimmed = path.trim().trim_start_matches(r"\\?\");
        if trimmed.is_empty() {
            return;
        }
        let owned = trimmed.to_owned();
        std::thread::spawn(move || {
            let p = Path::new(&owned);
            #[cfg(windows)]
            {
                if p.exists() && reveal_in_windows_shell(p) {
                    return;
                }
            }
            if let Some(parent) = p.parent() {
                if parent.exists() {
                    let _ = open::that(parent);
                }
            }
        });
    }

    pub(super) fn import_pdfs(&mut self) {
        let Some(files) = rfd::FileDialog::new()
            .add_filter("PDF documents", &["pdf"])
            .set_title(tr(self.language, "import_picker"))
            .pick_files()
        else {
            return;
        };

        self.queue_import(files);
    }

    pub(super) fn queue_import(&mut self, files: Vec<PathBuf>) {
        if self.import_rx.is_some() {
            self.set_notice(NoticeKind::Info, "PDF 正在导入，请稍后再添加。");
            return;
        }
        let (tx, rx) = mpsc::channel();
        let dir = self.data_dir.clone();
        let collection = self.selected_collection;
        self.import_rx = Some(rx);
        self.set_notice(
            NoticeKind::Info,
            format!("正在导入 {} 篇 PDF…", files.len()),
        );
        std::thread::spawn(move || {
            let _ = tx.send(Self::import_batch(&dir, collection, files));
        });
    }

    pub(super) fn poll_import(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.import_rx else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
                return;
            }
            Err(_) => Err("PDF 导入线程意外退出。".to_owned()),
        };
        self.import_rx = None;
        match self.reload().and(result) {
            Ok(msg) => self.set_notice(NoticeKind::Success, msg),
            Err(msg) => self.set_notice(NoticeKind::Error, msg),
        }
    }

    fn import_batch(
        data_dir: &Path,
        collection: Option<i64>,
        files: Vec<PathBuf>,
    ) -> Result<String, String> {
        let db = Connection::open(data_dir.join("library.sqlite3")).map_err(|e| e.to_string())?;
        db.execute_batch("PRAGMA foreign_keys=ON;")
            .map_err(|e| e.to_string())?;
        let mut added = 0;
        let mut skipped = 0;
        let mut errors = Vec::new();
        for source in files {
            match Self::import_one_pdf(&db, data_dir, collection, &source, None) {
                Ok(true) => added += 1,
                Ok(false) => skipped += 1,
                Err(e) => errors.push(format!("{}: {e}", source.display())),
            }
        }
        let result = format!("已导入 {added} 篇，跳过 {skipped} 篇重复文献。");
        if errors.is_empty() {
            Ok(result)
        } else {
            Err(format!("{result} {}", errors.join(" | ")))
        }
    }

    pub(super) fn import_one_pdf(
        db: &Connection,
        data_dir: &Path,
        collection: Option<i64>,
        source: &Path,
        group_meta: Option<&crate::models::GroupPaper>,
    ) -> Result<bool, String> {
        let hash = pdf_tools::file_hash(source)?;
        let exists: Option<i64> = db
            .query_row(
                "SELECT id FROM papers WHERE file_hash = ?1",
                [&hash],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(id) = exists {
            if let (Some(target), Some(_)) = (collection, group_meta) {
                return db
                    .execute(
                        "INSERT OR IGNORE INTO paper_collections(paper_id,collection_id)
                    SELECT id,?2 FROM papers WHERE id=?1 AND deleted_at IS NULL",
                        params![id, target],
                    )
                    .map(|n| n > 0)
                    .map_err(|e| e.to_string());
            }
            return Ok(false);
        }

        let filename = source
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("paper.pdf");
        // Preserve Unicode / Chinese characters and clean spaces; only strip OS-illegal path chars.
        let clean_name: String = filename
            .chars()
            .map(|c| {
                if c.is_control()
                    || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                {
                    '_'
                } else {
                    c
                }
            })
            .collect::<String>()
            .trim()
            .to_owned();
        let clean_name = if clean_name.is_empty() {
            "paper.pdf".to_owned()
        } else {
            clean_name
        };
        let papers_dir = data_dir.join("papers");
        let mut stored = papers_dir.join(&clean_name);
        if stored.exists() {
            let stem = Path::new(&clean_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("paper");
            let ext = Path::new(&clean_name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("pdf");
            let mut n = 2usize;
            while stored.exists() {
                stored = papers_dir.join(format!("{stem} ({n}).{ext}"));
                n += 1;
            }
        }
        fs::copy(source, &stored).map_err(|e| e.to_string())?;
        let fallback_title = source
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Untitled paper");
        let extracted = pdf_tools::extract_text(&stored, 2_000_000);
        let mut scanned = pdf_tools::scan_pdf_metadata(&stored, extracted.as_deref());
        if let Some(meta) = group_meta {
            for (value, slot) in [
                (&meta.title, &mut scanned.title),
                (&meta.authors, &mut scanned.authors),
                (&meta.year, &mut scanned.year),
                (&meta.journal, &mut scanned.journal),
                (&meta.doi, &mut scanned.doi),
                (&meta.abstract_text, &mut scanned.abstract_text),
            ] {
                if !value.trim().is_empty() {
                    *slot = Some(value.clone());
                }
            }
        }
        let title = scanned.title.as_deref().unwrap_or(fallback_title);
        let authors = scanned.authors.as_deref().unwrap_or("");
        let year = scanned.year.as_deref().unwrap_or("");
        let journal = scanned.journal.as_deref().unwrap_or("");
        let doi = scanned.doi.as_deref().unwrap_or("");
        let abstract_text = scanned.abstract_text.as_deref().unwrap_or("");

        let source_path_str = source
            .canonicalize()
            .unwrap_or_else(|_| source.to_path_buf())
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
        tx.execute(
                "INSERT INTO papers (title, authors, year, journal, doi, abstract_text, pdf_path, source_path, file_hash, full_text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    title,
                    authors,
                    year,
                    journal,
                    doi,
                    abstract_text,
                    stored.to_string_lossy(),
                    source_path_str,
                    hash,
                    extracted.as_deref().unwrap_or("")
                ],
            )
            .map_err(|e| e.to_string())?;
        let paper_id = tx.last_insert_rowid();
        if let Some(collection_id) = collection {
            tx.execute(
                "INSERT OR IGNORE INTO paper_collections (paper_id, collection_id) VALUES (?1, ?2)",
                params![paper_id, collection_id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(true)
    }

    pub(super) fn export_bibliography(&mut self, ris: bool) {
        let extension = if ris { "ris" } else { "bib" };
        let name = if ris { "papers.ris" } else { "papers.bib" };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(name)
            .add_filter(extension.to_uppercase(), &[extension])
            .save_file()
        else {
            return;
        };
        let result = {
            let mut output = String::new();
            for paper in &self.papers {
                let citation = if ris {
                    ris_for(paper)
                } else {
                    bibtex_for(paper)
                };
                output.push_str(&citation);
            }
            fs::write(&path, output).map_err(|e| e.to_string())
        };
        self.notice = result
            .map(|_| format!("Exported {} entries.", self.papers.len()))
            .unwrap_or_else(|error| format!("Export failed: {error}"));
    }

    pub(super) fn export_csv(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("papers.csv")
            .add_filter("CSV", &["csv"])
            .save_file()
        else {
            return;
        };
        match self.write_csv(&path) {
            Ok(()) => self.notice = format!("Exported {} visible paper(s).", self.papers.len()),
            Err(e) => self.notice = format!("CSV export failed: {e}"),
        }
    }

    pub(super) fn export_selected_csv(&mut self) {
        if self.selected_ids.is_empty() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("selected-papers.csv")
            .add_filter("CSV", &["csv"])
            .save_file()
        else {
            return;
        };
        let selected: Vec<Paper> = self
            .papers
            .iter()
            .filter(|paper| self.selected_ids.contains(&paper.id))
            .cloned()
            .collect();
        let result = write_csv_rows(&path, &selected);
        self.notice = result
            .map(|_| format!("Exported {} selected papers.", selected.len()))
            .unwrap_or_else(|error| format!("CSV export failed: {error}"));
    }

    pub(super) fn write_csv(&self, path: &Path) -> Result<(), String> {
        write_csv_rows(path, &self.papers)
    }

    pub(super) fn import_endnote_or_ris_dialog(&mut self) {
        let Some(files) = rfd::FileDialog::new()
            .set_title(if self.language == Language::Chinese {
                "导入 EndNote / RIS 文献文件"
            } else {
                "Import EndNote / RIS references"
            })
            .add_filter("EndNote / RIS", &["enw", "ris", "xml"])
            .pick_files()
        else {
            return;
        };
        let mut imported = 0usize;
        for path in files {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("ris");
            let Ok(content) = fs::read_to_string(&path) else {
                self.notice = format!("Could not read {}", path.display());
                continue;
            };
            let parsed = parse_endnote_or_ris(&content, ext);
            for paper in parsed {
                let inserted = self.db.execute(
                    "INSERT INTO papers (title, authors, year, journal, doi, abstract_text, volume, issue, pages, reading_status, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'To read', CURRENT_TIMESTAMP)",
                    params![
                        paper.title,
                        paper.authors,
                        paper.year,
                        paper.journal,
                        paper.doi,
                        paper.abstract_text,
                        paper.volume,
                        paper.issue,
                        paper.pages
                    ],
                );
                if inserted.is_ok() {
                    let paper_id = self.db.last_insert_rowid();
                    if let Some(collection_id) = self.selected_collection {
                        let _ = self.db.execute(
                            "INSERT OR IGNORE INTO paper_collections (paper_id, collection_id) VALUES (?1, ?2)",
                            params![paper_id, collection_id],
                        );
                    }
                    for tag in paper
                        .tags
                        .split(',')
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                    {
                        let _ = self
                            .db
                            .execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", [tag]);
                        if let Ok(tag_id) =
                            self.db
                                .query_row("SELECT id FROM tags WHERE name=?1", [tag], |row| {
                                    row.get::<_, i64>(0)
                                })
                        {
                            let _ = self.db.execute(
                                "INSERT OR IGNORE INTO paper_tags (paper_id, tag_id) VALUES (?1, ?2)",
                                params![paper_id, tag_id],
                            );
                        }
                    }
                    imported += 1;
                }
            }
        }
        if let Err(error) = self.reload() {
            self.notice = error;
        } else {
            self.notice = if self.language == Language::Chinese {
                format!("已从 EndNote/RIS 导入 {imported} 篇文献。")
            } else {
                format!("Imported {imported} reference(s) from EndNote/RIS.")
            };
        }
    }

    pub(super) fn export_endnote_enw(&mut self, papers: &[Paper]) {
        if papers.is_empty() {
            self.notice = if self.language == Language::Chinese {
                "没有可导出的文献。"
            } else {
                "No papers to export."
            }
            .to_owned();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("papers.enw")
            .add_filter("EndNote Tagged", &["enw"])
            .save_file()
        else {
            return;
        };
        let mut out = String::new();
        for paper in papers {
            out.push_str(&endnote_enw_for(paper));
        }
        self.notice = fs::write(&path, out)
            .map(|_| {
                if self.language == Language::Chinese {
                    format!("已导出 {} 篇 EndNote (.enw) 文献。", papers.len())
                } else {
                    format!("Exported {} EndNote (.enw) entries.", papers.len())
                }
            })
            .unwrap_or_else(|e| format!("Export failed: {e}"));
    }

    pub(super) fn export_endnote_xml(&mut self, papers: &[Paper]) {
        if papers.is_empty() {
            self.notice = if self.language == Language::Chinese {
                "没有可导出的文献。"
            } else {
                "No papers to export."
            }
            .to_owned();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("endnote_library.xml")
            .add_filter("EndNote XML", &["xml"])
            .save_file()
        else {
            return;
        };
        let xml = endnote_xml_for_papers(papers);
        self.notice = fs::write(&path, xml)
            .map(|_| {
                if self.language == Language::Chinese {
                    format!("已导出 {} 篇 EndNote XML 文献。", papers.len())
                } else {
                    format!("Exported {} EndNote XML entries.", papers.len())
                }
            })
            .unwrap_or_else(|e| format!("Export failed: {e}"));
    }

    pub(super) fn export_word_sources_xml(&mut self, papers: &[Paper]) {
        if papers.is_empty() {
            self.notice = if self.language == Language::Chinese {
                "没有可导出的文献。"
            } else {
                "No papers to export."
            }
            .to_owned();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("Sources.xml")
            .add_filter("Word Sources XML", &["xml"])
            .save_file()
        else {
            return;
        };
        let xml = word_sources_xml(papers);
        self.notice = fs::write(&path, xml)
            .map(|_| {
                if self.language == Language::Chinese {
                    format!(
                        "已导出 Word / WordCraft 原生 Sources.xml（{} 篇）。",
                        papers.len()
                    )
                } else {
                    format!(
                        "Exported Word / WordCraft Sources.xml ({} entries).",
                        papers.len()
                    )
                }
            })
            .unwrap_or_else(|e| format!("Export failed: {e}"));
    }
}
