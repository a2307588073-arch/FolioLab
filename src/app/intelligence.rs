use super::*;
use crate::ai::{self, AiConfig, AiGroupSuggestion, Client};
use crate::database::organize::{self, Preview};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

const BATCH: usize = 12;

enum Output {
    Models(Vec<String>),
    Preview(Preview),
    Summary(i64, String, String),
    Selection(String, String, bool),
    ChatReply(String),
    PagesTranslated(usize),
}
enum Event {
    Progress(usize, usize),
    PageTranslated(String, usize, crate::reader::TranslatedPage),
    Finished(Result<Output, String>),
}
pub(super) struct Job {
    pub label: String,
    pub progress: Option<(usize, usize)>,
    pub is_chat: bool,
    cancel: Arc<AtomicBool>,
    rx: Receiver<Event>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

#[derive(Default)]
pub(super) struct Intelligence {
    pub client: Client,
    pub remember: bool,
    pub models: Vec<String>,
    pub visible_models: Vec<String>,
    pub visible_models_search: String,
    pub model_search: String,
    pub settings_model_popup: bool,
    pub ask_model_popup: bool,
    pub organize_mode: ai::OrganizeMode,
    pub custom_tree_spec: String,
    pub job: Option<Job>,
    pub translate_job: Option<Job>,
    pub choose_scope: bool,
    pub preview: Option<Preview>,
    pub explanation: Option<(String, bool)>,
    pub pending_summary: Option<(i64, String)>,
    pub last_summary_undo: Option<(i64, Option<String>)>,
    pub summary_viewer_paper_id: Option<i64>,
    pub summary_viewer_draft: String,
    pub summary_viewer_edit_mode: bool,
    pub summary_paper_ids: HashSet<i64>,
    pub can_undo: bool,
    pub pending_ai_links: HashSet<(i64, i64)>,
    pub feedback: String,
    pub chat_history: Vec<ai::AiChatMessage>,
    pub chat_draft: String,
    pub chat_paper_key: String,
    pub selection_source: String,
    pub selection_result: String,
    pub selection_is_translate: bool,
    pub page_translations: HashMap<String, HashMap<usize, crate::reader::TranslatedPage>>,
    pub pdf_text_cache: Arc<std::sync::Mutex<HashMap<String, String>>>,
}

impl Intelligence {
    pub fn load(db: &Connection) -> Self {
        let pref = |key: &str| {
            db.query_row("SELECT value FROM app_prefs WHERE key=?1", [key], |r| {
                r.get::<_, String>(0)
            })
            .ok()
        };
        let mut config = pref("ai_config")
            .and_then(|s| serde_json::from_str::<AiConfig>(&s).ok())
            .unwrap_or_else(|| {
                if cfg!(test) {
                    AiConfig::default()
                } else {
                    AiConfig::preset(ai::Provider::Custom)
                }
            });
        if config.summary_prompt.trim().is_empty() {
            config.summary_prompt = ai::DEFAULT_SUMMARY_PROMPT.to_owned();
        }
        if config.ask_prompt.trim().is_empty() {
            config.ask_prompt = ai::DEFAULT_ASK_PROMPT.to_owned();
        }
        let mut feedback = String::new();
        if let Some(value) = pref("ai_secret").filter(|s| !s.is_empty()) {
            match ai::secret::reveal(&value, &config.base_url) {
                Ok(key) => config.api_key = key,
                Err(_) => feedback = "无法解锁以前的 API Key，请重新输入。".into(),
            }
        }
        let models = pref("ai_models")
            .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
            .unwrap_or_default();
        let visible_models = pref("ai_visible_models")
            .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
            .unwrap_or_default();
        let organize_mode = pref("ai_organize_mode")
            .and_then(|s| serde_json::from_str::<ai::OrganizeMode>(&s).ok())
            .unwrap_or_default();
        let custom_tree_spec = pref("ai_custom_tree_spec").unwrap_or_default();
        Self {
            remember: !config.api_key.is_empty(),
            models,
            visible_models,
            organize_mode,
            custom_tree_spec,
            client: Client {
                config,
                ..Default::default()
            },
            feedback,
            can_undo: organize::can_undo(db),
            pending_ai_links: organize::pending_links(db),
            ..Default::default()
        }
    }

