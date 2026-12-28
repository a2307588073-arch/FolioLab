//! Durable Hub journal. The host UI is a normal replica, so quitting it
//! between a commit and its WebSocket echo cannot lose an accepted mutation.
use super::protocol::{JoinRequest, OnlineMember, SyncEvent, SyncPayload};
use crate::database::{self, shared};
use crate::models::{now, valid_color, valid_hash, GroupInfo};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub(super) struct HubStore {
    pub db: Connection,
    pub group: GroupInfo,
    pub owner: String,
    pub files: PathBuf,
    pub next_seq: i64,
}

fn sql(e: rusqlite::Error) -> String {
    e.to_string()
}

pub(super) fn valid_profile(user_id: &str, name: &str, color: &str) -> bool {
    Uuid::parse_str(user_id).is_ok()
        && !name.trim().is_empty()
        && name.chars().count() <= 40
        && !name.chars().any(char::is_control)
        && valid_color(color)
}

impl HubStore {
    pub fn open(root: &Path, group: GroupInfo, owner: String) -> Result<Self, String> {
        let files = root.join("files");
        std::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
        let db = Connection::open(root.join("hub.sqlite3")).map_err(sql)?;
        database::initialize(&db)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS hub_events(
               seq INTEGER PRIMARY KEY, request_id TEXT NOT NULL UNIQUE, author_id TEXT NOT NULL,
               event_json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS hub_members(user_id TEXT PRIMARY KEY,token TEXT NOT NULL UNIQUE);"
        ).map_err(sql)?;
        let next_seq: i64 = db
            .query_row("SELECT COALESCE(MAX(seq),0) FROM hub_events", [], |r| {
                r.get(0)
            })
            .map_err(sql)?;
        if group.last_seq > next_seq {
            return Err("群组事件日志不完整，请还原包含 hosted 目录的备份。".into());
        }
        shared::save_group(
            &db,
            &GroupInfo {
                last_seq: next_seq,
                ..group.clone()
            },
        )?;
        db.execute(
            "INSERT INTO hub_members(user_id,token) VALUES(?1,?2)
            ON CONFLICT(user_id) DO UPDATE SET token=excluded.token",
            params![owner, group.access_token],
        )
        .map_err(sql)?;
        Ok(Self {
            db,
            group,
            owner,
            files,
            next_seq,
        })
    }

    pub fn authenticated(&self, token: &str) -> Option<String> {
        self.db
            .query_row(
                "SELECT user_id FROM hub_members WHERE token=?1",
                [token],
                |r| r.get(0),
            )
            .ok()
    }

    pub fn member_token(&self, user_id: &str) -> Option<String> {
        self.db
            .query_row(
                "SELECT token FROM hub_members WHERE user_id=?1",
                [user_id],
                |r| r.get(0),
            )
            .ok()
    }

