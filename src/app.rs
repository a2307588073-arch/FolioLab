use crate::citations::{bibtex_for, ris_for, write_csv_rows};
use crate::i18n::{text as tr, Language};
use crate::icons::{icon_button, paint_icon, Icon};
use crate::models::{Annotation, Collection, Paper, SortOrder, Tag};
use crate::theme::{
    apply_theme, citation_preview_box, clean_checkbox, danger_button, primary_button,
    primary_button_state, secondary_button, secondary_button_state, section_header,
    sidebar_footer_item, sidebar_nav_item, status_badge,
};
use crate::word_bridge::{
    endnote_enw_for, endnote_temp_citation, endnote_xml_for_papers, format_reference,
    insert_into_active_ms_word, insert_into_wordcraft, is_wordcraft_gui_running, normalize_doc_key,
    open_in_wordcraft, parse_endnote_or_ris, plan_citations, word_sources_xml, wordcraft_cli_path,
    CitationStyle, InsertResult, MsWordInsertMode, WordCraftOptions, WordCraftPlacement,
    DEFAULT_WORDCRAFT_DIR,
};
use eframe::egui;
use rusqlite::{params, Connection, OptionalExtension};

use std::collections::{HashMap, HashSet};
use std::fs;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use crate::theme::ThemePalette;
use crate::{database, pdf_tools};