    /// Models shown in the quick AI switcher (user's curated whitelist if configured, else all).
    pub fn display_models(&self) -> Vec<String> {
        if self.visible_models.is_empty() {
            return self.models.clone();
        }
        let mut out = self.visible_models.clone();
        let cur = self.client.config.model.trim();
        if !cur.is_empty() && !out.iter().any(|m| m == cur) {
            out.insert(0, cur.to_owned());
        }
        out
    }

    fn start_slot(
        client: Client,
        label: &str,
        is_chat: bool,
        run: impl FnOnce(Client, Arc<AtomicBool>, &mpsc::Sender<Event>) -> Result<Output, String>
            + Send
            + 'static,
    ) -> Job {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = cancel.clone();
        std::thread::spawn(move || {
            let result = run(client, cancel_bg.clone(), &tx);
            if !cancel_bg.load(Ordering::Acquire) {
                let _ = tx.send(Event::Finished(result));
            }
        });
        Job {
            label: label.into(),
            progress: None,
            is_chat,
            cancel,
            rx,
        }
    }

    fn start(
        &mut self,
        label: &str,
        run: impl FnOnce(Client, Arc<AtomicBool>, &mpsc::Sender<Event>) -> Result<Output, String>
            + Send
            + 'static,
    ) {
        if self.job.is_some() {
            return;
        }
        self.feedback.clear();
        self.job = Some(Self::start_slot(self.client.clone(), label, false, run));
    }

    pub fn cancel(&mut self) {
        self.job = None;
        self.feedback = "任务已取消，正在进行的请求结果将被忽略。".into();
    }

    pub fn cancel_translation(&mut self) {
        self.translate_job = None;
        self.feedback = "已停止全文翻译（已完成页的译文已保留）。".into();
    }

    pub fn list_models(&mut self) {
        // Keep existing cached models visible while refreshing so popups never collapse!
        self.start("正在刷新模型列表…", |client, _, _| {
            ai::list_models(&client).map(Output::Models)
        });
    }

    pub fn explain(&mut self, text: String, translate: bool, prefer_google: bool) {
        self.selection_source = text.clone();
        self.selection_result.clear();
        self.selection_is_translate = translate;
        self.start(
            if translate {
                if prefer_google {
                    "正在使用 Google 翻译选中文字…"
                } else {
                    "正在使用 AI 翻译选中文字…"
                }
            } else {
                "正在解释选中文字…"
            },
            move |client, _, _| {
                let src = text.clone();
                ai::explain_selection(&client, &text, translate, prefer_google)
                    .map(|res| Output::Selection(src, res, translate))
            },
        );
    }