    pub fn admit(&self, req: &JoinRequest) -> Result<String, String> {
        if req.pin.trim() != self.group.pin
            || !valid_profile(&req.user_id, &req.user_name, &req.user_color)
        {
            return Err("邀请码或成员身份无效".into());
        }
        if req.user_id == self.owner {
            return if req.resume_token.as_ref() == Some(&self.group.access_token) {
                Ok(self.group.access_token.clone())
            } else {
                Err("邀请码或成员身份无效".into())
            };
        }
        let token: Option<String> = self
            .db
            .query_row(
                "SELECT token FROM hub_members WHERE user_id=?1",
                [&req.user_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(sql)?;
        if let Some(token) = token {
            return if req.resume_token.as_ref() == Some(&token) {
                Ok(token)
            } else {
                Err("此成员已加入，请从原群组重新连接。".into())
            };
        }
        let token = Uuid::new_v4().to_string();
        self.db
            .execute(
                "INSERT INTO hub_members(user_id,token) VALUES (?1,?2)",
                params![req.user_id, token],
            )
            .map_err(sql)?;
        Ok(token)
    }

    pub fn since(&self, since: i64) -> Result<Vec<SyncEvent>, String> {
        let mut q = self
            .db
            .prepare("SELECT event_json FROM hub_events WHERE seq>?1 ORDER BY seq LIMIT 128")
            .map_err(sql)?;
        let rows = q
            .query_map([since], |r| r.get::<_, String>(0))
            .map_err(sql)?;
        let mut batch = Vec::new();
        let mut size = 0;
        for raw in rows {
            let raw = raw.map_err(sql)?;
            size += raw.len();
            batch.push(serde_json::from_str(&raw).map_err(|e| e.to_string())?);
            if size > 4 * 1024 * 1024 {
                break;
            }
        }
        Ok(batch)
    }

    pub fn commit(
        &mut self,
        member: &OnlineMember,
        request_id: String,
        mut payload: SyncPayload,
    ) -> Result<(SyncEvent, bool), String> {
        if Uuid::parse_str(&request_id).is_err() {
            return Err("无效请求编号".into());
        }
        let duplicate: Option<(String, String)> = self
            .db
            .query_row(
                "SELECT author_id,event_json FROM hub_events WHERE request_id=?1",
                [&request_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(sql)?;
        if let Some((author, raw)) = duplicate {
            if author != member.user_id {
                return Err("请求编号冲突".into());
            }
            let event = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
            return Ok((event, false));
        }

        let seq = self.next_seq + 1;
        let purge = self.validate(member, &mut payload, seq)?;
        let event = SyncEvent {
            request_id,
            seq,
            payload,
        };
        let raw = serde_json::to_string(&event).map_err(|e| e.to_string())?;
        let tx = self.db.transaction().map_err(sql)?;
        shared::project(&tx, &self.group.id, &event)?;
        tx.execute(
            "INSERT INTO hub_events(seq,request_id,author_id,event_json) VALUES (?1,?2,?3,?4)",
            params![seq, event.request_id, member.user_id, raw],
        )
        .map_err(sql)?;
        tx.commit().map_err(sql)?;
        self.next_seq = seq;
        if let Some(hash) = purge {
            // This is always the Hub's own hash-addressed copy.
            let _ = std::fs::remove_file(self.files.join(format!("{hash}.pdf")));
        }
        Ok((event, true))
    }

    /// All authority, authorship and timestamps come from the authenticated
    /// connection, not names or roles sent inside a proposed mutation.
    fn validate(
        &self,
        member: &OnlineMember,
        payload: &mut SyncPayload,
        seq: i64,
    ) -> Result<Option<String>, String> {
        let uid = &member.user_id;
        let group = &self.group.id;
        let host = uid == &self.owner;
        let timestamp = now();
        match payload {
            SyncPayload::FolderUpsert { folder: f } => {
                f.name = f.name.trim().to_owned();
                if f.group_id != *group
                    || Uuid::parse_str(&f.id).is_err()
                    || f.name.is_empty()
                    || f.name.chars().count() > 100
                    || f.deleted_at.is_some()
                    || f.name.chars().any(char::is_control)
                {
                    return Err("文件夹或名称无效。".into());
                }
                let folders = shared::folders(&self.db, group)?;
                let mut parent = f.parent_id.as_ref();
                let mut depth = 0;
                while let Some(id) = parent {
                    depth += 1;
                    if depth > 32 || id == &f.id {
                        return Err("文件夹不能循环嵌套或超过 32 层。".into());
                    }
                    let current = folders
                        .iter()
                        .find(|f| &f.id == id)
                        .ok_or("上级文件夹不存在。")?;
                    parent = current.parent_id.as_ref();
                }
                if folders
                    .iter()
                    .any(|o| o.parent_id == f.parent_id && o.id != f.id && o.name == f.name)
                {
                    return Err("同一级已有同名文件夹。".into());
                }
                f.updated_at = timestamp;
            }
            SyncPayload::PaperUpsert { paper: p } => {
                if p.group_id != *group
                    || Uuid::parse_str(&p.id).is_err()
                    || !valid_hash(&p.sha256)
                    || p.title.trim().is_empty()
                    || p.title.len() > 8192
                    || !shared::folder_exists(&self.db, group, p.folder_id.as_deref())?
                {
                    return Err("文献标识、标题或目标文件夹无效。".into());
                }
                if let Some(old) = shared::paper(&self.db, group, &p.id)? {
                    if p.sha256 != old.sha256 {
                        return Err("不能替换已共享的 PDF。".into());
                    }
                    if old.deleted_at.is_some() != p.deleted_at.is_some()
                        && !host
                        && *uid != old.uploaded_by_id
                    {
                        return Err("只有上传者或群主可以移入回收站或恢复。".into());
                    }
                    // Moving a paper never transfers ownership or changes metadata.
                    let target = p.folder_id.clone();
                    let deleted = p.deleted_at.is_some();
                    *p = old;
                    p.folder_id = target;
                    p.deleted_at = deleted.then(|| timestamp.clone());
                } else {
                    if p.deleted_at.is_some()
                        || !self.files.join(format!("{}.pdf", p.sha256)).is_file()
                    {
                        return Err("请先完整上传对应的 PDF。".into());
                    }
                    let dup:bool=self.db.query_row("SELECT EXISTS(SELECT 1 FROM group_papers WHERE group_id=?1 AND sha256=?2)",
                        params![group,p.sha256],|r|r.get(0)).map_err(sql)?;
                    if dup {
                        return Err("群组已有此 PDF，请检查文献列表或回收站。".into());
                    }
                    p.uploaded_by_id = uid.clone();
                    p.uploaded_by_name = member.user_name.clone();
                }
                p.local_cached_path.clear();
                p.updated_at = timestamp;
            }
            SyncPayload::PaperPurge { paper_id } => {
                let p = shared::paper(&self.db, group, paper_id)?.ok_or("未找到群组论文。")?;
                if p.deleted_at.is_none()
                    || (!host && p.uploaded_by_id != *uid)
                    || !valid_hash(&p.sha256)
                {
                    return Err("只有上传者或群主能彻底删除回收站论文。".into());
                }
                return Ok(Some(p.sha256));
            }
            SyncPayload::AnnotationUpsert { annotation: a } => {
                if a.group_id.as_ref() != Some(group)
                    || a.deleted_at.is_some()
                    || Uuid::parse_str(&a.id).is_err()
                {
                    return Err("仅允许提交本群组的批注。".into());
                }
                let valid: bool = self
                    .db
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM group_papers
                    WHERE group_id=?1 AND sha256=?2 AND deleted_at IS NULL)",
                        params![group, a.paper_sha256],
                        |r| r.get(0),
                    )
                    .map_err(sql)?;
                if !valid {
                    return Err("群组文献不存在或已被移除。".into());
                }
                let old: Option<(String, i64)> = self
                    .db
                    .query_row(
                        "SELECT author_id,version FROM pdf_annotations WHERE id=?1",
                        [&a.id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(sql)?;
                if let Some((author, version)) = old {
                    if &author != uid || a.version != version + 1 {
                        return Err("只能更新自己的最新批注。".into());
                    }
                } else if a.version != 1 {
                    return Err("新批注版本无效。".into());
                }
                a.author_id = uid.clone();
                a.author_name = member.user_name.clone();
                a.author_color = member.user_color.clone();
                a.updated_at = timestamp;
                a.validate()?;
            }
            SyncPayload::AnnotationDelete {
                annotation_id,
                paper_sha256,
                deleted_at,
            } => {
                let author: String = self
                    .db
                    .query_row(
                        "SELECT author_id FROM pdf_annotations
                    WHERE group_id=?1 AND id=?2 AND paper_sha256=?3 AND deleted_at IS NULL",
                        params![group, annotation_id.as_str(), paper_sha256.as_str()],
                        |r| r.get(0),
                    )
                    .map_err(|_| "批注不存在。".to_string())?;
                if !host && author != *uid {
                    return Err("不能删除其他成员的批注。".into());
                }
                *deleted_at = timestamp;
            }
            SyncPayload::ChatMessage { message: m } => {
                let p = shared::paper(&self.db, group, &m.room_id)?.ok_or("共读房间不存在。")?;
                if p.deleted_at.is_some()
                    || m.group_id != *group
                    || Uuid::parse_str(&m.id).is_err()
                    || m.content.trim().is_empty()
                    || m.content.chars().count() > 4000
                    || m.ref_page.is_some_and(|p| p > 65535)
                {
                    return Err("消息或共读房间无效。".into());
                }
                if let Some(id) = &m.ref_annotation_id {
                    m.ref_page = Some(
                        self.db
                            .query_row(
                                "SELECT page_index FROM pdf_annotations WHERE id=?1
                        AND group_id=?2 AND paper_sha256=?3 AND deleted_at IS NULL",
                                params![id, group, p.sha256],
                                |r| r.get(0),
                            )
                            .map_err(|_| "引用的批注不存在。".to_string())?,
                    );
                }
                m.author_id = uid.clone();
                m.author_name = member.user_name.clone();
                m.author_color = member.user_color.clone();
                m.seq = seq;
                m.created_at = timestamp;
            }
        }
        Ok(None)
    }
}
