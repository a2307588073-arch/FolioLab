//! Local + Cloud Public Library Pools, Academic Blog & Comments, Notifications,
//! and Three-Channel University Verification store.

use crate::collab::community_proto::{
    match_edu_cn_university, BlogComment, BlogPost, EndorseCodeRecord, NotificationItem,
    PoolComment, PublicPool, PublicPoolPaper, VerificationProfile,
};
use crate::models::now;
use crate::theme::AccentPreset;
use eframe::egui;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommunityTab {
    Pools,
    Blog,
    MyComments,
    Notifications,
    Verification,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlogSubTab {
    Plaza,
    MyPosts,
    Compose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PoolFilter {
    All,
    PublicOnly,
    CampusVerifiedOnly,
}

#[derive(Clone, Debug)]
pub(crate) struct MyCommentEntry {
    pub kind: String, // "blog" | "pool"
    pub target_id: String,
    pub target_title: String,
    pub content: String,
    pub created_at: String,
}

pub(crate) struct CommunityState {
    pub open: bool,
    pub tab: CommunityTab,
    pub blog_sub_tab: BlogSubTab,
    pub db: Option<Connection>,
    pub profile: VerificationProfile,
    pub endorse_codes: Vec<EndorseCodeRecord>,
    pub pools: Vec<PublicPool>,
    pub selected_pool_id: Option<String>,
    pub selected_pool_paper_id: Option<String>,
    pub pool_papers: Vec<PublicPoolPaper>,
    pub pool_comments: Vec<PoolComment>,
    pub pool_comment_draft: String,
    pub pool_search: String,
    pub pool_tag_filter: Option<String>,
    pub pool_filter: PoolFilter,
    pub posts: Vec<BlogPost>,
    pub selected_post_id: Option<String>,
    pub comments: Vec<BlogComment>,
    pub my_comments: Vec<MyCommentEntry>,
    pub notifications: Vec<NotificationItem>,
    pub blog_search: String,
    pub feedback: Option<(bool, String)>,
    pub feedback_expires_at: Option<Instant>,

    // Window state (Item 1 & Item 5: smooth drag + remember last position & size)
    pub applied_theme: Option<(bool, AccentPreset)>,
    pub last_pos: Option<egui::Pos2>,
    pub last_size: Option<egui::Vec2>,
    pub open_frames: u8,
    pub detached_post_ids: Vec<String>,
    pub editing_nickname: bool,
    pub nickname_draft: String,

    // Channel 1 (.edu.cn) drafts
    pub edu_email_draft: String,
    pub edu_code_draft: String,
    pub edu_pending_code: Option<(String, String, i64)>,
    pub edu_sent_hint: String,
    pub smtp_host: String,
    pub smtp_port: String,
    pub smtp_user: String,
    pub smtp_pass: String,

    // Channel 2 (Alumni invite code — no lab requirement)
    pub endorse_max_uses_draft: u32,
    pub endorse_redeem_draft: String,

    // Channel 3 (Unverified self affiliation)
    pub self_uni_draft: String,
    pub self_dept_draft: String,

    // Create pool
    pub show_create_pool: bool,
    pub new_pool_title: String,
    pub new_pool_desc: String,
    pub new_pool_uni: String,
    pub new_pool_dept: String,
    pub new_pool_tags: String,
    pub new_pool_campus_only: bool,

    // Blog composer (separated from list, supports Markdown + Plain text + attachments)
    pub new_post_title: String,
    pub new_post_tags: String,
    pub new_post_body: String,
    pub new_post_is_markdown: bool,
    pub new_post_attachments: Vec<String>,
    pub new_post_pool_id: Option<String>,
    pub new_post_ref_paper_title: String,
    pub new_post_notify_user: Option<String>,

    // Comment composer
    pub new_comment_draft: String,
    pub reply_to_comment_id: Option<String>,
    pub reply_to_author: Option<String>,
    pub focus_comment_input: bool,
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
            blog_sub_tab: BlogSubTab::Plaza,
            db,
            profile: VerificationProfile {
                user_id: user_id.to_owned(),
                ..Default::default()
            },
            endorse_codes: Vec::new(),
            pools: Vec::new(),
            selected_pool_id: None,
            selected_pool_paper_id: None,
            pool_papers: Vec::new(),
            pool_comments: Vec::new(),
            pool_comment_draft: String::new(),
            pool_search: String::new(),
            pool_tag_filter: None,
            pool_filter: PoolFilter::All,
            posts: Vec::new(),
            selected_post_id: None,
            comments: Vec::new(),
            my_comments: Vec::new(),
            notifications: Vec::new(),
            blog_search: String::new(),
            feedback: None,
            feedback_expires_at: None,
            applied_theme: None,
            last_pos: None,
            last_size: None,
            open_frames: 0,
            detached_post_ids: Vec::new(),
            editing_nickname: false,
            nickname_draft: String::new(),
            edu_email_draft: String::new(),
            edu_code_draft: String::new(),
            edu_pending_code: None,
            edu_sent_hint: String::new(),
            smtp_host: std::env::var("FOLIOLAB_SMTP_HOST").unwrap_or_default(),
            smtp_port: std::env::var("FOLIOLAB_SMTP_PORT").unwrap_or_else(|_| "465".into()),
            smtp_user: std::env::var("FOLIOLAB_SMTP_USER").unwrap_or_default(),
            smtp_pass: std::env::var("FOLIOLAB_SMTP_PASS").unwrap_or_default(),
            endorse_max_uses_draft: 10,
            endorse_redeem_draft: String::new(),
            self_uni_draft: String::new(),
            self_dept_draft: String::new(),
            show_create_pool: false,
            new_pool_title: String::new(),
            new_pool_desc: String::new(),
            new_pool_uni: String::new(),
            new_pool_dept: String::new(),
            new_pool_tags: String::new(),
            new_pool_campus_only: false,
            new_post_title: String::new(),
            new_post_tags: String::new(),
            new_post_body: String::new(),
            new_post_is_markdown: true,
            new_post_attachments: Vec::new(),
            new_post_pool_id: None,
            new_post_ref_paper_title: String::new(),
            new_post_notify_user: None,
            new_comment_draft: String::new(),
            reply_to_comment_id: None,
            reply_to_author: None,
            focus_comment_input: false,
        };
        state.reload_local(user_id);
        state
    }

    pub fn set_feedback(&mut self, ok: bool, msg: impl Into<String>) {
        self.feedback = Some((ok, msg.into()));
        self.feedback_expires_at = Some(Instant::now() + Duration::from_secs(4));
    }

    pub fn poll_feedback_expiry(&mut self) {
        if let Some(exp) = self.feedback_expires_at {
            if Instant::now() >= exp {
                self.feedback = None;
                self.feedback_expires_at = None;
            }
        }
    }

    pub fn unread_notification_count(&self) -> usize {
        self.notifications.iter().filter(|n| !n.read).count()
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
                    COALESCE(p.tags, ''), p.visibility, p.owner_id, p.owner_name, p.owner_edu_verified, p.created_at,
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
                        tags: r.get(6)?,
                        visibility: r.get(7)?,
                        owner_id: r.get(8)?,
                        owner_name: r.get(9)?,
                        owner_edu_verified: r.get::<_, i64>(10)? != 0,
                        created_at: r.get(11)?,
                        paper_count: r.get::<_, i64>(12)?.max(0) as usize,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
        if let Ok(mut stmt) = db.prepare(
            "SELECT p.id, p.pool_id, COALESCE(p.ref_paper_title, ''), p.title, p.content_md,
                    COALESCE(p.is_markdown, 1), COALESCE(p.attachments, ''), p.tags,
                    p.author_id, p.author_name, p.author_university, p.author_edu_verified,
                    p.author_endorsed, p.created_at,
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
                        ref_paper_title: r.get(2)?,
                        title: r.get(3)?,
                        content_md: r.get(4)?,
                        is_markdown: r.get::<_, i64>(5)? != 0,
                        attachments: r.get(6)?,
                        tags: r.get(7)?,
                        author_id: r.get(8)?,
                        author_name: r.get(9)?,
                        author_university: r.get(10)?,
                        author_edu_verified: r.get::<_, i64>(11)? != 0,
                        author_endorsed: r.get::<_, i64>(12)? != 0,
                        created_at: r.get(13)?,
                        likes_count: r.get::<_, i64>(14)?.max(0) as usize,
                        liked_by_me: r.get::<_, i64>(15)? != 0,
                        comment_count: r.get::<_, i64>(16)?.max(0) as usize,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
        // Load my comment history across blogs and pools
        let mut my_list = Vec::new();
        if let Ok(mut stmt) = db.prepare(
            "SELECT c.post_id, COALESCE(p.title, ''), c.content, c.created_at
             FROM blog_comments c LEFT JOIN blog_posts p ON p.id = c.post_id
             WHERE c.author_id = ?1 ORDER BY c.created_at DESC",
        ) {
            if let Ok(rows) = stmt.query_map([user_id], |r| {
                Ok(MyCommentEntry {
                    kind: "blog".into(),
                    target_id: r.get(0)?,
                    target_title: r.get(1)?,
                    content: r.get(2)?,
                    created_at: r.get(3)?,
                })
            }) {
                my_list.extend(rows.flatten());
            }
        }
        if let Ok(mut stmt) = db.prepare(
            "SELECT c.pool_id, COALESCE(p.title, ''), c.content, c.created_at
             FROM pool_comments c LEFT JOIN public_pools p ON p.id = c.pool_id
             WHERE c.author_id = ?1 ORDER BY c.created_at DESC",
        ) {
            if let Ok(rows) = stmt.query_map([user_id], |r| {
                Ok(MyCommentEntry {
                    kind: "pool".into(),
                    target_id: r.get(0)?,
                    target_title: r.get(1)?,
                    content: r.get(2)?,
                    created_at: r.get(3)?,
                })
            }) {
                my_list.extend(rows.flatten());
            }
        }
        my_list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        self.my_comments = my_list;

        // Load notifications
        if let Ok(mut stmt) = db.prepare(
            "SELECT id, target_user_name, from_user_name, kind, title, content, ref_pool_id, ref_post_id, is_read, created_at
             FROM community_notifications ORDER BY created_at DESC LIMIT 100",
        ) {
            self.notifications = stmt
                .query_map([], |r| {
                    Ok(NotificationItem {
                        id: r.get(0)?,
                        target_user_name: r.get(1)?,
                        from_user_name: r.get(2)?,
                        kind: r.get(3)?,
                        title: r.get(4)?,
                        content: r.get(5)?,
                        ref_pool_id: r.get(6)?,
                        ref_post_id: r.get(7)?,
                        read: r.get::<_, i64>(8)? != 0,
                        created_at: r.get(9)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }

        if let Some(pid) = self.selected_pool_id.clone() {
            self.load_pool_papers(&pid);
            self.load_pool_comments(&pid);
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

    pub fn load_pool_comments(&mut self, pool_id: &str) {
        let Some(db) = &self.db else { return };
        if let Ok(mut stmt) = db.prepare(
            "SELECT id, pool_id, author_id, author_name, author_university, author_edu_verified, content, created_at
             FROM pool_comments WHERE pool_id = ?1 ORDER BY created_at ASC",
        ) {
            self.pool_comments = stmt
                .query_map([pool_id], |r| {
                    Ok(PoolComment {
                        id: r.get(0)?,
                        pool_id: r.get(1)?,
                        author_id: r.get(2)?,
                        author_name: r.get(3)?,
                        author_university: r.get(4)?,
                        author_edu_verified: r.get::<_, i64>(5)? != 0,
                        content: r.get(6)?,
                        created_at: r.get(7)?,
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
            self.set_feedback(false, "请输入有效的 .edu.cn（或 ucas.ac.cn）教育邮箱");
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
        if !self.smtp_host.trim().is_empty() && !self.smtp_user.trim().is_empty() {
            match send_smtp_mail_basic(
                &self.smtp_host,
                self.smtp_port.parse::<u16>().unwrap_or(587),
                &self.smtp_user,
                &self.smtp_pass,
                &email,
                &university,
                &code,
            ) {
                Ok(()) => {
                    self.edu_sent_hint = format!("已发送验证码至 {email}（{university}），10 分钟内有效");
                    self.set_feedback(true, format!("验证码邮件已发送至 {email}"));
                }
                Err(err) => {
                    self.edu_sent_hint = format!("SMTP 发送失败：{err}");
                    self.set_feedback(false, format!("邮件发送失败：{err}"));
                }
            }
        } else {
            self.edu_sent_hint = format!(
                "{university} · 未配置 SMTP 发信服务器（测试模式验证码：{code}）"
            );
            self.set_feedback(
                true,
                format!("已生成验证码（未配置 SMTP，本地测试码：{code}）"),
            );
        }
    }

    pub fn verify_edu_code(&mut self, user_id: &str) {
        let email = self.edu_email_draft.trim().to_ascii_lowercase();
        let input = self.edu_code_draft.trim();
        let Some((pending_email, pending_code, expires)) = self.edu_pending_code.clone() else {
            self.set_feedback(false, "请先发送验证码");
            return;
        };
        if chrono::Utc::now().timestamp() > expires {
            self.set_feedback(false, "验证码已过期");
            return;
        }
        if pending_email != email || pending_code != input {
            self.set_feedback(false, "验证码不正确");
            return;
        }
        let Some(university) = match_edu_cn_university(&email) else {
            self.set_feedback(false, "邮箱域名无效");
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
        self.edu_sent_hint.clear();
        self.reload_local(user_id);
        self.set_feedback(true, format!("已认证：{university}"));
    }

    pub fn create_endorse_code(&mut self, user_id: &str, creator_name: &str) {
        if !self.profile.edu_verified || self.profile.edu_university.is_empty() {
            self.set_feedback(false, "需先通过 .edu.cn 邮箱认证");
            return;
        }
        let max_uses = self.endorse_max_uses_draft.clamp(1, 100);
        let raw = Uuid::new_v4().simple().to_string().to_ascii_uppercase();
        let code = format!("FL-{}-{}", &raw[..4], &raw[4..8]);
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO endorse_codes(code, creator_user_id, creator_name, university, lab_name, max_uses, used_count, created_at)
                 VALUES(?1, ?2, ?3, ?4, '', ?5, 0, ?6)",
                params![
                    code,
                    user_id,
                    creator_name,
                    self.profile.edu_university,
                    max_uses,
                    now()
                ],
            );
        }
        self.reload_local(user_id);
        self.set_feedback(true, format!("已生成校友邀请码：{code}"));
    }

    pub fn redeem_endorse_code(&mut self, user_id: &str) {
        let code = self.endorse_redeem_draft.trim().to_ascii_uppercase();
        if code.is_empty() {
            self.set_feedback(false, "请输入校友邀请码");
            return;
        }
        let Some(db) = &self.db else { return };
        let row: Option<(String, String, u32, u32)> = db
            .query_row(
                "SELECT university, creator_name, max_uses, used_count FROM endorse_codes WHERE code = ?1",
                [&code],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .unwrap_or(None);
        let Some((university, creator_name, max_uses, used_count)) = row else {
            self.set_feedback(false, "邀请码不存在或已失效");
            return;
        };
        if used_count >= max_uses {
            self.set_feedback(false, "邀请码次数已用尽");
            return;
        }
        let _ = db.execute(
            "UPDATE endorse_codes SET used_count = used_count + 1 WHERE code = ?1",
            [&code],
        );
        let _ = db.execute(
            "INSERT INTO user_verification(user_id, endorsed, endorsed_university, endorsed_lab, endorsed_by, updated_at)
             VALUES(?1, 1, ?2, '', ?3, ?4)
             ON CONFLICT(user_id) DO UPDATE SET
               endorsed = 1,
               endorsed_university = excluded.endorsed_university,
               endorsed_by = excluded.endorsed_by,
               updated_at = excluded.updated_at",
            params![user_id, university, creator_name, now()],
        );
        self.endorse_redeem_draft.clear();
        self.reload_local(user_id);
        self.set_feedback(true, format!("已绑定校友高校：{university}"));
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
        self.set_feedback(true, "已保存高校信息");
    }

    pub fn create_pool(&mut self, user_id: &str, owner_name: &str) {
        let title = self.new_pool_title.trim().to_owned();
        if title.is_empty() {
            self.set_feedback(false, "请输入文库池名称");
            return;
        }
        if self.new_pool_campus_only && !self.profile.edu_verified {
            self.set_feedback(false, "校内私密池需先通过 .edu.cn 邮箱认证");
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
        // Limit each tag to 12 chars and max 3 tags
        let clean_tags: String = self
            .new_pool_tags
            .split([',', '，', ';', '；'])
            .map(|t| t.trim().chars().take(12).collect::<String>())
            .filter(|t| !t.is_empty())
            .take(3)
            .collect::<Vec<_>>()
            .join(",");
        let id = Uuid::new_v4().to_string();
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO public_pools(id, title, description, university, department, discipline, tags, visibility, owner_id, owner_name, owner_edu_verified, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, '', ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    title,
                    self.new_pool_desc.trim(),
                    university,
                    self.new_pool_dept.trim(),
                    clean_tags,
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
        self.new_pool_tags.clear();
        self.show_create_pool = false;
        self.selected_pool_id = Some(id);
        self.reload_local(user_id);
        self.set_feedback(true, "已创建文库池");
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
                self.set_feedback(false, "需通过通道 1（.edu.cn）认证后方可访问该校内私密池");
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
        self.set_feedback(true, format!("已上传「{}」", paper.title));
    }

    pub fn upload_pdfs_to_pool(&mut self, pool_id: &str, user_id: &str, user_name: &str) {
        let Some(files) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_files()
        else {
            return;
        };
        let mut count = 0usize;
        for file in files {
            let extracted = crate::pdf_tools::extract_text(&file, 200_000);
            let scanned = crate::pdf_tools::scan_pdf_metadata(&file, extracted.as_deref());
            let title = scanned.title.unwrap_or_else(|| {
                file.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Untitled")
                    .to_owned()
            });
            let paper = crate::models::Paper {
                title,
                authors: scanned.authors.unwrap_or_default(),
                year: scanned.year.unwrap_or_default(),
                journal: scanned.journal.unwrap_or_default(),
                doi: scanned.doi.unwrap_or_default(),
                abstract_text: scanned.abstract_text.unwrap_or_default(),
                ..Default::default()
            };
            self.contribute_paper_to_pool(pool_id, &paper, user_id, user_name);
            count += 1;
        }
        if count > 0 {
            self.set_feedback(true, format!("已上传 {count} 篇文献到当前文库池"));
        }
    }

    pub fn add_pool_comment(&mut self, pool_id: &str, user_id: &str, author_name: &str) {
        let content = self.pool_comment_draft.trim().to_owned();
        if content.is_empty() {
            return;
        }
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO pool_comments(id, pool_id, author_id, author_name, author_university, author_edu_verified, content, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    Uuid::new_v4().to_string(),
                    pool_id,
                    user_id,
                    author_name,
                    self.profile.display_university(),
                    if self.profile.edu_verified { 1 } else { 0 },
                    content,
                    now()
                ],
            );
        }
        let pool_title = self
            .pools
            .iter()
            .find(|p| p.id == pool_id)
            .map(|p| p.title.clone())
            .unwrap_or_default();
        self.emit_mentions(&content, author_name, "pool_comment", &pool_title, Some(pool_id), None);
        self.pool_comment_draft.clear();
        self.reload_local(user_id);
    }

    pub fn delete_pool_comment(&mut self, comment_id: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute("DELETE FROM pool_comments WHERE id = ?1", [comment_id]);
        }
        self.reload_local(user_id);
        self.set_feedback(true, "已删除留言");
    }

    pub fn publish_post(&mut self, user_id: &str, author_name: &str) {
        let title = self.new_post_title.trim().to_owned();
        let body = self.new_post_body.trim().to_owned();
        if title.is_empty() || body.is_empty() {
            self.set_feedback(false, "请填写标题和正文");
            return;
        }
        let id = Uuid::new_v4().to_string();
        let attachments = self.new_post_attachments.join("\n");
        let pool_id = self.new_post_pool_id.clone();
        let ref_paper = self.new_post_ref_paper_title.clone();
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO blog_posts(id, pool_id, ref_paper_title, title, content_md, is_markdown, attachments, tags, author_id, author_name, author_university, author_edu_verified, author_endorsed, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    id,
                    pool_id,
                    ref_paper,
                    title,
                    body,
                    if self.new_post_is_markdown { 1 } else { 0 },
                    attachments,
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
        if let Some(notify_u) = self.new_post_notify_user.take() {
            self.push_notification(
                &notify_u,
                author_name,
                "paper_blog",
                &format!("{author_name} 针对你的文献发表了博客"),
                &title,
                pool_id.as_deref(),
                Some(&id),
            );
        }
        self.emit_mentions(&body, author_name, "mention", &title, pool_id.as_deref(), Some(&id));
        self.new_post_title.clear();
        self.new_post_tags.clear();
        self.new_post_body.clear();
        self.new_post_attachments.clear();
        self.new_post_pool_id = None;
        self.new_post_ref_paper_title.clear();
        self.selected_post_id = Some(id);
        self.blog_sub_tab = BlogSubTab::Plaza;
        self.reload_local(user_id);
        self.set_feedback(true, "已发布博客");
    }

    pub fn post_comment(&mut self, post_id: &str, user_id: &str, author_name: &str) {
        let content = self.new_comment_draft.trim().to_owned();
        if content.is_empty() {
            return;
        }
        let final_content = if let Some(target_author) = &self.reply_to_author {
            if !content.starts_with(&format!("@{target_author}")) {
                format!("@{target_author} {content}")
            } else {
                content
            }
        } else {
            content
        };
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
                    final_content,
                    now()
                ],
            );
        }
        let post_title = self
            .posts
            .iter()
            .find(|p| p.id == post_id)
            .map(|p| p.title.clone())
            .unwrap_or_default();
        self.emit_mentions(&final_content, author_name, "comment", &post_title, None, Some(post_id));
        self.new_comment_draft.clear();
        self.reply_to_comment_id = None;
        self.reply_to_author = None;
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

    pub fn mark_all_notifications_read(&mut self, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute("UPDATE community_notifications SET is_read = 1", []);
        }
        self.reload_local(user_id);
    }

    fn emit_mentions(
        &self,
        text: &str,
        from_user: &str,
        kind: &str,
        title: &str,
        pool_id: Option<&str>,
        post_id: Option<&str>,
    ) {
        for word in text.split_whitespace() {
            if let Some(rest) = word.strip_prefix('@') {
                let target = rest.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-');
                if !target.is_empty() {
                    self.push_notification(
                        target,
                        from_user,
                        kind,
                        &format!("{from_user} 提到了 @{target} · {title}"),
                        text,
                        pool_id,
                        post_id,
                    );
                }
            }
        }
    }

    fn push_notification(
        &self,
        target_user: &str,
        from_user: &str,
        kind: &str,
        title: &str,
        content: &str,
        pool_id: Option<&str>,
        post_id: Option<&str>,
    ) {
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO community_notifications(id, target_user_name, from_user_name, kind, title, content, ref_pool_id, ref_post_id, is_read, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9)",
                params![
                    Uuid::new_v4().to_string(),
                    target_user,
                    from_user,
                    kind,
                    title,
                    content,
                    pool_id,
                    post_id,
                    now()
                ],
            );
        }
    }
}

/// Basic SMTP AUTH LOGIN sender (for plaintext/STARTTLS relays on port 25/587).
fn send_smtp_mail_basic(
    host: &str,
    port: u16,
    user: &str,
    pass: &str,
    to_email: &str,
    university: &str,
    code: &str,
) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    let addr = format!("{}:{port}", host.trim());
    let stream = TcpStream::connect(&addr).map_err(|e| format!("连接 {addr} 失败：{e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(8)));
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut writer = stream;

    let read_line = |r: &mut BufReader<TcpStream>| -> Result<String, String> {
        let mut s = String::new();
        r.read_line(&mut s).map_err(|e| e.to_string())?;
        Ok(s)
    };
    let _ = read_line(&mut reader)?;
    writeln!(writer, "EHLO foliolab.local\r").map_err(|e| e.to_string())?;
    let _ = read_line(&mut reader)?;
    if !pass.trim().is_empty() {
        writeln!(writer, "AUTH LOGIN\r").map_err(|e| e.to_string())?;
        let _ = read_line(&mut reader)?;
        let u_b64 = base64_encode(user.trim().as_bytes());
        let p_b64 = base64_encode(pass.trim().as_bytes());
        writeln!(writer, "{u_b64}\r").map_err(|e| e.to_string())?;
        let _ = read_line(&mut reader)?;
        writeln!(writer, "{p_b64}\r").map_err(|e| e.to_string())?;
        let resp = read_line(&mut reader)?;
        if !resp.starts_with("235") {
            return Err(format!("SMTP 认证失败：{resp}"));
        }
    }
    writeln!(writer, "MAIL FROM:<{}>\r", user.trim()).map_err(|e| e.to_string())?;
    let _ = read_line(&mut reader)?;
    writeln!(writer, "RCPT TO:<{to_email}>\r").map_err(|e| e.to_string())?;
    let _ = read_line(&mut reader)?;
    writeln!(writer, "DATA\r").map_err(|e| e.to_string())?;
    let _ = read_line(&mut reader)?;
    writeln!(
        writer,
        "From: FolioLab <{}>\r\nTo: <{to_email}>\r\nSubject: FolioLab 教育邮箱验证码\r\nContent-Type: text/plain; charset=UTF-8\r\n\r\n您好，您正在认证「{university}」教育邮箱，验证码为：{code}（10 分钟内有效）。\r\n.\r",
        user.trim()
    )
    .map_err(|e| e.to_string())?;
    let data_resp = read_line(&mut reader)?;
    let _ = writeln!(writer, "QUIT\r");
    if !data_resp.starts_with("250") {
        return Err(format!("邮件投递被拒：{data_resp}"));
    }
    Ok(())
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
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
             tags TEXT NOT NULL DEFAULT '',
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
         CREATE TABLE IF NOT EXISTS pool_comments (
             id TEXT PRIMARY KEY,
             pool_id TEXT NOT NULL,
             author_id TEXT NOT NULL,
             author_name TEXT NOT NULL,
             author_university TEXT NOT NULL DEFAULT '',
             author_edu_verified INTEGER NOT NULL DEFAULT 0,
             content TEXT NOT NULL,
             created_at TEXT NOT NULL,
             FOREIGN KEY(pool_id) REFERENCES public_pools(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS blog_posts (
             id TEXT PRIMARY KEY,
             pool_id TEXT,
             ref_paper_title TEXT NOT NULL DEFAULT '',
             title TEXT NOT NULL,
             content_md TEXT NOT NULL,
             is_markdown INTEGER NOT NULL DEFAULT 1,
             attachments TEXT NOT NULL DEFAULT '',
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
         );
         CREATE TABLE IF NOT EXISTS community_notifications (
             id TEXT PRIMARY KEY,
             target_user_name TEXT NOT NULL,
             from_user_name TEXT NOT NULL,
             kind TEXT NOT NULL,
             title TEXT NOT NULL,
             content TEXT NOT NULL,
             ref_pool_id TEXT,
             ref_post_id TEXT,
             is_read INTEGER NOT NULL DEFAULT 0,
             created_at TEXT NOT NULL
         );",
    )
    .map_err(|e| e.to_string())?;
    // Safe schema migration for existing local community.sqlite3 files
    let _ = db.execute("ALTER TABLE public_pools ADD COLUMN tags TEXT NOT NULL DEFAULT ''", []);
    let _ = db.execute("ALTER TABLE blog_posts ADD COLUMN ref_paper_title TEXT NOT NULL DEFAULT ''", []);
    let _ = db.execute("ALTER TABLE blog_posts ADD COLUMN is_markdown INTEGER NOT NULL DEFAULT 1", []);
    let _ = db.execute("ALTER TABLE blog_posts ADD COLUMN attachments TEXT NOT NULL DEFAULT ''", []);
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

        st.self_uni_draft = "清华大学".into();
        st.self_dept_draft = "电子系".into();
        st.save_self_affiliation("u1");
        assert_eq!(st.profile.display_university(), "清华大学");
        assert!(!st.profile.edu_verified);

        st.new_pool_title = "清华校内私密池".into();
        st.new_pool_campus_only = true;
        st.create_pool("u1", "Alice");
        assert!(st.pools.is_empty());

        st.edu_email_draft = "alice@mails.tsinghua.edu.cn".into();
        st.send_edu_code();
        let code = st.edu_pending_code.as_ref().unwrap().1.clone();
        st.edu_code_draft = code;
        st.verify_edu_code("u1");
        assert!(st.profile.edu_verified);
        assert_eq!(st.profile.edu_university, "清华大学");

        st.new_pool_title = "清华校内私密池".into();
        st.new_pool_tags = "芯片,光学".into();
        st.new_pool_campus_only = true;
        st.create_pool("u1", "Alice");
        assert_eq!(st.pools.len(), 1);
        assert!(st.can_access_pool(&st.pools[0]));

        st.endorse_max_uses_draft = 5;
        st.create_endorse_code("u1", "Alice");
        let endorse_code = st.endorse_codes[0].code.clone();

        let mut st2 = CommunityState::open_store(&dir, "u2");
        st2.endorse_redeem_draft = endorse_code;
        st2.redeem_endorse_code("u2");
        assert!(st2.profile.endorsed);
        assert_eq!(st2.profile.endorsed_university, "清华大学");
        assert!(!st2.profile.edu_verified);
        assert!(!st2.can_access_pool(&st2.pools[0]));

        // Pool comments + delete + @mention notification
        let pool_id = st.pools[0].id.clone();
        st.pool_comment_draft = "建议补充2026新论文 @Bob".into();
        st.add_pool_comment(&pool_id, "u1", "Alice");
        assert_eq!(st.pool_comments.len(), 1);
        assert!(!st.notifications.is_empty());

        // Blog post + like + comment + my_comments
        st.new_post_title = "SPAD 论文精读笔记".into();
        st.new_post_body = "# 核心思想\n- 低延迟事件流".into();
        st.publish_post("u1", "Alice");
        assert_eq!(st.posts.len(), 1);
        let post_id = st.posts[0].id.clone();
        st.toggle_like(&post_id, "u1");
        assert_eq!(st.posts[0].likes_count, 1);
        st.new_comment_draft = "写得很清楚！".into();
        st.post_comment(&post_id, "u1", "Alice");
        assert_eq!(st.comments.len(), 1);
        assert_eq!(st.my_comments.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
