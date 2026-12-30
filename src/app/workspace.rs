//! A checkpoint describes local documents, not external paths or live LAN/AI
//! sessions. Resolve identities against the current library on every restore.
use super::reading::Reading;
use super::*;
use crate::reader::{ReaderLeftTab, ReaderRightTab, ReaderState};
use serde::{Deserialize, Serialize};

const PREF: &str = "reader_workspace_v1";

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum Source {
    Personal(i64),
    Group { group: String, room: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Tab {
    source: Source,
    sha: String,
    page: usize,
    offset: Option<(f32, f32)>,
    zoom: f32,
    fit: bool,
    right: ReaderRightTab,
    split: bool,
    plain: bool,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Snapshot {
    tabs: Vec<Tab>,
    active: usize,
    hidden: bool,
    outline: bool,
    left: ReaderLeftTab,
    selected: Option<i64>,
}

struct Pending {
    snapshot: Snapshot,
    verified: Receiver<HashMap<usize, PathBuf>>,
    keep_library: bool,
}

#[derive(Default)]
pub(super) struct Workspace {
    last: Option<Snapshot>,
    pending: Option<Pending>,
    due: Option<Instant>,
}

impl Workspace {
    pub(super) fn restoring(&self) -> bool {
        self.pending.is_some()
    }
}

impl Tab {
    fn capture(reader: &Reading) -> Option<Self> {
        let view = &reader.view;
        let source = match reader.personal_id {
            Some(id) => Source::Personal(id),
            None => Source::Group {
                group: view.group_id.clone()?,
                room: view.room_id.clone()?,
            },
        };
        Some(Self {
            source,
            sha: view.paper_sha256.clone(),
            page: view.current_page,
            offset: view.restore_offset.or(view.viewport_offset),
            zoom: view.zoom,
            fit: view.fit_width,
            right: view.right_tab,
            split: view.show_bilingual_split,
            plain: view.bilingual_plain_mode,
        })
    }

    fn resolve(&self, db: &Connection) -> Result<Option<(String, PathBuf)>, String> {
        if !crate::models::valid_hash(&self.sha) {
            return Ok(None);
        }
        let row = |r: &rusqlite::Row<'_>| Ok((r.get(0)?, PathBuf::from(r.get::<_, String>(1)?)));
        match &self.source {
            Source::Personal(id) => db.query_row(
                "SELECT title,pdf_path FROM papers WHERE id=?1 AND file_hash=?2
                 AND deleted_at IS NULL AND pdf_path<>''",
                params![id, self.sha],
                row,
            ),
            Source::Group { group, room } => db.query_row(
                "SELECT title,local_cached_path FROM group_papers WHERE group_id=?1 AND id=?2
                 AND sha256=?3 AND deleted_at IS NULL AND local_cached_path<>''
                 AND EXISTS(SELECT 1 FROM groups WHERE id=?1)",
                params![group, room, self.sha],
                row,
            ),
        }
        .optional()
        .map_err(|e| e.to_string())
    }

    fn restore(
        &self,
        db: &Connection,
        owner: &str,
        checked: &Path,
    ) -> Result<Option<Reading>, String> {
        // A delete, move, or re-import may have completed while the worker ran.
        let Some((title, path)) = self.resolve(db)?.filter(|(_, path)| path == checked) else {
            return Ok(None);
        };
        let (personal_id, group, room, messages) = match &self.source {
            Source::Personal(id) => (Some(*id), None, None, vec![]),
            Source::Group { group, room } => (
                None,
                Some(group.clone()),
                Some(room.clone()),
                database::shared::messages(db, group, room)?,
            ),
        };
        let annotations = database::annotations(db, &self.sha, group.as_deref())?;
        let mut view = ReaderState::open(title, self.sha.clone(), path, self.page, group, room);
        view.zoom = self.zoom.clamp(0.45, 2.5);
        view.fit_width = self.fit;
        view.restore_offset = self
            .offset
            .map(|(x, y)| (x.clamp(0., 1.), y.clamp(-1., 1.)));
        view.right_tab = match self.right {
            ReaderRightTab::Chat if personal_id.is_some() => ReaderRightTab::Annotations,
            tab => tab,
        };
        view.show_bilingual_split = self.split;
        view.bilingual_plain_mode = self.plain;
        let mut reading = Reading {
            view,
            personal_id,
            annotations,
            messages,
            undo_stack: vec![],
            redo_stack: vec![],
        };
        reading.bookmarks(db, owner, None)?;
        Ok(Some(reading))
    }
}

impl PaperApp {
    fn workspace_snapshot(&self) -> Option<Snapshot> {
        let active = self.reader.as_ref()?;
        if !self.reader_prefs.restore_workspace {
            return None;
        }
        let tabs = self
            .reader_tabs_left
            .iter()
            .chain(std::iter::once(active))
            .chain(&self.reader_tabs_right)
            .filter_map(Tab::capture)
            .collect();
        Some(Snapshot {
            tabs,
            active: self.reader_tabs_left.len(),
            hidden: self.reader_hidden,
            outline: active.view.show_outline,
            left: active.view.left_tab,
            selected: self.selected.as_ref().map(|p| p.id),
        })
    }

    pub(super) fn start_workspace_restore(&mut self) -> Result<(), String> {
        let Some(raw) = self.get_pref(PREF) else {
            return Ok(());
        };
        if !self.reader_prefs.restore_workspace {
            return self.write_workspace(None);
        }
        let snapshot: Snapshot = serde_json::from_str(&raw)
            .map_err(|_| "上次的阅读工作区无法解析，已正常打开文库。".to_string())?;
        if snapshot.tabs.is_empty() {
            return self.write_workspace(None);
        }
        if let Some(paper) = self
            .papers
            .iter()
            .find(|p| Some(p.id) == snapshot.selected)
            .cloned()
        {
            self.select_for_edit(Some(paper))?;
        }
        let mut paths = vec![];
        let mut seen = HashSet::new();
        for (index, tab) in snapshot.tabs.iter().enumerate() {
            if let Some((_, path)) = tab.resolve(&self.db)? {
                if seen.insert(&tab.source) {
                    paths.push((index, path, tab.sha.clone()));
                }
            }
        }
        let (tx, verified) = mpsc::channel();
        std::thread::Builder::new()
            .name("folio-workspace".into())
            .spawn(move || {
                // Keep all file reads (including potentially slow mapped drives)
                // off the UI thread. A changed PDF must not inherit old coordinates.
                let mut valid = HashMap::new();
                for (index, path, hash) in paths {
                    if path.is_file()
                        && pdf_tools::file_hash(&path).is_ok_and(|s| s.eq_ignore_ascii_case(&hash))
                    {
                        valid.insert(index, path);
                    }
                }
                let _ = tx.send(valid);
            })
            .map_err(|e| e.to_string())?;
        self.workspace.pending = Some(Pending {
            snapshot,
            verified,
            keep_library: false,
        });
        Ok(())
    }

    pub(super) fn poll_workspace(&mut self, ctx: &egui::Context) {
        let Some(pending) = &mut self.workspace.pending else {
            return;
        };
        if !self.reader_prefs.restore_workspace {
            self.workspace.pending = None;
            if let Err(e) = self.write_workspace(None) {
                self.set_notice(NoticeKind::Error, e);
            }
            return;
        }
        // Never take focus away after the user has started working.
        pending.keep_library |= ctx.input(|i| {
            i.pointer.any_pressed()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)
                    )
                })
                || !i.raw.dropped_files.is_empty()
        });
        let verified = match pending.verified.try_recv() {
            Ok(files) => files,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            Err(_) => {
                self.workspace.pending = None;
                self.set_notice(NoticeKind::Error, "无法核对上次阅读的附件。");
                return;
            }
        };
        let Some(Pending {
            snapshot,
            keep_library,
            ..
        }) = self.workspace.pending.take()
        else {
            return;
        };
        let mut restored = vec![];
        let mut preferred = 0;
        let mut best = usize::MAX;
        let mut skipped = 0;
        let mut opened: HashSet<_> = self
            .reader_tabs_left
            .iter()
            .chain(self.reader.iter())
            .chain(&self.reader_tabs_right)
            .filter_map(Tab::capture)
            .map(|t| t.source)
            .collect();
        for (index, tab) in snapshot.tabs.iter().enumerate() {
            if !opened.insert(tab.source.clone()) {
                continue;
            }
            let Some(path) = verified.get(&index) else {
                skipped += 1;
                continue;
            };
            let Ok(Some(mut reader)) = tab.restore(&self.db, &self.identity.user_id, path) else {
                skipped += 1;
                continue;
            };
            reader.view.show_outline = snapshot.outline;
            reader.view.left_tab = snapshot.left;
            if reader.personal_id.is_none() {
                reader.view.active_color = self.identity.user_color.clone();
            }
            if index.abs_diff(snapshot.active) < best {
                preferred = restored.len();
                best = index.abs_diff(snapshot.active);
            }
            restored.push(reader);
        }
        if self.reader.is_some() {
            restored.append(&mut self.reader_tabs_left);
            self.reader_tabs_left = restored;
        } else if !restored.is_empty() {
            self.reader_tabs_right = restored.split_off(preferred + 1);
            self.reader = restored.pop();
            self.reader_tabs_left = restored;
            self.reader_hidden = snapshot.hidden || keep_library || self.open_rx.is_some();
            if !self.reader_hidden {
                self.update_tab_presence(None);
            }
        }
        self.workspace.last = Some(snapshot);
        if skipped > 0 {
            let message = if self.language == Language::Chinese {
                format!("恢复工作区时跳过了 {skipped} 份已移除、缺失或变更的 PDF。")
            } else {
                format!("Skipped {skipped} removed, unavailable or changed PDFs.")
            };
            self.set_notice(NoticeKind::Info, message);
        }
    }

    fn write_workspace(&mut self, snapshot: Option<Snapshot>) -> Result<(), String> {
        if let Some(s) = &snapshot {
            let json = serde_json::to_string(s).map_err(|e| e.to_string())?;
            self.db.execute(
                "INSERT INTO app_prefs(key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![PREF, json],
            )
        } else {
            self.db
                .execute("DELETE FROM app_prefs WHERE key=?1", [PREF])
        }
        .map_err(|e| format!("保存阅读工作区失败 · {e}"))?;
        self.workspace.last = snapshot;
        self.workspace.due = None;
        Ok(())
    }

    pub(super) fn checkpoint_workspace(&mut self) -> Result<(), String> {
        if self.workspace.restoring() {
            return Ok(());
        }
        let next = self.workspace_snapshot();
        if self.workspace.last != next {
            self.write_workspace(next)?;
        }
        Ok(())
    }

    pub(super) fn workspace_frame(&mut self, ctx: &egui::Context) {
        if self.workspace.restoring() || self.maintenance.is_some() {
            return;
        }
        let next = self.workspace_snapshot();
        if self.workspace.last == next {
            self.workspace.due = None;
            return;
        }
        let due = *self
            .workspace
            .due
            .get_or_insert_with(|| Instant::now() + Duration::from_millis(850));
        if !ctx.input(|i| i.viewport().close_requested()) && Instant::now() < due {
            ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
            return;
        }
        if let Err(e) = self.write_workspace(next) {
            self.workspace.due = None;
            self.set_notice(NoticeKind::Error, e);
        }
    }
}