    pub fn translate_pages(
        &mut self,
        paper_sha256: String,
        layouts_rx: Receiver<Result<Vec<(usize, Vec<crate::reader::PageLayoutBlock>, String)>, String>>,
        priority_page: usize,
        prefer_google: bool,
    ) {
        if self.translate_job.is_some() {
            return;
        }
        let label = if prefer_google {
            "正在用 Google 翻译…"
        } else {
            "正在用 AI 翻译…"
        };
        self.translate_job = Some(Self::start_slot(
            self.client.clone(),
            label,
            false,
            move |client, cancel, tx| {
                let mut pages = layouts_rx
                    .recv_timeout(Duration::from_secs(25))
                    .map_err(|_| "提取 PDF 页面排版超时，请重试。".to_owned())??;
                let total = pages.len();
                if total == 0 {
                    return Err("没有可提取文本的页面。".into());
                }
                if total > 1 {
                    if let Some(pos) = pages.iter().position(|(p, _, _)| *p == priority_page) {
                        let cur = pages.remove(pos);
                        pages.insert(0, cur);
                    }
                }
                let _ = tx.send(Event::Progress(0, total));
                let mut done = 0usize;
                for (page_idx, blocks, fallback_text) in pages {
                    if cancel.load(Ordering::Acquire) {
                        return Err("已停止全文翻译。".into());
                    }
                    let translated_page = if !blocks.is_empty() {
                        let originals: Vec<String> =
                            blocks.iter().map(|b| b.original.clone()).collect();
                        let translated_texts =
                            ai::translate_block_texts(&client, &originals, prefer_google)?;
                        let translated_blocks: Vec<crate::reader::TranslatedBlock> = blocks
                            .into_iter()
                            .zip(translated_texts)
                            .map(|(b, t)| crate::reader::TranslatedBlock {
                                rect: b.rect,
                                font_size_norm: b.font_size_norm,
                                centered: b.centered,
                                bold: b.bold,
                                translated: t,
                            })
                            .collect();
                        let plain_text = translated_blocks
                            .iter()
                            .map(|b| b.translated.as_str())
                            .collect::<Vec<_>>()
                            .join("\n\n");
                        crate::reader::TranslatedPage {
                            blocks: translated_blocks,
                            plain_text,
                        }
                    } else {
                        let clean = fallback_text.trim();
                        let plain_text = if clean.is_empty() {
                            "（本页未检测到可提取的文字层，可能为纯图片页。）".to_owned()
                        } else {
                            ai::translate_text(&client, clean, prefer_google)?
                        };
                        crate::reader::TranslatedPage {
                            blocks: Vec::new(),
                            plain_text,
                        }
                    };
                    let _ = tx.send(Event::PageTranslated(
                        paper_sha256.clone(),
                        page_idx,
                        translated_page,
                    ));
                    done += 1;
                    let _ = tx.send(Event::Progress(done, total));
                }
                Ok(Output::PagesTranslated(done))
            },
        ));
    }

    pub fn ask_question(
        &mut self,
        paper_key: String,
        paper_context: String,
        pdf_path: Option<PathBuf>,
        question: String,
    ) {
        let q = question.trim().to_owned();
        if q.is_empty() || self.job.is_some() {
            return;
        }
        if self.chat_paper_key != paper_key {
            self.chat_history.clear();
            self.chat_paper_key = paper_key;
        }
        let history = self.chat_history.clone();
        self.chat_history.push(ai::AiChatMessage {
            role: "user".to_owned(),
            content: q.clone(),
        });
        self.feedback.clear();
        let cache = self.pdf_text_cache.clone();
        self.job = Some(Self::start_slot(
            self.client.clone(),
            "AI 正在结合整篇论文思考…",
            true,
            move |client, _, _| {
                let mut full_ctx = paper_context;
                if let Some(path) = pdf_path.filter(|p| !p.as_os_str().is_empty() && p.is_file()) {
                    let key = path.to_string_lossy().to_string();
                    let cached = cache.lock().ok().and_then(|m| m.get(&key).cloned());
                    let body = match cached {
                        Some(text) => Some(text),
                        None => match crate::reader::extract_pdf_full_text(path) {
                            Ok(text) if !text.trim().is_empty() => {
                                if let Ok(mut m) = cache.lock() {
                                    m.insert(key, text.clone());
                                }
                                Some(text)
                            }
                            _ => None,
                        },
                    };
                    if let Some(text) = body {
                        full_ctx.push_str("\n\n=== 论文完整正文 ===\n");
                        full_ctx.push_str(&text);
                    }
                }
                ai::ask_paper(&client, &full_ctx, &history, &q).map(Output::ChatReply)
            },
        ));
    }
}

impl PaperApp {
    /// Persist AI prompts, visible models, reasoning effort, and organize presets without requiring a valid endpoint.
    pub(super) fn save_ai_prefs_only(&mut self) {
        let config = &self.ai.client.config;
        let Ok(text) = serde_json::to_string(config) else {
            return;
        };
        let models_json = serde_json::to_string(&self.ai.models).unwrap_or_else(|_| "[]".into());
        let visible_json =
            serde_json::to_string(&self.ai.visible_models).unwrap_or_else(|_| "[]".into());
        let mode_json = serde_json::to_string(&self.ai.organize_mode)
            .unwrap_or_else(|_| "\"AutoTree\"".into());
        if let Ok(tx) = self.db.transaction() {
            for (key, value) in [
                ("ai_config", text),
                ("ai_models", models_json),
                ("ai_visible_models", visible_json),
                ("ai_organize_mode", mode_json),
                ("ai_custom_tree_spec", self.ai.custom_tree_spec.clone()),
            ] {
                let _ = tx.execute(
                    "INSERT OR REPLACE INTO app_prefs(key,value) VALUES(?1,?2)",
                    params![key, value],
                );
            }
            let _ = tx.commit();
        }
    }