mod citation;
mod coreading;
mod files;
mod intelligence;
mod lan;
mod library;
mod maintenance;
#[cfg(test)]
mod metadata_tests;
mod reading;
#[cfg(test)]
mod tests;
mod transfers;
#[path = "ui/mod.rs"]
mod ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoticeKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppMode {
    InsertCitation,
    Details,
    AskAi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsTab {
    General,
    Reader,
    Profile,
    WordCraft,
    EndNote,
    Ai,
    Storage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetEngine {
    WordCraft,
    MsWord,
}

#[derive(Clone, Debug)]
struct CitationHistoryItem {
    doc_name: String,
    citation_text: String,
    style: String,
    superscript: bool,
    created_at: String,
}

#[derive(Clone, Debug, Default)]
struct LibraryCounts {
    all: usize,
    recent: usize,
    to_read: usize,
    reading: usize,
    read: usize,
    duplicates: usize,
    trash: usize,
    collections: HashMap<i64, usize>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct PaperTableColumns {
    pub show_authors: bool,
    pub show_year: bool,
    pub show_journal: bool,
    pub show_status: bool,
    pub show_rating: bool,
    pub authors_w: f32,
    pub year_w: f32,
    pub journal_w: f32,
    pub status_w: f32,
    pub rating_w: f32,
}

impl Default for PaperTableColumns {
    fn default() -> Self {
        Self {
            show_authors: true,
            show_year: true,
            show_journal: true,
            show_status: true,
            show_rating: false,
            authors_w: 145.0,
            year_w: 48.0,
            journal_w: 165.0,
            status_w: 72.0,
            rating_w: 64.0,
        }
    }
}

pub(crate) struct PaperApp {
    db: Connection,
    data_dir: PathBuf,
    maintenance: Option<maintenance::Task>,
    identity: crate::models::UserIdentity,
    identity_draft: Option<crate::models::UserIdentity>,
    reader: Option<reading::Reading>,
    reader_tabs_left: Vec<reading::Reading>,
    reader_tabs_right: Vec<reading::Reading>,
    reader_hidden: bool,
    open_rx: Option<Receiver<Result<Paper, String>>>,
    ai: intelligence::Intelligence,
    lan: lan::Lan,
    groups: Vec<crate::models::GroupInfo>,
    papers: Vec<Paper>,
    collections: Vec<Collection>,
    selected_collection: Option<i64>,
    selected: Option<Paper>,
    search: String,
    loaded_search: String,
    loaded_collection: Option<i64>,
    loaded_status_filter: Option<String>,
    loaded_sort_order: SortOrder,
    loaded_trash: bool,
    loaded_recent: bool,
    loaded_duplicates: bool,
    new_collection: String,
    notice: String,
    status_filter: Option<String>,
    sort_order: SortOrder,
    language: Language,
    selected_ids: HashSet<i64>,
    show_trash: bool,
    show_recent: bool,
    show_duplicates: bool,
    new_collection_name: String,
    rename_collection_id: Option<i64>,
    expanded_collections: HashSet<i64>,
    new_subcollection_parent: Option<i64>,
    new_subcollection_name: String,
    wallpaper: crate::wallpaper::WallpaperEngine,
    update_rx: Option<Receiver<(bool, Result<crate::updater::ReleaseInfo, String>)>>,
    update_checking: bool,
    available_update: Option<crate::updater::ReleaseInfo>,
    show_update_modal: bool,
    dismissed_update_tag: String,
    update_dl_rx: Option<mpsc::Receiver<crate::updater::UpdateDownloadEvent>>,
    update_downloading: bool,
    update_dl_progress: (u64, Option<u64>),
    update_dl_error: Option<String>,
    restore_confirmation: bool,
    annotations: Vec<Annotation>,
    annotation_page: i64,
    annotation_quote: String,
    annotation_note: String,
    delete_confirmation: bool,
    delete_target: Option<i64>,
    tags: Vec<Tag>,
    tag_filter: Option<String>,
    loaded_tag_filter: Option<String>,
    rename_tag_id: Option<i64>,
    rename_tag_name: String,
    rename_paper_id: Option<i64>,
    rename_paper_title: String,
    rename_paper_focus_pending: bool,
    dark_mode: bool,
    app_mode: AppMode,
    target_engine: TargetEngine,
    show_details_panel: bool,
    sidebar_collapsed: bool,
    left_sidebar_width: f32,
    right_panel_width: f32,
    table_columns: PaperTableColumns,
    sidebar_library_open: bool,
    sidebar_groups_open: bool,
    sidebar_collections_open: bool,
    sidebar_tags_open: bool,
    show_settings_modal: bool,
    settings_tab: SettingsTab,
    settings_search: String,
    counts: LibraryCounts,
    notice_kind: NoticeKind,
    notice_expires_at: Option<Instant>,
    citation_style: CitationStyle,
    wordcraft_dir: String,
    wordcraft_target_docx: String,
    recent_docs: Vec<String>,
    wordcraft_placement: WordCraftPlacement,
    wordcraft_marker: String,
    citation_superscript: bool,
    wordcraft_include_bib: bool,
    wordcraft_open_after: bool,
    ms_word_mode: MsWordInsertMode,
    import_rx: Option<Receiver<Result<String, String>>>,
    word_status: citation::WordStatus,
    inserting: bool,
    insert_rx: Option<Receiver<Result<InsertResult, String>>>,
    searching_online: bool,
    online_rx: Option<Receiver<(i64, Result<pdf_tools::ScannedMetadata, String>)>>,
    citation_history: Vec<CitationHistoryItem>,
    reader_prefs: crate::reader::ReaderPrefs,
    applied_theme_mode: Option<bool>,
    applied_window_title: String,
}

impl PaperApp {
    pub(crate) fn new() -> Result<Self, String> {
        // Separate profiles allow a host and peer on the same computer.
        let data_dir = std::env::var_os("LPV_DATA_DIR")
            .filter(|root| !root.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                dirs::data_local_dir()
                    .unwrap_or_else(|| {
                        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                    })
                    .join("LocalPaperVault")
            });
        Self::open_library(data_dir)
    }

    fn open_library(data_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(data_dir.join("papers")).map_err(|e| e.to_string())?;
        let db = Connection::open(data_dir.join("library.sqlite3")).map_err(|e| e.to_string())?;
        database::initialize(&db)?;
        crate::updater::cleanup_stale_update_files();
        Self::migrate_legacy_pdf_filenames(&db, &data_dir);

        let mut app = Self {
            identity: database::identity(&db)?,
            identity_draft: None,
            reader: None,
            reader_tabs_left: Vec::new(),
            reader_tabs_right: Vec::new(),
            reader_hidden: false,
            open_rx: None,
            ai: intelligence::Intelligence::load(&db),
            lan: lan::Lan::default(),
            groups: database::groups(&db)?,
            db,
            data_dir,
            maintenance: None,
            papers: Vec::new(),
            collections: Vec::new(),
            selected_collection: None,
            selected: None,
            search: String::new(),
            loaded_search: String::new(),
            loaded_collection: None,
            loaded_status_filter: None,
            loaded_sort_order: SortOrder::RecentlyAdded,
            loaded_trash: false,
            loaded_recent: false,
            loaded_duplicates: false,
            new_collection: String::new(),
            notice: String::new(),
            status_filter: None,
            sort_order: SortOrder::RecentlyAdded,
            language: Language::Chinese,
            selected_ids: HashSet::new(),
            show_trash: false,
            show_recent: false,
            show_duplicates: false,
            new_collection_name: String::new(),
            rename_collection_id: None,
            expanded_collections: HashSet::new(),
            new_subcollection_parent: None,
            new_subcollection_name: String::new(),
            wallpaper: crate::wallpaper::WallpaperEngine::default(),
            update_rx: None,
            update_checking: false,
            available_update: None,
            show_update_modal: false,
            dismissed_update_tag: String::new(),
            update_dl_rx: None,
            update_downloading: false,
            update_dl_progress: (0, None),
            update_dl_error: None,
            restore_confirmation: false,
            annotations: Vec::new(),
            annotation_page: 1,
            annotation_quote: String::new(),
            annotation_note: String::new(),
            delete_confirmation: false,
            delete_target: None,
            tags: Vec::new(),
            tag_filter: None,
            loaded_tag_filter: None,
            rename_tag_id: None,
            rename_tag_name: String::new(),
            rename_paper_id: None,
            rename_paper_title: String::new(),
            rename_paper_focus_pending: false,
            dark_mode: false,
            applied_theme_mode: None,
            applied_window_title: String::new(),
            app_mode: AppMode::Details,
            target_engine: TargetEngine::MsWord,
            show_details_panel: true,
            sidebar_collapsed: false,
            left_sidebar_width: 232.0,
            right_panel_width: 345.0,
            table_columns: PaperTableColumns::default(),
            sidebar_library_open: true,
            sidebar_groups_open: true,
            sidebar_collections_open: true,
            sidebar_tags_open: true,
            show_settings_modal: false,
            settings_tab: SettingsTab::General,
            settings_search: String::new(),
            counts: LibraryCounts::default(),
            notice_kind: NoticeKind::Info,
            notice_expires_at: None,
            citation_style: CitationStyle::GbT7714,
            wordcraft_dir: DEFAULT_WORDCRAFT_DIR.to_owned(),
            wordcraft_target_docx: String::new(),
            recent_docs: Vec::new(),
            wordcraft_placement: WordCraftPlacement::BeforeBibliography,
            wordcraft_marker: "{{cite}}".to_owned(),
            citation_superscript: false,
            wordcraft_include_bib: true,
            wordcraft_open_after: true,
            ms_word_mode: MsWordInsertMode::MergedCitation,
            import_rx: None,
            word_status: citation::WordStatus::default(),
            inserting: false,
            insert_rx: None,
            searching_online: false,
            online_rx: None,
            citation_history: Vec::new(),
            reader_prefs: crate::reader::ReaderPrefs::default(),
        };
        app.load_prefs();
        app.load_citation_history();
        app.reload()?;
        if app.selected.is_none() {
            if let Some(first) = app.papers.first().cloned() {
                let first_id = first.id;
                app.annotation_page = first.current_page.max(1);
                app.selected = Some(first);
                let _ = app.load_annotations(first_id);
            }
        }
        app.resume_groups();
        #[cfg(not(test))]
        app.check_for_updates(false);
        Ok(app)
    }

    fn get_pref(&self, key: &str) -> Option<String> {
        self.db
            .query_row("SELECT value FROM app_prefs WHERE key=?1", [key], |row| {
                row.get::<_, String>(0)
            })
            .optional()
            .ok()
            .flatten()
    }

    fn set_pref(&self, key: &str, value: &str) {
        let _ = self.db.execute(
            "INSERT INTO app_prefs (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        );
    }

    fn load_prefs(&mut self) {
        self.dark_mode = self.get_pref("dark_mode").as_deref() == Some("1");
        if let Some(lang) = self.get_pref("language") {
            self.language = if lang == "en" {
                Language::English
            } else {
                Language::Chinese
            };
        }
        if let Some(style) = self.get_pref("citation_style") {
            self.citation_style = CitationStyle::from_key(&style);
        }
        if let Some(sup) = self.get_pref("citation_superscript") {
            self.citation_superscript = sup == "1" || sup == "true";
        }
        if let Some(dir) = self.get_pref("wordcraft_dir") {
            if !dir.trim().is_empty() {
                self.wordcraft_dir = dir;
            }
        }
        if let Some(doc) = self.get_pref("wordcraft_target_docx") {
            self.wordcraft_target_docx = doc;
        }
        if let Some(engine) = self.get_pref("target_engine") {
            self.target_engine = if engine == "msword" {
                TargetEngine::MsWord
            } else {
                TargetEngine::WordCraft
            };
        }
        if let Some(recent) = self.get_pref("recent_docs") {
            self.recent_docs = recent
                .split('|')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if let Some(raw) = self.get_pref("reader_prefs") {
            if let Ok(rp) = serde_json::from_str::<crate::reader::ReaderPrefs>(&raw) {
                self.reader_prefs = rp.migrate();
            }
        }
        if let Some(mode) = self.get_pref("wallpaper_mode") {
            self.wallpaper.mode = crate::wallpaper::WallpaperMode::from_str(&mode);
        }
        if let Some(path) = self.get_pref("wallpaper_path") {
            self.wallpaper.image_path = path;
        }
        if let Some(op) = self.get_pref("wallpaper_opacity").and_then(|s| s.parse::<f32>().ok()) {
            self.wallpaper.opacity = op.clamp(0.05, 0.55);
        }
        if let Some(v) = self.get_pref("wallpaper_left") {
            self.wallpaper.apply_left = v == "1";
        }
        if let Some(v) = self.get_pref("wallpaper_center") {
            self.wallpaper.apply_center = v == "1";
        }
        if let Some(v) = self.get_pref("wallpaper_right") {
            self.wallpaper.apply_right = v == "1";
        }
        if let Some(tag) = self.get_pref("dismissed_update_tag") {
            self.dismissed_update_tag = tag;
        }
        if let Some(raw) = self.get_pref("table_columns") {
            if let Ok(cols) = serde_json::from_str::<PaperTableColumns>(&raw) {
                self.table_columns = cols;
            }
        }
    }

    fn save_prefs(&self) {
        self.set_pref("dark_mode", if self.dark_mode { "1" } else { "0" });
        self.set_pref(
            "language",
            if self.language == Language::Chinese {
                "zh"
            } else {
                "en"
            },
        );
        self.set_pref("citation_style", self.citation_style.to_key());
        self.set_pref(
            "citation_superscript",
            if self.citation_superscript { "1" } else { "0" },
        );
        self.set_pref("wordcraft_dir", &self.wordcraft_dir);
        self.set_pref("wordcraft_target_docx", &self.wordcraft_target_docx);
        self.set_pref(
            "target_engine",
            match self.target_engine {
                TargetEngine::WordCraft => "wordcraft",
                TargetEngine::MsWord => "msword",
            },
        );
        self.set_pref("recent_docs", &self.recent_docs.join("|"));
        if let Ok(json) = serde_json::to_string(&self.reader_prefs) {
            self.set_pref("reader_prefs", &json);
        }
        self.set_pref("wallpaper_mode", self.wallpaper.mode.as_str());
        self.set_pref("wallpaper_path", &self.wallpaper.image_path);
        self.set_pref("wallpaper_opacity", &format!("{:.3}", self.wallpaper.opacity));
        self.set_pref("wallpaper_left", if self.wallpaper.apply_left { "1" } else { "0" });
        self.set_pref("wallpaper_center", if self.wallpaper.apply_center { "1" } else { "0" });
        self.set_pref("wallpaper_right", if self.wallpaper.apply_right { "1" } else { "0" });
        self.set_pref("dismissed_update_tag", &self.dismissed_update_tag);
        if let Ok(json) = serde_json::to_string(&self.table_columns) {
            self.set_pref("table_columns", &json);
        }
    }

    pub(super) fn check_for_updates(&mut self, manual: bool) {
        if self.update_checking {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.update_checking = true;
        self.update_rx = Some(rx);
        if manual {
            self.set_notice(
                NoticeKind::Info,
                if self.language == Language::Chinese {
                    "正在检查 GitHub 最新版本…"
                } else {
                    "Checking GitHub for updates…"
                },
            );
        }
        std::thread::spawn(move || {
            let res = crate::updater::fetch_latest_release();
            let _ = tx.send((manual, res));
        });
    }

    pub(super) fn start_in_app_update(&mut self, info: &crate::updater::ReleaseInfo) {
        if self.update_downloading {
            return;
        }
        let Some(url) = info.asset_url.clone().filter(|u| !u.trim().is_empty()) else {
            let _ = open::that(&info.html_url);
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.update_downloading = true;
        self.update_dl_progress = (0, None);
        self.update_dl_error = None;
        self.update_dl_rx = Some(rx);
        std::thread::spawn(move || {
            crate::updater::download_update_exe(&url, tx);
        });
    }

    pub(super) fn poll_update(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.update_dl_rx {
            let mut finished = false;
            loop {
                match rx.try_recv() {
                    Ok(crate::updater::UpdateDownloadEvent::Progress { downloaded, total }) => {
                        self.update_dl_progress = (downloaded, total);
                    }
                    Ok(crate::updater::UpdateDownloadEvent::ReadyToRestart(tmp_exe)) => {
                        finished = true;
                        self.update_downloading = false;
                        match crate::updater::apply_update_and_relaunch(&tmp_exe) {
                            Ok(()) => {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                std::process::exit(0);
                            }
                            Err(err) => {
                                self.update_dl_error = Some(err);
                            }
                        }
                        break;
                    }
                    Ok(crate::updater::UpdateDownloadEvent::Error(err)) => {
                        finished = true;
                        self.update_downloading = false;
                        self.update_dl_error = Some(err);
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(60));
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        self.update_downloading = false;
                        break;
                    }
                }
            }
            if finished {
                self.update_dl_rx = None;
            }
        }
        let Some(rx) = &self.update_rx else {
            return;
        };
        match rx.try_recv() {
            Ok((manual, result)) => {
                self.update_checking = false;
                self.update_rx = None;
                let current = env!("CARGO_PKG_VERSION");
                match result {
                    Ok(info) => {
                        if crate::updater::is_newer_version(current, &info.tag_name) {
                            let should_popup = manual || info.tag_name != self.dismissed_update_tag;
                            self.available_update = Some(info.clone());
                            if should_popup {
                                self.show_update_modal = true;
                            }
                            if manual {
                                self.set_notice(
                                    NoticeKind::Success,
                                    format!("发现新版本 {}！", info.tag_name),
                                );
                            }
                        } else if manual {
                            self.set_notice(
                                NoticeKind::Success,
                                if self.language == Language::Chinese {
                                    format!("当前已是最新版本（v{current}）。")
                                } else {
                                    format!("You are up to date (v{current}).")
                                },
                            );
                        }
                    }
                    Err(err) => {
                        if manual {
                            self.set_notice(NoticeKind::Error, err);
                        }
                    }
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(_) => {
                self.update_checking = false;
                self.update_rx = None;
            }
        }
    }

    fn set_notice(&mut self, kind: NoticeKind, message: impl Into<String>) {
        self.notice_kind = kind;
        self.notice = message.into();
        self.notice_expires_at = if kind == NoticeKind::Success {
            Some(Instant::now() + Duration::from_secs(5))
        } else {
            None
        };
    }

    fn start_online_metadata_search(&mut self) {
        if self.searching_online {
            return;
        }
        let Some(paper) = self.selected.clone() else {
            self.set_notice(
                NoticeKind::Error,
                if self.language == Language::Chinese {
                    "请先选择一篇文献。"
                } else {
                    "Select a paper first."
                },
            );
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.searching_online = true;
        self.online_rx = Some(rx);
        self.set_notice(
            NoticeKind::Info,
            if self.language == Language::Chinese {
                "正在联网检索作者、期刊、年份与摘要…"
            } else {
                "Searching OpenAlex & Crossref for metadata & abstract…"
            },
        );
        let paper_id = paper.id;
        let title = paper.title;
        let doi = paper.doi;
        let current_journal = paper.journal;
        let pdf_path = (!paper.pdf_path.trim().is_empty()).then(|| PathBuf::from(&paper.pdf_path));
        std::thread::spawn(move || {
            let res = pdf_tools::fetch_online_metadata(
                &title,
                &doi,
                &current_journal,
                pdf_path.as_deref(),
            );
            let _ = tx.send((paper_id, res));
        });
    }

    fn apply_online_metadata(&mut self, paper_id: i64, meta: pdf_tools::ScannedMetadata) {
        if let Some(paper) = self.selected.as_mut().filter(|p| p.id == paper_id) {
            if let Some(t) = meta.title {
                let cleaned = pdf_tools::clean_metadata_title(&t);
                if !cleaned.is_empty() {
                    paper.title = cleaned;
                }
            }
            if let Some(v) = meta.authors {
                paper.authors = v;
            }
            if let Some(v) = meta.year {
                paper.year = v;
            }
            if let Some(v) = meta.journal {
                paper.journal = v;
            }
            if let Some(v) = meta.volume {
                paper.volume = v;
            }
            if let Some(v) = meta.issue {
                paper.issue = v;
            }
            if let Some(v) = meta.pages {
                paper.pages = v;
            }
            if let Some(v) = meta.doi {
                paper.doi = v;
            }
            if let Some(v) = meta.abstract_text {
                paper.abstract_text = v;
            }
            if let Err(err) = self.save_selected() {
                self.set_notice(NoticeKind::Error, err);
            } else {
                self.set_notice(
                    NoticeKind::Success,
                    if self.language == Language::Chinese {
                        "已联网补全元数据与摘要并自动保存。"
                    } else {
                        "Online metadata & abstract fetched and saved."
                    },
                );
            }
        }
    }
}
