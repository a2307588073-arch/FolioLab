//! Local + Cloud Public Library Pools, Academic Blog & Comments, and Three-Channel Verification store.
//! Works immediately in local SQLite mode and seamlessly upgrades to cloud sync when connected.

use crate::collab::community_proto::{
    match_edu_cn_university, BlogComment, BlogPost, EndorseCodeRecord, PublicPool, PublicPoolPaper,
    VerificationProfile,
};
use crate::models::now;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommunityTab {
    Pools,
    Blog,
    Verification,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PoolFilter {
    All,
    PublicOnly,
    CampusVerifiedOnly,
}

pub(crate) struct CommunityState {
    pub open: bool,
    pub tab: CommunityTab,
    pub db: Option<Connection>,
    pub profile: VerificationProfile,
    pub endorse_codes: Vec<EndorseCodeRecord>,
    pub pools: Vec<PublicPool>,
    pub selected_pool_id: Option<String>,
    pub pool_papers: Vec<PublicPoolPaper>,
    pub pool_search: String,
    pub pool_filter: PoolFilter,
    pub posts: Vec<BlogPost>,
    pub selected_post_id: Option<String>,
    pub comments: Vec<BlogComment>,
    pub blog_search: String,
    pub feedback: Option<(bool, String)>,

    // Channel 1 (.edu.cn) drafts
    pub edu_email_draft: String,
    pub edu_code_draft: String,
    pub edu_pending_code: Option<(String, String, i64)>, // (email, 6-digit code, expires_unix)
    pub edu_sent_hint: String,

    // Channel 2 (Endorse code) drafts
    pub endorse_lab_draft: String,
    pub endorse_max_uses_draft: u32,
    pub endorse_redeem_draft: String,

    // Channel 3 (Self affiliation) drafts
    pub self_uni_draft: String,
    pub self_dept_draft: String,

    // Create pool modal/drawer
    pub show_create_pool: bool,
    pub new_pool_title: String,
    pub new_pool_desc: String,
    pub new_pool_uni: String,
    pub new_pool_dept: String,
    pub new_pool_discipline: String,
    pub new_pool_campus_only: bool,

    // New blog post composer
    pub show_new_post: bool,
    pub new_post_title: String,
    pub new_post_tags: String,
    pub new_post_body: String,
    pub new_post_pool_id: Option<String>,

    // Comment composer
    pub new_comment_draft: String,
    pub reply_to_comment_id: Option<String>,
}

impl CommunityState {
    pub fn open_store(data_dir: &Path, user_id: &str) -> Self {
        let db_path = data_dir.join("community.sqlite3");
        let db = Connection::open(db_path).ok().and_then(|conn| {
            init_local_community_db(&conn).ok()?;
            Some(conn)
        });
        let mut state = Self {
            open: false,
            tab: CommunityTab::Pools,
            db,
            profile: VerificationProfile {
                user_id: user_id.to_owned(),
                ..Default::default()
            },
            endorse_codes: Vec::new(),
            pools: Vec::new(),
            selected_pool_id: None,
            pool_papers: Vec::new(),
            pool_search: String::new(),
            pool_filter: PoolFilter::All,
            posts: Vec::new(),
            selected_post_id: None,
            comments: Vec::new(),
            blog_search: String::new(),
            feedback: None,
            edu_email_draft: String::new(),
            edu_code_draft: String::new(),
            edu_pending_code: None,
            edu_sent_hint: String::new(),
            endorse_lab_draft: String::new(),
            endorse_max_uses_draft: 10,
            endorse_redeem_draft: String::new(),
            self_uni_draft: String::new(),
            self_dept_draft: String::new(),
            show_create_pool: false,
            new_pool_title: String::new(),
            new_pool_desc: String::new(),
            new_pool_uni: String::new(),
            new_pool_dept: String::new(),
            new_pool_discipline: String::new(),
            new_pool_campus_only: false,
            show_new_post: false,
            new_post_title: String::new(),
            new_post_tags: String::new(),
            new_post_body: String::new(),
            new_post_pool_id: None,
            new_comment_draft: String::new(),
            reply_to_comment_id: None,
        };
        state.reload_local(user_id);
        state
    }

    pub fn reload_local(&mut self, user_id: &str) {
        let Some(db) = &self.db else { return };
        self.profile = db
            .query_row(
                "SELECT user_id, edu_email, edu_university, edu_verified, endorsed, endorsed_university,
                        endorsed_lab, endorsed_by, self_university, self_department
                 FROM user_verification WHERE user_id = ?1",
                [user_id],
                |r| {
                    Ok(VerificationProfile {
                        user_id: r.get(0)?,
                        edu_email: r.get(1)?,
                        edu_university: r.get(2)?,
                        edu_verified: r.get::<_, i64>(3)? != 0,
                        endorsed: r.get::<_, i64>(4)? != 0,
                        endorsed_university: r.get(5)?,
                        endorsed_lab: r.get(6)?,
                        endorsed_by: r.get(7)?,
                        self_university: r.get(8)?,
                        self_department: r.get(9)?,
                    })
                },
            )
            .optional()
            .unwrap_or(None)
            .unwrap_or_else(|| VerificationProfile {
                user_id: user_id.to_owned(),
                ..Default::default()
            });
        if self.self_uni_draft.is_empty() {
            self.self_uni_draft = self.profile.self_university.clone();
        }
        if self.self_dept_draft.is_empty() {
            self.self_dept_draft = self.profile.self_department.clone();
        }
        if let Ok(mut stmt) = db.prepare(
            "SELECT code, university, lab_name, creator_name, max_uses, used_count, created_at
             FROM endorse_codes ORDER BY created_at DESC",
        ) {
            self.endorse_codes = stmt
                .query_map([], |r| {
                    Ok(EndorseCodeRecord {
                        code: r.get(0)?,
                        university: r.get(1)?,
                        lab_name: r.get(2)?,
                        creator_name: r.get(3)?,
                        max_uses: r.get(4)?,
                        used_count: r.get(5)?,
                        created_at: r.get(6)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
        if let Ok(mut stmt) = db.prepare(
            "SELECT p.id, p.title, p.description, p.university, p.department, p.discipline,
                    p.visibility, p.owner_id, p.owner_name, p.owner_edu_verified, p.created_at,
                    (SELECT COUNT(*) FROM public_pool_papers pp WHERE pp.pool_id = p.id)
             FROM public_pools p ORDER BY p.created_at DESC",
        ) {
            self.pools = stmt
                .query_map([], |r| {
                    Ok(PublicPool {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        description: r.get(2)?,
                        university: r.get(3)?,
                        department: r.get(4)?,
                        discipline: r.get(5)?,
                        visibility: r.get(6)?,
                        owner_id: r.get(7)?,
                        owner_name: r.get(8)?,
                        owner_edu_verified: r.get::<_, i64>(9)? != 0,
                        created_at: r.get(10)?,
                        paper_count: r.get::<_, i64>(11)?.max(0) as usize,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
        if let Ok(mut stmt) = db.prepare(
            "SELECT p.id, p.pool_id, p.title, p.content_md, p.tags, p.author_id, p.author_name,
                    p.author_university, p.author_edu_verified, p.author_endorsed, p.created_at,
                    (SELECT COUNT(*) FROM blog_likes l WHERE l.post_id = p.id),
                    (SELECT EXISTS(SELECT 1 FROM blog_likes l WHERE l.post_id = p.id AND l.user_id = ?1)),
                    (SELECT COUNT(*) FROM blog_comments c WHERE c.post_id = p.id)
             FROM blog_posts p ORDER BY p.created_at DESC",
        ) {
            self.posts = stmt
                .query_map([user_id], |r| {
                    Ok(BlogPost {
                        id: r.get(0)?,
                        pool_id: r.get(1)?,
                        title: r.get(2)?,
                        content_md: r.get(3)?,
                        tags: r.get(4)?,
                        author_id: r.get(5)?,
                        author_name: r.get(6)?,
                        author_university: r.get(7)?,
                        author_edu_verified: r.get::<_, i64>(8)? != 0,
                        author_endorsed: r.get::<_, i64>(9)? != 0,
                        created_at: r.get(10)?,
                        likes_count: r.get::<_, i64>(11)?.max(0) as usize,
                        liked_by_me: r.get::<_, i64>(12)? != 0,
                        comment_count: r.get::<_, i64>(13)?.max(0) as usize,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
        if let Some(pid) = self.selected_pool_id.clone() {
            self.load_pool_papers(&pid);
        }
        if let Some(post_id) = self.selected_post_id.clone() {
            self.load_post_comments(&post_id);
        }
    }

    pub fn load_pool_papers(&mut self, pool_id: &str) {
        let Some(db) = &self.db else { return };
        if let Ok(mut stmt) = db.prepare(
            "SELECT id, pool_id, title, authors, year, journal, doi, abstract_text, contributor_id, contributor_name, created_at
             FROM public_pool_papers WHERE pool_id = ?1 ORDER BY created_at DESC",
        ) {
            self.pool_papers = stmt
                .query_map([pool_id], |r| {
                    Ok(PublicPoolPaper {
                        id: r.get(0)?,
                        pool_id: r.get(1)?,
                        title: r.get(2)?,
                        authors: r.get(3)?,
                        year: r.get(4)?,
                        journal: r.get(5)?,
                        doi: r.get(6)?,
                        abstract_text: r.get(7)?,
                        contributor_id: r.get(8)?,
                        contributor_name: r.get(9)?,
                        created_at: r.get(10)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
    }

    pub fn load_post_comments(&mut self, post_id: &str) {
        let Some(db) = &self.db else { return };
        if let Ok(mut stmt) = db.prepare(
            "SELECT id, post_id, parent_comment_id, author_id, author_name, author_university,
                    author_edu_verified, author_endorsed, content, created_at
             FROM blog_comments WHERE post_id = ?1 ORDER BY created_at ASC",
        ) {
            self.comments = stmt
                .query_map([post_id], |r| {
                    Ok(BlogComment {
                        id: r.get(0)?,
                        post_id: r.get(1)?,
                        parent_comment_id: r.get(2)?,
                        author_id: r.get(3)?,
                        author_name: r.get(4)?,
                        author_university: r.get(5)?,
                        author_edu_verified: r.get::<_, i64>(6)? != 0,
                        author_endorsed: r.get::<_, i64>(7)? != 0,
                        content: r.get(8)?,
                        created_at: r.get(9)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
    }

    pub fn can_access_pool(&self, pool: &PublicPool) -> bool {
        if pool.visibility != "campus_verified" {
            return true;
        }
        self.profile.edu_verified && self.profile.edu_university == pool.university
    }

    pub fn send_edu_code(&mut self) {
        let email = self.edu_email_draft.trim().to_ascii_lowercase();
        let Some(university) = match_edu_cn_university(&email) else {
            self.feedback = Some((
                false,
                "请输入有效的国内高校 .edu.cn（或中科院 ucas.ac.cn）教育邮箱。".into(),
            ));
            return;
        };
        let raw = Uuid::new_v4();
        let b = raw.as_bytes();
        let code = format!(
            "{:06}",
            u32::from_be_bytes([b[0], b[1], b[2], b[3]]) % 1_000_000
        );
        let expires = chrono::Utc::now().timestamp() + 600;
        self.edu_pending_code = Some((email.clone(), code.clone(), expires));
        self.edu_sent_hint = format!("识别高校：{university} · 10 分钟内有效（测试验证码：{code}）");
        self.feedback = Some((
            true,
            format!("已向 {email} 生成 6 位验证码（10 分钟过期），测试环境回显码：{code}"),
        ));
    }

    pub fn verify_edu_code(&mut self, user_id: &str) {
        let email = self.edu_email_draft.trim().to_ascii_lowercase();
        let input = self.edu_code_draft.trim();
        let Some((pending_email, pending_code, expires)) = self.edu_pending_code.clone() else {
            self.feedback = Some((false, "请先点击「发送验证码」。".into()));
            return;
        };
        if chrono::Utc::now().timestamp() > expires {
            self.feedback = Some((false, "验证码已过期，请重新发送。".into()));
            return;
        }
        if pending_email != email || pending_code != input {
            self.feedback = Some((false, "验证码不正确，请检查后重试。".into()));
            return;
        }
        let Some(university) = match_edu_cn_university(&email) else {
            self.feedback = Some((false, "邮箱域名不在国内高校白名单中。".into()));
            return;
        };
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO user_verification(user_id, edu_email, edu_university, edu_verified, updated_at)
                 VALUES(?1, ?2, ?3, 1, ?4)
                 ON CONFLICT(user_id) DO UPDATE SET
                   edu_email = excluded.edu_email,
                   edu_university = excluded.edu_university,
                   edu_verified = 1,
                   updated_at = excluded.updated_at",
                params![user_id, email, university, now()],
            );
        }
        self.edu_pending_code = None;
        self.edu_code_draft.clear();
        self.reload_local(user_id);
        self.feedback = Some((
            true,
            format!("通道 1 认证成功！已自动绑定「{university}」并点亮已认证徽章。"),
        ));
    }

    pub fn create_endorse_code(&mut self, user_id: &str, creator_name: &str) {
        if !self.profile.edu_verified || self.profile.edu_university.is_empty() {
            self.feedback = Some((
                false,
                "需先完成通道 1（.edu.cn 教育邮箱认证）才能签发本校/实验室背书邀请码。".into(),
            ));
            return;
        }
        let lab = self.endorse_lab_draft.trim().to_owned();
        let max_uses = self.endorse_max_uses_draft.clamp(1, 100);
        let raw = Uuid::new_v4().simple().to_string().to_ascii_uppercase();
        let code = format!("FL-{}-{}", &raw[..4], &raw[4..8]);
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO endorse_codes(code, creator_user_id, creator_name, university, lab_name, max_uses, used_count, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
                params![
                    code,
                    user_id,
                    creator_name,
                    self.profile.edu_university,
                    lab,
                    max_uses,
                    now()
                ],
            );
        }
        self.endorse_lab_draft.clear();
        self.reload_local(user_id);
        self.feedback = Some((
            true,
            format!("已生成校友背书邀请码：{code}（可用 {max_uses} 次）"),
        ));
    }

    pub fn redeem_endorse_code(&mut self, user_id: &str) {
        let code = self.endorse_redeem_draft.trim().to_ascii_uppercase();
        if code.is_empty() {
            self.feedback = Some((false, "请输入同校/实验室成员分享的背书邀请码。".into()));
            return;
        }
        let Some(db) = &self.db else { return };
        let row: Option<(String, String, String, u32, u32)> = db
            .query_row(
                "SELECT university, lab_name, creator_name, max_uses, used_count FROM endorse_codes WHERE code = ?1",
                [&code],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .unwrap_or(None);
        let Some((university, lab_name, creator_name, max_uses, used_count)) = row else {
            self.feedback = Some((false, "邀请码不存在或已失效。".into()));
            return;
        };
        if used_count >= max_uses {
            self.feedback = Some((false, "该邀请码次数已用尽。".into()));
            return;
        }
        let _ = db.execute(
            "UPDATE endorse_codes SET used_count = used_count + 1 WHERE code = ?1",
            [&code],
        );
        let _ = db.execute(
            "INSERT INTO user_verification(user_id, endorsed, endorsed_university, endorsed_lab, endorsed_by, updated_at)
             VALUES(?1, 1, ?2, ?3, ?4, ?5)
             ON CONFLICT(user_id) DO UPDATE SET
               endorsed = 1,
               endorsed_university = excluded.endorsed_university,
               endorsed_lab = excluded.endorsed_lab,
               endorsed_by = excluded.endorsed_by,
               updated_at = excluded.updated_at",
            params![user_id, university, lab_name, creator_name, now()],
        );
        self.endorse_redeem_draft.clear();
        self.reload_local(user_id);
        self.feedback = Some((
            true,
            format!("通道 2 校友背书成功！已加入「{university}」{lab_name}（由 {creator_name} 背书）。"),
        ));
    }

    pub fn save_self_affiliation(&mut self, user_id: &str) {
        let uni = self.self_uni_draft.trim().to_owned();
        let dept = self.self_dept_draft.trim().to_owned();
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO user_verification(user_id, self_university, self_department, updated_at)
                 VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(user_id) DO UPDATE SET
                   self_university = excluded.self_university,
                   self_department = excluded.self_department,
                   updated_at = excluded.updated_at",
                params![user_id, uni, dept, now()],
            );
        }
        self.reload_local(user_id);
        self.feedback = Some((true, "已保存高校与院系标签（通道 3 自由访问所有跨校公开文库池）。".into()));
    }

    pub fn create_pool(&mut self, user_id: &str, owner_name: &str) {
        let title = self.new_pool_title.trim().to_owned();
        if title.is_empty() {
            self.feedback = Some((false, "请输入文库池名称。".into()));
            return;
        }
        if self.new_pool_campus_only && !self.profile.edu_verified {
            self.feedback = Some((
                false,
                "「仅本校已认证成员可见」的校内私密池要求先完成通道 1（.edu.cn 邮箱认证）。".into(),
            ));
            return;
        }
        let visibility = if self.new_pool_campus_only {
            "campus_verified"
        } else {
            "public"
        };
        let university = if self.new_pool_campus_only {
            self.profile.edu_university.clone()
        } else if !self.new_pool_uni.trim().is_empty() {
            self.new_pool_uni.trim().to_owned()
        } else {
            self.profile.display_university().to_owned()
        };
        let id = Uuid::new_v4().to_string();
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO public_pools(id, title, description, university, department, discipline, visibility, owner_id, owner_name, owner_edu_verified, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    title,
                    self.new_pool_desc.trim(),
                    university,
                    self.new_pool_dept.trim(),
                    self.new_pool_discipline.trim(),
                    visibility,
                    user_id,
                    owner_name,
                    if self.profile.edu_verified { 1 } else { 0 },
                    now()
                ],
            );
        }
        self.new_pool_title.clear();
        self.new_pool_desc.clear();
        self.new_pool_discipline.clear();
        self.show_create_pool = false;
        self.selected_pool_id = Some(id);
        self.reload_local(user_id);
        self.feedback = Some((true, "已创建公开文库池。".into()));
    }

    pub fn contribute_paper_to_pool(
        &mut self,
        pool_id: &str,
        paper: &crate::models::Paper,
        user_id: &str,
        user_name: &str,
    ) {
        if let Some(pool) = self.pools.iter().find(|p| p.id == pool_id) {
            if !self.can_access_pool(pool) {
                self.feedback = Some((
                    false,
                    "该校内私密池需先通过通道 1（.edu.cn 邮箱认证）方可访问或投稿。".into(),
                ));
                return;
            }
        }
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO public_pool_papers(id, pool_id, title, authors, year, journal, doi, abstract_text, contributor_id, contributor_name, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    Uuid::new_v4().to_string(),
                    pool_id,
                    paper.title,
                    paper.authors,
                    paper.year,
                    paper.journal,
                    paper.doi,
                    paper.abstract_text,
                    user_id,
                    user_name,
                    now()
                ],
            );
        }
        self.reload_local(user_id);
        self.feedback = Some((true, format!("已将「{}」分享至当前文库池。", paper.title)));
    }

    pub fn publish_post(&mut self, user_id: &str, author_name: &str) {
        let title = self.new_post_title.trim().to_owned();
        let body = self.new_post_body.trim().to_owned();
        if title.is_empty() || body.is_empty() {
            self.feedback = Some((false, "请填写博客标题和正文内容。".into()));
            return;
        }
        let id = Uuid::new_v4().to_string();
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO blog_posts(id, pool_id, title, content_md, tags, author_id, author_name, author_university, author_edu_verified, author_endorsed, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    self.new_post_pool_id,
                    title,
                    body,
                    self.new_post_tags.trim(),
                    user_id,
                    author_name,
                    self.profile.display_university(),
                    if self.profile.edu_verified { 1 } else { 0 },
                    if self.profile.endorsed { 1 } else { 0 },
                    now()
                ],
            );
        }
        self.new_post_title.clear();
        self.new_post_tags.clear();
        self.new_post_body.clear();
        self.show_new_post = false;
        self.selected_post_id = Some(id);
        self.reload_local(user_id);
        self.feedback = Some((true, "已发布学术博客！".into()));
    }

    pub fn post_comment(&mut self, post_id: &str, user_id: &str, author_name: &str) {
        let content = self.new_comment_draft.trim().to_owned();
        if content.is_empty() {
            return;
        }
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO blog_comments(id, post_id, parent_comment_id, author_id, author_name, author_university, author_edu_verified, author_endorsed, content, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    Uuid::new_v4().to_string(),
                    post_id,
                    self.reply_to_comment_id,
                    user_id,
                    author_name,
                    self.profile.display_university(),
                    if self.profile.edu_verified { 1 } else { 0 },
                    if self.profile.endorsed { 1 } else { 0 },
                    content,
                    now()
                ],
            );
        }
        self.new_comment_draft.clear();
        self.reply_to_comment_id = None;
        self.reload_local(user_id);
    }

    pub fn toggle_like(&mut self, post_id: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let existed: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM blog_likes WHERE post_id = ?1 AND user_id = ?2)",
                    params![post_id, user_id],
                    |r| r.get::<_, i64>(0).map(|v| v != 0),
                )
                .unwrap_or(false);
            if existed {
                let _ = db.execute(
                    "DELETE FROM blog_likes WHERE post_id = ?1 AND user_id = ?2",
                    params![post_id, user_id],
                );
            } else {
                let _ = db.execute(
                    "INSERT OR IGNORE INTO blog_likes(post_id, user_id) VALUES(?1, ?2)",
                    params![post_id, user_id],
                );
            }
        }
        self.reload_local(user_id);
    }
}

fn init_local_community_db(db: &Connection) -> Result<(), String> {
    db.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS user_verification (
             user_id TEXT PRIMARY KEY,
             edu_email TEXT NOT NULL DEFAULT '',
             edu_university TEXT NOT NULL DEFAULT '',
             edu_verified INTEGER NOT NULL DEFAULT 0,
             endorsed INTEGER NOT NULL DEFAULT 0,
             endorsed_university TEXT NOT NULL DEFAULT '',
             endorsed_lab TEXT NOT NULL DEFAULT '',
             endorsed_by TEXT NOT NULL DEFAULT '',
             self_university TEXT NOT NULL DEFAULT '',
             self_department TEXT NOT NULL DEFAULT '',
             updated_at TEXT NOT NULL DEFAULT ''
         );
         CREATE TABLE IF NOT EXISTS endorse_codes (
             code TEXT PRIMARY KEY,
             creator_user_id TEXT NOT NULL,
             creator_name TEXT NOT NULL,
             university TEXT NOT NULL,
             lab_name TEXT NOT NULL,
             max_uses INTEGER NOT NULL,
             used_count INTEGER NOT NULL DEFAULT 0,
             created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS public_pools (
             id TEXT PRIMARY KEY,
             title TEXT NOT NULL,
             description TEXT NOT NULL DEFAULT '',
             university TEXT NOT NULL DEFAULT '',
             department TEXT NOT NULL DEFAULT '',
             discipline TEXT NOT NULL DEFAULT '',
             visibility TEXT NOT NULL DEFAULT 'public',
             owner_id TEXT NOT NULL,
             owner_name TEXT NOT NULL,
             owner_edu_verified INTEGER NOT NULL DEFAULT 0,
             created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS public_pool_papers (
             id TEXT PRIMARY KEY,
             pool_id TEXT NOT NULL,
             title TEXT NOT NULL,
             authors TEXT NOT NULL DEFAULT '',
             year TEXT NOT NULL DEFAULT '',
             journal TEXT NOT NULL DEFAULT '',
             doi TEXT NOT NULL DEFAULT '',
             abstract_text TEXT NOT NULL DEFAULT '',
             contributor_id TEXT NOT NULL,
             contributor_name TEXT NOT NULL,
             created_at TEXT NOT NULL,
             FOREIGN KEY(pool_id) REFERENCES public_pools(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS blog_posts (
             id TEXT PRIMARY KEY,
             pool_id TEXT,
             title TEXT NOT NULL,
             content_md TEXT NOT NULL,
             tags TEXT NOT NULL DEFAULT '',
             author_id TEXT NOT NULL,
             author_name TEXT NOT NULL,
             author_university TEXT NOT NULL DEFAULT '',
             author_edu_verified INTEGER NOT NULL DEFAULT 0,
             author_endorsed INTEGER NOT NULL DEFAULT 0,
             created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS blog_comments (
             id TEXT PRIMARY KEY,
             post_id TEXT NOT NULL,
             parent_comment_id TEXT,
             author_id TEXT NOT NULL,
             author_name TEXT NOT NULL,
             author_university TEXT NOT NULL DEFAULT '',
             author_edu_verified INTEGER NOT NULL DEFAULT 0,
             author_endorsed INTEGER NOT NULL DEFAULT 0,
             content TEXT NOT NULL,
             created_at TEXT NOT NULL,
             FOREIGN KEY(post_id) REFERENCES blog_posts(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS blog_likes (
             post_id TEXT NOT NULL,
             user_id TEXT NOT NULL,
             PRIMARY KEY (post_id, user_id),
             FOREIGN KEY(post_id) REFERENCES blog_posts(id) ON DELETE CASCADE
         );",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_channel_verification_campus_gate_and_blog_roundtrip() {
        let dir = std::env::temp_dir().join(format!("foliolab_comm_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut st = CommunityState::open_store(&dir, "u1");

        // Channel 3: free affiliation works immediately
        st.self_uni_draft = "清华大学".into();
        st.self_dept_draft = "电子系".into();
        st.save_self_affiliation("u1");
        assert_eq!(st.profile.display_university(), "清华大学");
        assert!(!st.profile.edu_verified);

        // Creating a campus_verified pool without Channel 1 must be blocked
        st.new_pool_title = "清华校内私密池".into();
        st.new_pool_campus_only = true;
        st.create_pool("u1", "Alice");
        assert!(st.pools.is_empty());

        // Channel 1: .edu.cn send + verify
        st.edu_email_draft = "alice@mails.tsinghua.edu.cn".into();
        st.send_edu_code();
        let code = st.edu_pending_code.as_ref().unwrap().1.clone();
        st.edu_code_draft = code;
        st.verify_edu_code("u1");
        assert!(st.profile.edu_verified);
        assert_eq!(st.profile.edu_university, "清华大学");

        // Now campus_verified pool creation succeeds and is accessible to Channel 1 member
        st.new_pool_title = "清华校内私密池".into();
        st.new_pool_campus_only = true;
        st.create_pool("u1", "Alice");
        assert_eq!(st.pools.len(), 1);
        assert!(st.can_access_pool(&st.pools[0]));

        // Channel 2: edu_verified member issues endorsement code; another user redeems it
        st.endorse_lab_draft = "视觉计算实验室".into();
        st.endorse_max_uses_draft = 5;
        st.create_endorse_code("u1", "Alice");
        let endorse_code = st.endorse_codes[0].code.clone();

        let mut st2 = CommunityState::open_store(&dir, "u2");
        st2.endorse_redeem_draft = endorse_code;
        st2.redeem_endorse_code("u2");
        assert!(st2.profile.endorsed);
        assert_eq!(st2.profile.endorsed_university, "清华大学");
        assert!(!st2.profile.edu_verified);
        // Channel 2 alone does NOT bypass Channel 1 strict gate on campus_verified pools
        assert!(!st2.can_access_pool(&st2.pools[0]));

        // Blog post + like + comment
        st.new_post_title = "SPAD 论文精读笔记".into();
        st.new_post_body = "# 核心思想\n- 低延迟事件流".into();
        st.publish_post("u1", "Alice");
        assert_eq!(st.posts.len(), 1);
        let post_id = st.posts[0].id.clone();
        st.toggle_like(&post_id, "u1");
        assert_eq!(st.posts[0].likes_count, 1);
        st.new_comment_draft = "写得很清楚，已复现！".into();
        st.post_comment(&post_id, "u1", "Alice");
        assert_eq!(st.comments.len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