    pub(super) fn save_ai(&mut self) -> Result<(), String> {
        let config = &self.ai.client.config;
        config.endpoint()?;
        let text = serde_json::to_string(config).map_err(|e| e.to_string())?;
        let secret = if self.ai.remember && !config.api_key.trim().is_empty() {
            ai::secret::protect(&config.api_key, &config.base_url)?
        } else {
            String::new()
        };
        let models_json = serde_json::to_string(&self.ai.models).unwrap_or_else(|_| "[]".into());
        let visible_json =
            serde_json::to_string(&self.ai.visible_models).unwrap_or_else(|_| "[]".into());
        let mode_json = serde_json::to_string(&self.ai.organize_mode)
            .unwrap_or_else(|_| "\"AutoTree\"".into());
        let tx = self.db.transaction().map_err(|e| e.to_string())?;
        for (key, value) in [
            ("ai_config", text),
            ("ai_secret", secret),
            ("ai_models", models_json),
            ("ai_visible_models", visible_json),
            ("ai_organize_mode", mode_json),
            ("ai_custom_tree_spec", self.ai.custom_tree_spec.clone()),
        ] {
            tx.execute(
                "INSERT OR REPLACE INTO app_prefs(key,value) VALUES(?1,?2)",
                params![key, value],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub(super) fn organize(&mut self, checked_only: bool) {
        if self.ai.job.is_some() || self.ai.preview.is_some() {
            return;
        }
        let _ = self.save_ai();
        self.ai.choose_scope = false;
        let selected = checked_only.then(|| self.selected_ids.clone());
        let path = self.data_dir.join("library.sqlite3");
        let existing_paths: Vec<String> = self
            .collections
            .iter()
            .map(|c| self.collection_full_path(c.id))
            .collect();
        let custom_paths: Vec<String> = self
            .ai
            .custom_tree_spec
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        let options = ai::OrganizeOptions {
            mode: self.ai.organize_mode,
            existing_paths,
            custom_paths,
        };
        self.ai.start("正在分析文献…", move |client, cancel, tx| {
            let candidates = organize::candidates(&path, selected.as_ref())?;
            let total = candidates.len();
            if total == 0 {
                return Err(if checked_only {
                    "没有可整理的勾选文献。"
                } else {
                    "目前没有未分类文献。请勾选论文后再试。"
                }
                .into());
            }
            let mut groups: Vec<AiGroupSuggestion> = vec![];
            let mut ids = HashSet::new();
            let _ = tx.send(Event::Progress(0, total));
            let mut done = 0;
            for chunk in candidates.chunks(BATCH) {
                if cancel.load(Ordering::Acquire) {
                    return Err("已取消。".into());
                }
                let papers: Vec<_> = chunk.iter().map(|item| item.paper.clone()).collect();
                for mut suggestion in ai::organize_papers(&client, &papers, &options)? {
                    ids.extend(suggestion.paper_ids.iter().copied());
                    if let Some(group) = groups
                        .iter_mut()
                        .find(|g| g.folder.eq_ignore_ascii_case(&suggestion.folder))
                    {
                        group.paper_ids.append(&mut suggestion.paper_ids);
                    } else {
                        groups.push(suggestion);
                    }
                }
                done += chunk.len();
                let _ = tx.send(Event::Progress(done, total));
            }
            Ok(Output::Preview(Preview {
                groups,
                selected: ids,
                unclassified_only: !checked_only,
                candidates: candidates.into_iter().map(|c| (c.paper.id, c)).collect(),
            }))
        });
    }

    pub(super) fn summarize(&mut self, paper: Paper) {
        let stamp = match organize::stamp(&self.db, paper.id) {
            Ok(stamp) => stamp,
            Err(e) => {
                self.set_notice(NoticeKind::Error, e);
                return;
            }
        };
        let cache = self.ai.pdf_text_cache.clone();
        self.ai.start("正在读取全文并生成 AI 总结…", move |client, _, _| {
            let full_text = if !paper.pdf_path.trim().is_empty() {
                let path = PathBuf::from(&paper.pdf_path);
                if path.is_file() {
                    let key = paper.pdf_path.clone();
                    let cached = cache.lock().ok().and_then(|m| m.get(&key).cloned());
                    match cached {
                        Some(text) => Some(text),
                        None => match crate::reader::extract_pdf_full_text(path) {
                            Ok(text) if !text.trim().is_empty() => {
                                if let Ok(mut m) = cache.lock() {
                                    m.insert(key, text.clone());
                                }
                                Some(text)
                            }
                            _ => None,
                        },
                    }
                } else {
                    None
                }
            } else {
                None
            };
            ai::summarize_paper(&client, &paper, full_text.as_deref())
                .map(|result| Output::Summary(paper.id, stamp, result))
        });
    }

    fn finish_ai(&mut self, result: Output) -> Result<(), String> {
        match result {
            Output::Models(models) => {
                let config = &mut self.ai.client.config;
                if !models.contains(&config.model) {
                    config.model = models[0].clone();
                }
                self.ai.feedback = format!("连接成功，找到 {} 个模型。", models.len());
                self.ai.models = models;
                if let Ok(json) = serde_json::to_string(&self.ai.models) {
                    let _ = self.db.execute(
                        "INSERT OR REPLACE INTO app_prefs(key,value) VALUES('ai_models',?1)",
                        [json],
                    );
                }
                self.set_notice(NoticeKind::Success, self.ai.feedback.clone());
            }
            Output::Preview(preview) => {
                let n = preview.selected.len();
                self.ai.preview = Some(preview);
                self.set_notice(
                    NoticeKind::Info,
                    format!("已生成 {n} 篇文献的整理建议，确认后才会归类。"),
                );
            }
            Output::Summary(id, _stamp, text) => {
                self.ai.pending_summary = Some((id, text));
                self.set_notice(
                    NoticeKind::Success,
                    "AI Markdown 总结已生成，请在右侧预览后点击「确认保存」或「撤销」。",
                );
            }
            Output::Selection(src, text, translate) => {
                self.ai.selection_source = src;
                self.ai.selection_result = text.clone();
                self.ai.selection_is_translate = translate;
                if self.reader.is_none() || self.reader_hidden {
                    self.ai.explanation = Some((text, translate));
                } else if let Some(r) = self.reader.as_mut() {
                    r.view.right_tab = crate::reader::ReaderRightTab::Translate;
                }
            }
            Output::PagesTranslated(count) => {
                self.set_notice(
                    NoticeKind::Success,
                    format!("已完成 {count} 页论文翻译，支持双语对照阅读。"),
                );
            }
            Output::ChatReply(reply) => {
                self.ai.chat_history.push(ai::AiChatMessage {
                    role: "assistant".to_owned(),
                    content: reply,
                });
            }
        }
        Ok(())
    }

    pub(super) fn poll_ai(&mut self, ctx: &egui::Context) {
        // 1. Poll general / chat AI job
        if let Some(job) = self.ai.job.as_mut() {
            let mut finished = None;
            loop {
                match job.rx.try_recv() {
                    Ok(Event::Progress(n, total)) => job.progress = Some((n, total)),
                    Ok(Event::PageTranslated(sha, page_idx, page)) => {
                        self.ai
                            .page_translations
                            .entry(sha)
                            .or_default()
                            .insert(page_idx, page);
                    }
                    Ok(Event::Finished(result)) => {
                        finished = Some(result);
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(75));
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished = Some(Err("AI 任务意外退出，请重试。".into()));
                        break;
                    }
                }
            }
            if let Some(result) = finished {
                let was_chat = self.ai.job.as_ref().is_some_and(|j| j.is_chat);
                self.ai.job = None;
                if let Err(err) = result.and_then(|output| self.finish_ai(output)) {
                    self.ai.feedback = err.clone();
                    if was_chat {
                        self.ai.chat_history.push(ai::AiChatMessage {
                            role: "error".to_owned(),
                            content: err.clone(),
                        });
                    }
                    self.set_notice(NoticeKind::Error, err);
                }
            }
        }

        // 2. Poll background page/full-document layout translation job independently
        if let Some(job) = self.ai.translate_job.as_mut() {
            let mut finished = None;
            loop {
                match job.rx.try_recv() {
                    Ok(Event::Progress(n, total)) => job.progress = Some((n, total)),
                    Ok(Event::PageTranslated(sha, page_idx, page)) => {
                        self.ai
                            .page_translations
                            .entry(sha)
                            .or_default()
                            .insert(page_idx, page);
                    }
                    Ok(Event::Finished(result)) => {
                        finished = Some(result);
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(75));
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished = Some(Err("翻译任务意外退出，请重试。".into()));
                        break;
                    }
                }
            }
            if let Some(result) = finished {
                self.ai.translate_job = None;
                if let Err(err) = result.and_then(|output| self.finish_ai(output)) {
                    self.ai.feedback = err.clone();
                    self.set_notice(NoticeKind::Error, err);
                }
            }
        }
    }

    pub(super) fn apply_preview(&mut self) -> Result<(), String> {
        let preview = self.ai.preview.as_ref().ok_or("未找到整理建议。")?;
        let change = organize::apply(&mut self.db, preview)?;
        self.ai.preview = None;
        self.ai.can_undo = true;
        self.ai.pending_ai_links = organize::pending_links(&self.db);
        if let Some(paper) = &mut self.selected {
            for &(id, cid) in &change.links {
                if id == paper.id && !paper.collection_ids.contains(&cid) {
                    paper.collection_ids.push(cid);
                }
            }
            paper.collection_ids.sort_unstable();
        }
        self.reload()?;
        // Expand all parent collections that received new AI sub-collections
        for c in &self.collections {
            if let Some(pid) = c.parent_id {
                self.expanded_collections.insert(pid);
            }
        }
        self.set_notice(
            NoticeKind::Success,
            format!(
                "已新建 {} 个合集，归类 {} 篇，跳过 {} 篇。",
                change.folders,
                change.links.len(),
                change.skipped
            ),
        );
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn undo_ai(&mut self) -> Result<(), String> {
        let change = organize::undo(&mut self.db)?;
        if let Some(paper) = &mut self.selected {
            paper
                .collection_ids
                .retain(|id| !change.links.contains(&(paper.id, *id)));
        }
        self.ai.can_undo = false;
        self.ai.pending_ai_links = organize::pending_links(&self.db);
        self.reload()?;
        if self
            .selected_collection
            .is_some_and(|id| !self.collections.iter().any(|c| c.id == id))
        {
            self.selected_collection = None;
            self.reload()?;
        }
        self.set_notice(
            NoticeKind::Success,
            format!(
                "已撤销 {} 个归类关联，清理 {} 个本次创建的空集合。",
                change.links.len(),
                change.folders
            ),
        );
        Ok(())
    }

    pub(super) fn accept_ai_link(
        &mut self,
        paper_id: i64,
        collection_id: i64,
    ) -> Result<(), String> {
        organize::accept_link(&mut self.db, paper_id, collection_id)?;
        self.ai.pending_ai_links = organize::pending_links(&self.db);
        self.ai.can_undo = organize::can_undo(&self.db);
        self.set_notice(NoticeKind::Success, "已接受该文献的 AI 归类。");
        Ok(())
    }

    pub(super) fn accept_all_ai_in_collection(
        &mut self,
        collection_id: i64,
    ) -> Result<(), String> {
        let n = organize::accept_all_in_collection(&mut self.db, collection_id)?;
        self.ai.pending_ai_links = organize::pending_links(&self.db);
        self.ai.can_undo = organize::can_undo(&self.db);
        self.set_notice(
            NoticeKind::Success,
            format!("已接受本集合内 {n} 篇文献的归类。"),
        );
        Ok(())
    }

    pub(super) fn reject_ai_link(
        &mut self,
        paper_id: i64,
        collection_id: i64,
    ) -> Result<(), String> {
        let removed_col = organize::reject_link(&mut self.db, paper_id, collection_id)?;
        if let Some(paper) = &mut self.selected {
            if paper.id == paper_id {
                paper.collection_ids.retain(|&cid| cid != collection_id);
            }
        }
        self.ai.pending_ai_links = organize::pending_links(&self.db);
        self.ai.can_undo = organize::can_undo(&self.db);
        if removed_col && self.selected_collection == Some(collection_id) {
            self.selected_collection = None;
        }
        self.reload()?;
        self.set_notice(NoticeKind::Info, "已拒绝归类，该文献已退回原位置。");
        Ok(())
    }

    pub(super) fn summary_path(&self, paper_id: i64) -> PathBuf {
        self.data_dir
            .join("summaries")
            .join(format!("paper-{paper_id}.md"))
    }

    pub(super) fn refresh_summary_index(&mut self) {
        let mut ids = HashSet::new();
        let dir = self.data_dir.join("summaries");
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy();
                if let Some(id_str) = s
                    .strip_prefix("paper-")
                    .and_then(|rest| rest.strip_suffix(".md"))
                {
                    if let Ok(id) = id_str.parse::<i64>() {
                        ids.insert(id);
                    }
                }
            }
        }
        self.ai.summary_paper_ids = ids;
    }

    pub(super) fn read_paper_summary(&self, paper_id: i64) -> Option<String> {
        fs::read_to_string(self.summary_path(paper_id))
            .ok()
            .filter(|s| !s.trim().is_empty())
    }

    pub(super) fn save_paper_summary(
        &mut self,
        paper_id: i64,
        content: &str,
    ) -> Result<PathBuf, String> {
        let dir = self.data_dir.join("summaries");
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建 summaries 目录：{e}"))?;
        let path = self.summary_path(paper_id);
        let prev = fs::read_to_string(&path).ok();
        fs::write(&path, content).map_err(|e| format!("无法写入 Markdown 总结文件：{e}"))?;
        self.ai.last_summary_undo = Some((paper_id, prev));
        self.ai.summary_paper_ids.insert(paper_id);
        Ok(path)
    }

    pub(super) fn confirm_pending_summary(&mut self) -> Result<(), String> {
        let Some((paper_id, content)) = self.ai.pending_summary.take() else {
            return Ok(());
        };
        self.save_paper_summary(paper_id, &content)?;
        self.set_notice(
            NoticeKind::Success,
            if self.language == Language::Chinese {
                "已保存为 AI Markdown 总结文档（可在列表中点击 MD 图标查看，支持撤销）。"
            } else {
                "Saved AI Markdown summary (click MD icon in the list to view, undo available)."
            },
        );
        Ok(())
    }

    pub(super) fn discard_pending_summary(&mut self) {
        self.ai.pending_summary = None;
        self.set_notice(
            NoticeKind::Info,
            if self.language == Language::Chinese {
                "已撤销本次待确认的 AI 总结。"
            } else {
                "Discarded pending AI summary."
            },
        );
    }

    pub(super) fn undo_last_summary(&mut self) -> Result<(), String> {
        let Some((paper_id, prev)) = self.ai.last_summary_undo.take() else {
            return Ok(());
        };
        let path = self.summary_path(paper_id);
        match prev {
            Some(old_text) => {
                fs::write(&path, &old_text)
                    .map_err(|e| format!("恢复上一版 Markdown 总结失败：{e}"))?;
                self.ai.summary_paper_ids.insert(paper_id);
                if self.ai.summary_viewer_paper_id == Some(paper_id) {
                    self.ai.summary_viewer_draft = old_text;
                }
            }
            None => {
                let _ = fs::remove_file(&path);
                self.ai.summary_paper_ids.remove(&paper_id);
                if self.ai.summary_viewer_paper_id == Some(paper_id) {
                    self.ai.summary_viewer_paper_id = None;
                    self.ai.summary_viewer_draft.clear();
                }
            }
        }
        self.set_notice(
            NoticeKind::Info,
            if self.language == Language::Chinese {
                "已撤销上次 AI Markdown 总结改动。"
            } else {
                "Undid last AI Markdown summary change."
            },
        );
        Ok(())
    }

    pub(super) fn delete_paper_summary(&mut self, paper_id: i64) -> Result<(), String> {
        let path = self.summary_path(paper_id);
        let prev = fs::read_to_string(&path).ok();
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("删除 Markdown 总结失败：{e}"))?;
        }
        self.ai.last_summary_undo = Some((paper_id, prev));
        self.ai.summary_paper_ids.remove(&paper_id);
        if self.ai.summary_viewer_paper_id == Some(paper_id) {
            self.ai.summary_viewer_paper_id = None;
            self.ai.summary_viewer_draft.clear();
        }
        self.set_notice(
            NoticeKind::Info,
            if self.language == Language::Chinese {
                "已删除该文献的 Markdown 总结（可撤销）。"
            } else {
                "Deleted paper Markdown summary (undo available)."
            },
        );
        Ok(())
    }

    /// One-time migration: extract legacy `【AI 论文总结】` blocks previously appended into
    /// `papers.notes` into standalone `summaries/paper-{id}.md` files while preserving user notes.
    pub(super) fn migrate_legacy_ai_summaries(&mut self) {
        let rows: Vec<(i64, String)> = {
            let Ok(mut stmt) = self
                .db
                .prepare("SELECT id, notes FROM papers WHERE notes LIKE '%【AI 论文总结】%'")
            else {
                return;
            };
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .ok()
                .map(|iter| iter.flatten().collect())
                .unwrap_or_default()
        };
        if rows.is_empty() {
            return;
        }
        let dir = self.data_dir.join("summaries");
        let _ = fs::create_dir_all(&dir);
        for (pid, notes) in rows {
            let Some(pos) = notes.find("【AI 论文总结】") else {
                continue;
            };
            let before = notes[..pos].trim_end();
            let summary_body = notes[pos..].trim();
            if summary_body.is_empty() {
                continue;
            }
            let path = self.summary_path(pid);
            if !path.exists() {
                let _ = fs::write(&path, summary_body);
            }
            let _ = self
                .db
                .execute("UPDATE papers SET notes=?1 WHERE id=?2", params![before, pid]);
        }
        self.refresh_summary_index();
    }

    pub(super) fn open_summary_viewer(&mut self, paper_id: i64) {
        if let Some((pid, ref pending)) = self.ai.pending_summary {
            if pid == paper_id {
                self.ai.summary_viewer_paper_id = Some(paper_id);
                self.ai.summary_viewer_draft = pending.clone();
                self.ai.summary_viewer_edit_mode = false;
                return;
            }
        }
        if let Some(content) = self.read_paper_summary(paper_id) {
            self.ai.summary_viewer_paper_id = Some(paper_id);
            self.ai.summary_viewer_draft = content;
            self.ai.summary_viewer_edit_mode = false;
        } else {
            self.ai.summary_viewer_paper_id = Some(paper_id);
            self.ai.summary_viewer_draft.clear();
            self.ai.summary_viewer_edit_mode = true;
        }
    }
}
