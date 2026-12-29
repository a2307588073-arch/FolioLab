//! Local + Cloud Public Library Pools, Academic Blog, Message Center (Bilibili/WeChat style),
//! User Profiles (Weibo/Douyin style), Media/GIF rendering, and 3,240+ Chinese schools directory.

use crate::collab::community_proto::{
    match_edu_cn_university, BlogComment, BlogPost, DirectMessage, EndorseCodeRecord,
    MessageSettings, NotificationItem, PoolComment, PoolFolder, PublicPool, PublicPoolPaper,
    VerificationProfile,
};
use crate::models::now;
use crate::theme::AccentPreset;
use eframe::egui;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Curated Ministry of Education Chinese universities & vocational colleges (3,240 entries, MIT).
const CN_SCHOOLS_RAW: &str = include_str!("../assets/cn_schools.txt");

static CN_SCHOOLS_INDEX: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();

pub(crate) fn search_cn_schools(query: &str, limit: usize) -> Vec<(&'static str, &'static str)> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let list = CN_SCHOOLS_INDEX.get_or_init(|| {
        CN_SCHOOLS_RAW
            .lines()
            .filter_map(|line| line.split_once('|'))
            .map(|(n, c)| (n.trim(), c.trim()))
            .filter(|(n, _)| !n.is_empty())
            .collect()
    });
    let ql = q.to_lowercase();
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for &(name, city) in list {
        let nl = name.to_lowercase();
        if nl.starts_with(&ql) {
            prefix.push((name, city));
        } else if nl.contains(&ql) || city.to_lowercase().contains(&ql) {
            contains.push((name, city));
        }
        if prefix.len() >= limit {
            break;
        }
    }
    prefix.extend(contains);
    prefix.truncate(limit);
    prefix
}

/// Extract First Author + Corresponding Author (or First Author only if corresponding cannot be located).
pub(crate) fn format_authors_first_and_corr(authors: &str) -> String {
    let parts: Vec<&str> = authors
        .split([';', '；', ',', '，'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    let first = parts[0].trim_end_matches(['*', '†', '‡']).trim();
    if parts.len() == 1 {
        return first.to_owned();
    }
    let corr = parts
        .iter()
        .skip(1)
        .find(|a| {
            let low = a.to_lowercase();
            a.contains('*')
                || a.contains('†')
                || low.contains("corresp")
                || a.contains("通讯")
        })
        .map(|a| a.trim_end_matches(['*', '†', '‡']).trim());
    if let Some(c) = corr {
        format!("{first}, {c} (通讯)")
    } else {
        format!("{first} 等")
    }
}

/// Format RFC3339 timestamp to crisp local-friendly `YYYY-MM-DD HH:MM`.
pub(crate) fn format_short_time(iso: &str) -> String {
    let trimmed = iso.trim();
    if trimmed.len() >= 16 {
        trimmed[..16].replace('T', " ")
    } else {
        trimmed.to_owned()
    }
}

pub(crate) const EMOJI_PRESETS: &[&str] = &[
    "👍", "👏", "🔥", "🎉", "💡", "📚", "🧪", "✨", "😄", "😂", "🤔", "😮", "🙏", "❤️", "⭐", "🚀",
];

/// Decoded image or animated GIF frames for inline comment/DM rendering.
pub(crate) struct DecodedMedia {
    pub frames: Vec<(egui::TextureHandle, u64)>, // (texture, delay_ms)
    pub size: egui::Vec2,
}

#[derive(Default)]
pub(crate) struct MediaCache {
    items: HashMap<String, Option<DecodedMedia>>,
}

impl MediaCache {
    pub fn paint_media(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        path: &str,
        max_w: f32,
        max_h: f32,
    ) -> Option<egui::Response> {
        if !self.items.contains_key(path) {
            let decoded = load_media_textures(ctx, path);
            self.items.insert(path.to_owned(), decoded);
        }
        let media = self.items.get(path)?.as_ref()?;
        if media.frames.is_empty() {
            return None;
        }
        let tex_id = if media.frames.len() == 1 {
            media.frames[0].0.id()
        } else {
            let total_ms: u64 = media.frames.iter().map(|(_, d)| (*d).max(40)).sum::<u64>().max(100);
            let now_ms = (ctx.input(|i| i.time) * 1000.0) as u64 % total_ms;
            let mut acc = 0u64;
            let mut chosen = 0usize;
            for (idx, (_, d)) in media.frames.iter().enumerate() {
                acc += (*d).max(40);
                if now_ms < acc {
                    chosen = idx;
                    break;
                }
            }
            ctx.request_repaint_after(Duration::from_millis(60));
            media.frames[chosen].0.id()
        };
        let scale = (max_w / media.size.x.max(1.0))
            .min(max_h / media.size.y.max(1.0))
            .min(1.0);
        let disp = media.size * scale;
        let resp = ui.add(
            egui::Image::new(egui::load::SizedTexture::new(tex_id, disp))
                .corner_radius(egui::CornerRadius::same(6))
                .sense(egui::Sense::click()),
        );
        if resp.clicked() {
            let _ = open::that(path);
        }
        Some(resp)
    }
}

fn load_media_textures(ctx: &egui::Context, path: &str) -> Option<DecodedMedia> {
    let p = Path::new(path);
    if !p.is_file() {
        return None;
    }
    let bytes = std::fs::read(p).ok()?;
    let is_gif = p
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gif"));
    if is_gif {
        use image::AnimationDecoder;
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(&bytes)).ok()?;
        let raw_frames = decoder.into_frames().take(48);
        let mut frames = Vec::new();
        let mut sz = egui::vec2(120.0, 120.0);
        for (idx, f) in raw_frames.flatten().enumerate() {
            let (num, den) = f.delay().numer_denom_ms();
            let delay_ms = (num as u64 / (den.max(1) as u64)).clamp(40, 2000);
            let rgba = f.into_buffer();
            let (w, h) = rgba.dimensions();
            sz = egui::vec2(w as f32, h as f32);
            let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
            let tex = ctx.load_texture(
                format!("comm_gif_{path}_{idx}"),
                ci,
                egui::TextureOptions::LINEAR,
            );
            frames.push((tex, delay_ms));
        }
        if !frames.is_empty() {
            return Some(DecodedMedia { frames, size: sz });
        }
    }
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    let tex = ctx.load_texture(format!("comm_img_{path}"), ci, egui::TextureOptions::LINEAR);
    Some(DecodedMedia {
        frames: vec![(tex, 0)],
        size: egui::vec2(w as f32, h as f32),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommunityTab {
    Pools,
    Blog,
    Messages,
    Profile,
    Bookmarks,
    History,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MessageCategory {
    DirectMessages,
    Replies,
    Mentions,
    Likes,
    System,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProfileTab {
    Posts,
    Bookmarks,
    Comments,
    Edit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommunitySettingsTab {
    Verification,
    Messages,
    Smtp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlogSubTab {
    Plaza,
    MyPosts,
    Drafts,
    Compose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PoolFilter {
    All,
    PublicOnly,
    CampusVerifiedOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PoolSort {
    ModifiedNewest,
    Title,
    YearNewest,
    Uploader,
}

#[derive(Clone, Debug)]
pub(crate) struct MyCommentEntry {
    pub kind: String, // "blog" | "pool"
    pub target_id: String,
    pub target_title: String,
    pub content: String,
    pub created_at: String,
}

#[derive(Clone, Debug)]
pub(crate) struct HistoryEntry {
    pub kind: String, // "paper" | "blog"
    pub target_id: String,
    pub title: String,
    pub visited_at: String,
}

pub(crate) struct CommunityState {
    pub open: bool,
    pub tab: CommunityTab,
    pub sidebar_collapsed: bool,
    pub search_expanded: bool,
    pub global_search: String,
    pub blog_sub_tab: BlogSubTab,
    pub msg_category: MessageCategory,
    pub profile_tab: ProfileTab,
    pub viewing_user_name: Option<String>, // None = self; Some(name) = other user's profile
    pub settings_tab: CommunitySettingsTab,
    pub data_dir: PathBuf,
    pub db: Option<Connection>,
    pub media_cache: MediaCache,

    pub profile: VerificationProfile,
    pub endorse_codes: Vec<EndorseCodeRecord>,
    pub pools: Vec<PublicPool>,
    pub pool_folders: Vec<PoolFolder>,
    pub selected_pool_id: Option<String>,
    pub selected_pool_folder_id: Option<String>,
    pub selected_pool_paper_id: Option<String>,
    pub selected_pool_paper_ids: HashSet<String>,
    pub pool_sort: PoolSort,
    pub pool_papers: Vec<PublicPoolPaper>,
    pub pool_comments: Vec<PoolComment>,
    pub pool_comment_draft: String,
    pub pool_comment_media: Vec<String>,
    pub show_pool_emoji: bool,
    pub pool_tag_filter: Option<String>,
    pub pool_filter: PoolFilter,

    // Pool dialogs (subfolder, edit pool, edit paper)
    pub new_pool_folder_open: bool,
    pub new_pool_folder_name: String,
    pub editing_pool_id: Option<String>,
    pub edit_pool_title: String,
    pub edit_pool_desc: String,
    pub edit_pool_tags: String,
    pub editing_paper_id: Option<String>,
    pub edit_paper_title: String,
    pub edit_paper_authors: String,
    pub edit_paper_year: String,
    pub edit_paper_journal: String,
    pub edit_paper_doi: String,

    pub posts: Vec<BlogPost>,
    pub selected_post_id: Option<String>,
    pub comments: Vec<BlogComment>,
    pub my_comments: Vec<MyCommentEntry>,
    pub notifications: Vec<NotificationItem>,
    pub direct_messages: Vec<DirectMessage>,
    pub active_dm_peer: Option<String>,
    pub new_dm_peer_draft: String,
    pub dm_input_draft: String,
    pub dm_media_draft: Vec<String>,
    pub show_dm_emoji: bool,
    pub msg_settings: MessageSettings,
    pub history: Vec<HistoryEntry>,
    pub blog_search: String,
    pub feedback: Option<(bool, String)>,
    pub feedback_expires_at: Option<Instant>,

    // Window state
    pub applied_theme: Option<(bool, AccentPreset)>,
    pub last_pos: Option<egui::Pos2>,
    pub last_size: Option<egui::Vec2>,
    pub open_frames: u8,
    pub detached_post_ids: Vec<String>,
    pub nickname_draft: String,

    // Channel 1 (.edu.cn)
    pub edu_email_draft: String,
    pub edu_code_draft: String,
    pub edu_pending_code: Option<(String, String, i64)>,
    pub edu_sent_hint: String,
    pub smtp_host: String,
    pub smtp_port: String,
    pub smtp_user: String,
    pub smtp_pass: String,

    // Channel 2 (Alumni invite code)
    pub endorse_max_uses_draft: u32,
    pub endorse_redeem_draft: String,

    // Channel 3 (Unverified self affiliation + optional campus + bio)
    pub self_uni_draft: String,
    pub self_dept_draft: String,
    pub self_campus_draft: String,
    pub bio_draft: String,
    pub interests_draft: String,
    pub show_school_popup: bool,

    // Create pool
    pub show_create_pool: bool,
    pub new_pool_title: String,
    pub new_pool_desc: String,
    pub new_pool_uni: String,
    pub new_pool_dept: String,
    pub new_pool_tags: String,
    pub new_pool_campus_only: bool,

    // Blog composer + publish settings modal
    pub editing_post_id: Option<String>,
    pub new_post_title: String,
    pub new_post_tags: String,
    pub new_post_summary: String,
    pub new_post_visibility: String,
    pub new_post_body: String,
    pub new_post_is_markdown: bool,
    pub new_post_split_preview: bool,
    pub new_post_attachments: Vec<String>,
    pub new_post_pool_id: Option<String>,
    pub new_post_ref_paper_title: String,
    pub new_post_notify_user: Option<String>,
    pub show_publish_modal: bool,

    // Blog comment composer
    pub new_comment_draft: String,
    pub new_comment_media: Vec<String>,
    pub show_blog_emoji: bool,
    pub reply_to_comment_id: Option<String>,
    pub reply_to_author: Option<String>,
    pub focus_comment_input: bool,

    // Inline reply in Message Center
    pub quick_reply_id: Option<String>,
    pub quick_reply_text: String,
}

impl CommunityState {
    pub fn open_store(data_dir: &Path, user_id: &str) -> Self {
        let _ = std::fs::create_dir_all(data_dir.join("community_pdfs"));
        let _ = std::fs::create_dir_all(data_dir.join("community_media"));
        let db_path = data_dir.join("community.sqlite3");
        let db = Connection::open(db_path).ok().and_then(|conn| {
            init_local_community_db(&conn).ok()?;
            Some(conn)
        });
        let mut state = Self {
            open: false,
            tab: CommunityTab::Pools,
            sidebar_collapsed: false,
            search_expanded: false,
            global_search: String::new(),
            blog_sub_tab: BlogSubTab::Plaza,
            msg_category: MessageCategory::DirectMessages,
            profile_tab: ProfileTab::Posts,
            viewing_user_name: None,
            settings_tab: CommunitySettingsTab::Verification,
            data_dir: data_dir.to_path_buf(),
            db,
            media_cache: MediaCache::default(),
            profile: VerificationProfile {
                user_id: user_id.to_owned(),
                ..Default::default()
            },
            endorse_codes: Vec::new(),
            pools: Vec::new(),
            pool_folders: Vec::new(),
            selected_pool_id: None,
            selected_pool_folder_id: None,
            selected_pool_paper_id: None,
            selected_pool_paper_ids: HashSet::new(),
            pool_sort: PoolSort::ModifiedNewest,
            pool_papers: Vec::new(),
            pool_comments: Vec::new(),
            pool_comment_draft: String::new(),
            pool_comment_media: Vec::new(),
            show_pool_emoji: false,
            pool_tag_filter: None,
            pool_filter: PoolFilter::All,
            new_pool_folder_open: false,
            new_pool_folder_name: String::new(),
            editing_pool_id: None,
            edit_pool_title: String::new(),
            edit_pool_desc: String::new(),
            edit_pool_tags: String::new(),
            editing_paper_id: None,
            edit_paper_title: String::new(),
            edit_paper_authors: String::new(),
            edit_paper_year: String::new(),
            edit_paper_journal: String::new(),
            edit_paper_doi: String::new(),
            posts: Vec::new(),
            selected_post_id: None,
            comments: Vec::new(),
            my_comments: Vec::new(),
            notifications: Vec::new(),
            direct_messages: Vec::new(),
            active_dm_peer: None,
            new_dm_peer_draft: String::new(),
            dm_input_draft: String::new(),
            dm_media_draft: Vec::new(),
            show_dm_emoji: false,
            msg_settings: MessageSettings::default(),
            history: Vec::new(),
            blog_search: String::new(),
            feedback: None,
            feedback_expires_at: None,
            applied_theme: None,
            last_pos: None,
            last_size: None,
            open_frames: 0,
            detached_post_ids: Vec::new(),
            nickname_draft: String::new(),
            edu_email_draft: String::new(),
            edu_code_draft: String::new(),
            edu_pending_code: None,
            edu_sent_hint: String::new(),
            smtp_host: std::env::var("FOLIOLAB_SMTP_HOST").unwrap_or_default(),
            smtp_port: std::env::var("FOLIOLAB_SMTP_PORT").unwrap_or_else(|_| "587".into()),
            smtp_user: std::env::var("FOLIOLAB_SMTP_USER").unwrap_or_default(),
            smtp_pass: std::env::var("FOLIOLAB_SMTP_PASS").unwrap_or_default(),
            endorse_max_uses_draft: 10,
            endorse_redeem_draft: String::new(),
            self_uni_draft: String::new(),
            self_dept_draft: String::new(),
            self_campus_draft: String::new(),
            bio_draft: String::new(),
            interests_draft: String::new(),
            show_school_popup: false,
            show_create_pool: false,
            new_pool_title: String::new(),
            new_pool_desc: String::new(),
            new_pool_uni: String::new(),
            new_pool_dept: String::new(),
            new_pool_tags: String::new(),
            new_pool_campus_only: false,
            editing_post_id: None,
            new_post_title: String::new(),
            new_post_tags: String::new(),
            new_post_summary: String::new(),
            new_post_visibility: "public".into(),
            new_post_body: String::new(),
            new_post_is_markdown: true,
            new_post_split_preview: false,
            new_post_attachments: Vec::new(),
            new_post_pool_id: None,
            new_post_ref_paper_title: String::new(),
            new_post_notify_user: None,
            show_publish_modal: false,
            new_comment_draft: String::new(),
            new_comment_media: Vec::new(),
            show_blog_emoji: false,
            reply_to_comment_id: None,
            reply_to_author: None,
            focus_comment_input: false,
            quick_reply_id: None,
            quick_reply_text: String::new(),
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

    pub fn unread_count_by_kind(&self, kind: &str) -> usize {
        self.notifications
            .iter()
            .filter(|n| !n.read && n.kind == kind)
            .count()
    }

    pub fn unread_dm_count(&self) -> usize {
        self.direct_messages.iter().filter(|m| !m.read).count()
    }

    pub fn total_unread_count(&self) -> usize {
        self.notifications.iter().filter(|n| !n.read).count() + self.unread_dm_count()
    }

    /// Copy picked image/GIF into `community_media/` so comments/DMs remain valid even if original file moves.
    pub fn pick_media_files(&self) -> Vec<String> {
        let Some(files) = rfd::FileDialog::new()
            .add_filter("图片 / GIF", &["png", "jpg", "jpeg", "gif", "webp"])
            .pick_files()
        else {
            return Vec::new();
        };
        let media_dir = self.data_dir.join("community_media");
        let _ = std::fs::create_dir_all(&media_dir);
        let mut out = Vec::new();
        for src in files {
            let ext = src
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("png")
                .to_ascii_lowercase();
            let dst = media_dir.join(format!("{}.{ext}", Uuid::new_v4().simple()));
            if std::fs::copy(&src, &dst).is_ok() {
                out.push(dst.to_string_lossy().into_owned());
            }
        }
        out
    }

    pub fn reload_local(&mut self, user_id: &str) {
        let Some(db) = &self.db else { return };
        self.profile = db
            .query_row(
                "SELECT user_id, edu_email, edu_university, edu_verified, endorsed, endorsed_university,
                        endorsed_lab, endorsed_by, self_university, self_department,
                        COALESCE(self_campus, ''), COALESCE(bio, ''), COALESCE(research_interests, '')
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
                        self_campus: r.get(10)?,
                        bio: r.get(11)?,
                        research_interests: r.get(12)?,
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
        if self.self_campus_draft.is_empty() {
            self.self_campus_draft = self.profile.self_campus.clone();
        }
        if self.bio_draft.is_empty() {
            self.bio_draft = self.profile.bio.clone();
        }
        if self.interests_draft.is_empty() {
            self.interests_draft = self.profile.research_interests.clone();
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
            "SELECT p.id, p.pool_id, COALESCE(p.ref_paper_title, ''), p.title,
                    COALESCE(p.summary, ''), COALESCE(p.visibility, 'public'), p.content_md,
                    COALESCE(p.is_markdown, 1), COALESCE(p.attachments, ''), p.tags,
                    p.author_id, p.author_name, p.author_university, p.author_edu_verified,
                    p.author_endorsed, p.created_at,
                    (SELECT COUNT(*) FROM blog_likes l WHERE l.post_id = p.id),
                    (SELECT EXISTS(SELECT 1 FROM blog_likes l WHERE l.post_id = p.id AND l.user_id = ?1)),
                    (SELECT EXISTS(SELECT 1 FROM blog_bookmarks b WHERE b.post_id = p.id AND b.user_id = ?1)),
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
                        summary: r.get(4)?,
                        visibility: r.get(5)?,
                        content_md: r.get(6)?,
                        is_markdown: r.get::<_, i64>(7)? != 0,
                        attachments: r.get(8)?,
                        tags: r.get(9)?,
                        author_id: r.get(10)?,
                        author_name: r.get(11)?,
                        author_university: r.get(12)?,
                        author_edu_verified: r.get::<_, i64>(13)? != 0,
                        author_endorsed: r.get::<_, i64>(14)? != 0,
                        created_at: r.get(15)?,
                        likes_count: r.get::<_, i64>(16)?.max(0) as usize,
                        liked_by_me: r.get::<_, i64>(17)? != 0,
                        bookmarked_by_me: r.get::<_, i64>(18)? != 0,
                        comment_count: r.get::<_, i64>(19)?.max(0) as usize,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }

        // My comments across blogs & pools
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

        if let Ok(mut stmt) = db.prepare(
            "SELECT id, target_user_name, from_user_name, kind, title, content, ref_pool_id, ref_post_id, is_read, created_at
             FROM community_notifications ORDER BY created_at DESC LIMIT 200",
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

        if let Ok(mut stmt) = db.prepare(
            "SELECT id, peer_name, from_name, to_name, content, COALESCE(media_json, '[]'), is_read, created_at
             FROM direct_messages ORDER BY created_at ASC LIMIT 500",
        ) {
            self.direct_messages = stmt
                .query_map([], |r| {
                    let media_raw: String = r.get(5)?;
                    let media_paths = serde_json::from_str(&media_raw).unwrap_or_default();
                    Ok(DirectMessage {
                        id: r.get(0)?,
                        peer_name: r.get(1)?,
                        from_name: r.get(2)?,
                        to_name: r.get(3)?,
                        content: r.get(4)?,
                        media_paths,
                        read: r.get::<_, i64>(6)? != 0,
                        created_at: r.get(7)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }

        if let Ok(mut stmt) = db.prepare(
            "SELECT kind, target_id, title, visited_at FROM view_history ORDER BY visited_at DESC LIMIT 100",
        ) {
            self.history = stmt
                .query_map([], |r| {
                    Ok(HistoryEntry {
                        kind: r.get(0)?,
                        target_id: r.get(1)?,
                        title: r.get(2)?,
                        visited_at: r.get(3)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }

        if let Some(pid) = self.selected_pool_id.clone() {
            self.load_pool_folders(&pid);
            self.load_pool_papers(&pid);
            self.load_pool_comments(&pid, user_id);
        }
        if let Some(post_id) = self.selected_post_id.clone() {
            self.load_post_comments(&post_id, user_id);
        }
    }

    pub fn load_pool_folders(&mut self, pool_id: &str) {
        let Some(db) = &self.db else { return };
        if let Ok(mut stmt) = db.prepare(
            "SELECT id, pool_id, parent_id, name, created_at FROM pool_folders WHERE pool_id = ?1 ORDER BY name COLLATE NOCASE",
        ) {
            self.pool_folders = stmt
                .query_map([pool_id], |r| {
                    Ok(PoolFolder {
                        id: r.get(0)?,
                        pool_id: r.get(1)?,
                        parent_id: r.get(2)?,
                        name: r.get(3)?,
                        created_at: r.get(4)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
    }

    pub fn load_pool_papers(&mut self, pool_id: &str) {
        let Some(db) = &self.db else { return };
        if let Ok(mut stmt) = db.prepare(
            "SELECT id, pool_id, folder_id, COALESCE(sha256, ''), COALESCE(pdf_path, ''),
                    title, authors, year, journal, doi, abstract_text, contributor_id,
                    contributor_name, created_at, COALESCE(updated_at, created_at)
             FROM public_pool_papers WHERE pool_id = ?1 ORDER BY COALESCE(updated_at, created_at) DESC",
        ) {
            self.pool_papers = stmt
                .query_map([pool_id], |r| {
                    Ok(PublicPoolPaper {
                        id: r.get(0)?,
                        pool_id: r.get(1)?,
                        folder_id: r.get(2)?,
                        sha256: r.get(3)?,
                        pdf_path: r.get(4)?,
                        title: r.get(5)?,
                        authors: r.get(6)?,
                        year: r.get(7)?,
                        journal: r.get(8)?,
                        doi: r.get(9)?,
                        abstract_text: r.get(10)?,
                        contributor_id: r.get(11)?,
                        contributor_name: r.get(12)?,
                        created_at: r.get(13)?,
                        updated_at: r.get(14)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
    }

    pub fn load_pool_comments(&mut self, pool_id: &str, user_id: &str) {
        let Some(db) = &self.db else { return };
        if let Ok(mut stmt) = db.prepare(
            "SELECT c.id, c.pool_id, c.author_id, c.author_name, c.author_university, c.author_edu_verified,
                    c.content, COALESCE(c.media_json, '[]'),
                    (SELECT COUNT(*) FROM comment_likes l WHERE l.comment_id = c.id),
                    (SELECT EXISTS(SELECT 1 FROM comment_likes l WHERE l.comment_id = c.id AND l.user_id = ?2)),
                    c.created_at
             FROM pool_comments c WHERE c.pool_id = ?1 ORDER BY c.created_at ASC",
        ) {
            self.pool_comments = stmt
                .query_map(params![pool_id, user_id], |r| {
                    let media_raw: String = r.get(7)?;
                    Ok(PoolComment {
                        id: r.get(0)?,
                        pool_id: r.get(1)?,
                        author_id: r.get(2)?,
                        author_name: r.get(3)?,
                        author_university: r.get(4)?,
                        author_edu_verified: r.get::<_, i64>(5)? != 0,
                        content: r.get(6)?,
                        media_paths: serde_json::from_str(&media_raw).unwrap_or_default(),
                        likes_count: r.get::<_, i64>(8)?.max(0) as usize,
                        liked_by_me: r.get::<_, i64>(9)? != 0,
                        created_at: r.get(10)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
    }

    pub fn load_post_comments(&mut self, post_id: &str, user_id: &str) {
        let Some(db) = &self.db else { return };
        if let Ok(mut stmt) = db.prepare(
            "SELECT c.id, c.post_id, c.parent_comment_id, c.author_id, c.author_name, c.author_university,
                    c.author_edu_verified, c.author_endorsed, c.content, COALESCE(c.media_json, '[]'),
                    (SELECT COUNT(*) FROM comment_likes l WHERE l.comment_id = c.id),
                    (SELECT EXISTS(SELECT 1 FROM comment_likes l WHERE l.comment_id = c.id AND l.user_id = ?2)),
                    c.created_at
             FROM blog_comments c WHERE c.post_id = ?1 ORDER BY c.created_at ASC",
        ) {
            self.comments = stmt
                .query_map(params![post_id, user_id], |r| {
                    let media_raw: String = r.get(9)?;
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
                        media_paths: serde_json::from_str(&media_raw).unwrap_or_default(),
                        likes_count: r.get::<_, i64>(10)?.max(0) as usize,
                        liked_by_me: r.get::<_, i64>(11)? != 0,
                        created_at: r.get(12)?,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
        }
    }

    pub fn record_history(&mut self, kind: &str, target_id: &str, title: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO view_history(kind, target_id, title, visited_at)
                 VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(kind, target_id) DO UPDATE SET title=excluded.title, visited_at=excluded.visited_at",
                params![kind, target_id, title, now()],
            );
        }
        self.reload_local(user_id);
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
                    self.edu_sent_hint = format!("已发送验证码至 {email}（{university}）");
                    self.set_feedback(true, format!("验证码已发送至 {email}"));
                }
                Err(err) => {
                    self.edu_sent_hint = format!("SMTP 发送失败：{err}");
                    self.set_feedback(false, format!("邮件发送失败：{err}"));
                }
            }
        } else {
            self.edu_sent_hint = format!("{university} · 未配置 SMTP（测试验证码：{code}）");
            self.set_feedback(true, format!("已生成测试验证码：{code}（配置 SMTP 后将直发邮箱）"));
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
        self.push_notification(
            user_id,
            "系统",
            "system",
            "高校教育邮箱认证通过",
            &format!("已成功认证「{university}」教育邮箱。"),
            None,
            None,
        );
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
                params![code, user_id, creator_name, self.profile.edu_university, max_uses, now()],
            );
        }
        self.reload_local(user_id);
        self.set_feedback(true, format!("已生成校友邀请码：{code}"));
    }

    /// Delete/revoke a generated alumni invite code (Image #2 fix).
    pub fn delete_endorse_code(&mut self, code: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute("DELETE FROM endorse_codes WHERE code = ?1", [code]);
        }
        self.reload_local(user_id);
        self.set_feedback(true, format!("已删除邀请码 {code}"));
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
        let campus = self.self_campus_draft.trim().to_owned();
        let bio = self.bio_draft.trim().to_owned();
        let interests = self.interests_draft.trim().to_owned();
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO user_verification(user_id, self_university, self_department, self_campus, bio, research_interests, updated_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(user_id) DO UPDATE SET
                   self_university = excluded.self_university,
                   self_department = excluded.self_department,
                   self_campus = excluded.self_campus,
                   bio = excluded.bio,
                   research_interests = excluded.research_interests,
                   updated_at = excluded.updated_at",
                params![user_id, uni, dept, campus, bio, interests, now()],
            );
        }
        self.reload_local(user_id);
        self.set_feedback(true, "已保存资料");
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
        self.selected_pool_folder_id = None;
        self.reload_local(user_id);
        self.set_feedback(true, "已创建文库池");
    }

    pub fn update_pool(&mut self, pool_id: &str, title: &str, desc: &str, tags: &str, user_id: &str) {
        let t = title.trim();
        if t.is_empty() {
            return;
        }
        let clean_tags: String = tags
            .split([',', '，', ';', '；'])
            .map(|s| s.trim().chars().take(12).collect::<String>())
            .filter(|s| !s.is_empty())
            .take(3)
            .collect::<Vec<_>>()
            .join(",");
        if let Some(db) = &self.db {
            let _ = db.execute(
                "UPDATE public_pools SET title=?1, description=?2, tags=?3 WHERE id=?4",
                params![t, desc.trim(), clean_tags, pool_id],
            );
        }
        self.editing_pool_id = None;
        self.reload_local(user_id);
        self.set_feedback(true, "已更新文库池");
    }

    pub fn delete_pool(&mut self, pool_id: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute("DELETE FROM public_pools WHERE id = ?1", [pool_id]);
        }
        if self.selected_pool_id.as_deref() == Some(pool_id) {
            self.selected_pool_id = None;
            self.selected_pool_folder_id = None;
            self.selected_pool_paper_id = None;
            self.pool_papers.clear();
            self.pool_folders.clear();
            self.pool_comments.clear();
        }
        self.reload_local(user_id);
        self.set_feedback(true, "已删除文库池");
    }

    pub fn create_pool_folder(
        &mut self,
        pool_id: &str,
        parent_id: Option<String>,
        name: &str,
        user_id: &str,
    ) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO pool_folders(id, pool_id, parent_id, name, created_at) VALUES(?1, ?2, ?3, ?4, ?5)",
                params![Uuid::new_v4().to_string(), pool_id, parent_id, name, now()],
            );
        }
        self.new_pool_folder_open = false;
        self.new_pool_folder_name.clear();
        self.reload_local(user_id);
        self.set_feedback(true, format!("已新建子目录「{name}」"));
    }

    pub fn delete_pool_folder(&mut self, folder_id: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute(
                "UPDATE public_pool_papers SET folder_id = NULL WHERE folder_id = ?1",
                [folder_id],
            );
            let _ = db.execute("DELETE FROM pool_folders WHERE id = ?1", [folder_id]);
        }
        if self.selected_pool_folder_id.as_deref() == Some(folder_id) {
            self.selected_pool_folder_id = None;
        }
        self.reload_local(user_id);
        self.set_feedback(true, "已删除子目录（文献已保留在根目录）");
    }

    fn store_community_pdf(&self, src: &Path) -> (String, String) {
        if !src.is_file() {
            return (String::new(), String::new());
        }
        let hash = crate::pdf_tools::file_hash(src).unwrap_or_default();
        let dir = self.data_dir.join("community_pdfs");
        let _ = std::fs::create_dir_all(&dir);
        let file_name = if hash.len() == 64 {
            format!("{hash}.pdf")
        } else {
            format!("{}.pdf", Uuid::new_v4().simple())
        };
        let dst = dir.join(file_name);
        if !dst.exists() {
            let _ = std::fs::copy(src, &dst);
        }
        (hash, dst.to_string_lossy().into_owned())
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
                self.set_feedback(false, "需通过通道 1（.edu.cn）认证后方可上传到该校内私密池");
                return;
            }
        }
        let (sha256, pdf_path) = if !paper.pdf_path.trim().is_empty() {
            self.store_community_pdf(Path::new(&paper.pdf_path))
        } else {
            (paper.file_hash.clone(), String::new())
        };
        let ts = now();
        let folder_id = if self.selected_pool_id.as_deref() == Some(pool_id) {
            self.selected_pool_folder_id.clone()
        } else {
            None
        };
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO public_pool_papers(id, pool_id, folder_id, sha256, pdf_path, title, authors, year, journal, doi, abstract_text, contributor_id, contributor_name, created_at, updated_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    Uuid::new_v4().to_string(),
                    pool_id,
                    folder_id,
                    sha256,
                    pdf_path,
                    paper.title,
                    paper.authors,
                    paper.year,
                    paper.journal,
                    paper.doi,
                    paper.abstract_text,
                    user_id,
                    user_name,
                    ts,
                    ts
                ],
            );
        }
        self.reload_local(user_id);
        self.set_feedback(true, format!("已上传「{}」", paper.title));
    }

    pub fn upload_pdf_paths_to_pool(
        &mut self,
        pool_id: &str,
        files: Vec<PathBuf>,
        user_id: &str,
        user_name: &str,
    ) {
        let mut count = 0usize;
        for file in files {
            if !file.is_file() {
                continue;
            }
            let extracted = crate::pdf_tools::extract_text(&file, 400_000);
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
                pdf_path: file.to_string_lossy().into_owned(),
                ..Default::default()
            };
            self.contribute_paper_to_pool(pool_id, &paper, user_id, user_name);
            count += 1;
        }
        if count > 0 {
            self.set_feedback(true, format!("已上传 {count} 篇文献"));
        }
    }

    pub fn upload_pdfs_to_pool(&mut self, pool_id: &str, user_id: &str, user_name: &str) {
        let Some(files) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_files()
        else {
            return;
        };
        self.upload_pdf_paths_to_pool(pool_id, files, user_id, user_name);
    }

    pub fn delete_pool_papers(&mut self, ids: &[String], user_id: &str) {
        if let Some(db) = &self.db {
            for id in ids {
                let _ = db.execute("DELETE FROM public_pool_papers WHERE id = ?1", [id]);
            }
        }
        if let Some(sel) = &self.selected_pool_paper_id {
            if ids.contains(sel) {
                self.selected_pool_paper_id = None;
            }
        }
        for id in ids {
            self.selected_pool_paper_ids.remove(id);
        }
        self.reload_local(user_id);
        self.set_feedback(true, format!("已删除 {} 篇文献", ids.len()));
    }

    pub fn move_pool_paper(&mut self, paper_id: &str, folder_id: Option<String>, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute(
                "UPDATE public_pool_papers SET folder_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![folder_id, now(), paper_id],
            );
        }
        self.reload_local(user_id);
        self.set_feedback(true, "已移动文献");
    }

    pub fn update_pool_paper(
        &mut self,
        paper_id: &str,
        title: &str,
        authors: &str,
        year: &str,
        journal: &str,
        doi: &str,
        user_id: &str,
    ) {
        if let Some(db) = &self.db {
            let _ = db.execute(
                "UPDATE public_pool_papers SET title=?1, authors=?2, year=?3, journal=?4, doi=?5, updated_at=?6 WHERE id=?7",
                params![
                    title.trim(),
                    authors.trim(),
                    year.trim(),
                    journal.trim(),
                    doi.trim(),
                    now(),
                    paper_id
                ],
            );
        }
        self.editing_paper_id = None;
        self.reload_local(user_id);
        self.set_feedback(true, "已更新文献信息");
    }

    pub fn enrich_pool_paper_online(&mut self, paper: &PublicPoolPaper, user_id: &str) {
        let pdf_p = (!paper.pdf_path.trim().is_empty()).then(|| PathBuf::from(&paper.pdf_path));
        match crate::pdf_tools::fetch_online_metadata(
            &paper.title,
            &paper.doi,
            &paper.journal,
            pdf_p.as_deref(),
        ) {
            Ok(meta) => {
                let title = meta.title.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| paper.title.clone());
                let authors = meta.authors.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| paper.authors.clone());
                let year = meta.year.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| paper.year.clone());
                let journal = meta.journal.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| paper.journal.clone());
                let doi = meta.doi.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| paper.doi.clone());
                self.update_pool_paper(&paper.id, &title, &authors, &year, &journal, &doi, user_id);
                self.set_feedback(true, "已联网补全作者与期刊信息");
            }
            Err(err) => self.set_feedback(false, format!("联网补全失败：{err}")),
        }
    }

    pub fn add_pool_comment(&mut self, pool_id: &str, user_id: &str, author_name: &str) {
        let content = self.pool_comment_draft.trim().to_owned();
        if content.is_empty() && self.pool_comment_media.is_empty() {
            return;
        }
        let media_json = serde_json::to_string(&self.pool_comment_media).unwrap_or_else(|_| "[]".into());
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO pool_comments(id, pool_id, author_id, author_name, author_university, author_edu_verified, content, media_json, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    Uuid::new_v4().to_string(),
                    pool_id,
                    user_id,
                    author_name,
                    self.profile.display_university(),
                    if self.profile.edu_verified { 1 } else { 0 },
                    content,
                    media_json,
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
        self.emit_mentions(&content, author_name, "mention", &pool_title, Some(pool_id), None);
        self.pool_comment_draft.clear();
        self.pool_comment_media.clear();
        self.reload_local(user_id);
    }

    pub fn delete_pool_comment(&mut self, comment_id: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute("DELETE FROM pool_comments WHERE id = ?1", [comment_id]);
        }
        self.reload_local(user_id);
        self.set_feedback(true, "已删除留言");
    }

    pub fn delete_blog_comment(&mut self, comment_id: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute("DELETE FROM blog_comments WHERE id = ?1", [comment_id]);
        }
        self.reload_local(user_id);
        self.set_feedback(true, "已删除评论");
    }

    pub fn toggle_comment_like(
        &mut self,
        comment_id: &str,
        comment_author: &str,
        liker_id: &str,
        liker_name: &str,
        ref_post_id: Option<&str>,
        ref_pool_id: Option<&str>,
    ) {
        if let Some(db) = &self.db {
            let existed: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM comment_likes WHERE comment_id = ?1 AND user_id = ?2)",
                    params![comment_id, liker_id],
                    |r| r.get::<_, i64>(0).map(|v| v != 0),
                )
                .unwrap_or(false);
            if existed {
                let _ = db.execute(
                    "DELETE FROM comment_likes WHERE comment_id = ?1 AND user_id = ?2",
                    params![comment_id, liker_id],
                );
            } else {
                let _ = db.execute(
                    "INSERT OR IGNORE INTO comment_likes(comment_id, user_id) VALUES(?1, ?2)",
                    params![comment_id, liker_id],
                );
                if self.msg_settings.notify_like {
                    self.push_notification(
                        comment_author,
                        liker_name,
                        "like",
                        &format!("{liker_name} 赞了你的评论"),
                        "",
                        ref_pool_id,
                        ref_post_id,
                    );
                }
            }
        }
        self.reload_local(liker_id);
    }

    pub fn publish_post(&mut self, user_id: &str, author_name: &str) {
        let title = self.new_post_title.trim().to_owned();
        let body = self.new_post_body.trim().to_owned();
        if title.is_empty() || body.is_empty() {
            self.set_feedback(false, "请填写标题和正文");
            return;
        }
        let attachments = self.new_post_attachments.join("\n");
        // Strictly clear empty pool_id so unlinked posts NEVER display a bogus jump link (Image #6 fix!)
        let pool_id = self
            .new_post_pool_id
            .clone()
            .filter(|s| !s.trim().is_empty());
        let ref_paper = if pool_id.is_some() {
            self.new_post_ref_paper_title.trim().to_owned()
        } else {
            String::new()
        };
        let vis = if self.new_post_visibility.is_empty() {
            "public".to_owned()
        } else {
            self.new_post_visibility.clone()
        };
        let summary = self.new_post_summary.trim().to_owned();

        let post_id = if let Some(edit_id) = self.editing_post_id.take() {
            if let Some(db) = &self.db {
                let _ = db.execute(
                    "UPDATE blog_posts SET pool_id=?1, ref_paper_title=?2, title=?3, summary=?4, visibility=?5, content_md=?6, is_markdown=?7, attachments=?8, tags=?9 WHERE id=?10",
                    params![
                        pool_id,
                        ref_paper,
                        title,
                        summary,
                        vis,
                        body,
                        if self.new_post_is_markdown { 1 } else { 0 },
                        attachments,
                        self.new_post_tags.trim(),
                        edit_id
                    ],
                );
            }
            edit_id
        } else {
            let id = Uuid::new_v4().to_string();
            if let Some(db) = &self.db {
                let _ = db.execute(
                    "INSERT INTO blog_posts(id, pool_id, ref_paper_title, title, summary, visibility, content_md, is_markdown, attachments, tags, author_id, author_name, author_university, author_edu_verified, author_endorsed, created_at)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                    params![
                        id,
                        pool_id,
                        ref_paper,
                        title,
                        summary,
                        vis,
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
            id
        };

        if vis != "draft" {
            if let Some(notify_u) = self.new_post_notify_user.take() {
                self.push_notification(
                    &notify_u,
                    author_name,
                    "mention",
                    &format!("{author_name} 针对你的文献发表了博客"),
                    &title,
                    pool_id.as_deref(),
                    Some(&post_id),
                );
            }
            self.emit_mentions(&body, author_name, "mention", &title, pool_id.as_deref(), Some(&post_id));
        }

        self.new_post_title.clear();
        self.new_post_tags.clear();
        self.new_post_summary.clear();
        self.new_post_visibility = "public".into();
        self.new_post_body.clear();
        self.new_post_attachments.clear();
        self.new_post_pool_id = None;
        self.new_post_ref_paper_title.clear();
        self.show_publish_modal = false;
        self.selected_post_id = Some(post_id);
        self.blog_sub_tab = if vis == "draft" {
            BlogSubTab::Drafts
        } else {
            BlogSubTab::Plaza
        };
        self.reload_local(user_id);
        self.set_feedback(true, if vis == "draft" { "已存为草稿" } else { "已发布博客" });
    }

    pub fn delete_post(&mut self, post_id: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute("DELETE FROM blog_posts WHERE id = ?1", [post_id]);
        }
        if self.selected_post_id.as_deref() == Some(post_id) {
            self.selected_post_id = None;
            self.comments.clear();
        }
        self.reload_local(user_id);
        self.set_feedback(true, "已删除博客");
    }

    pub fn post_comment(&mut self, post_id: &str, user_id: &str, author_name: &str) {
        let content = self.new_comment_draft.trim().to_owned();
        if content.is_empty() && self.new_comment_media.is_empty() {
            return;
        }
        let target_reply_author = self.reply_to_author.clone();
        let final_content = if let Some(target_author) = &target_reply_author {
            if !content.is_empty() && !content.starts_with(&format!("@{target_author}")) {
                format!("@{target_author} {content}")
            } else {
                content
            }
        } else {
            content
        };
        let media_json = serde_json::to_string(&self.new_comment_media).unwrap_or_else(|_| "[]".into());
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO blog_comments(id, post_id, parent_comment_id, author_id, author_name, author_university, author_edu_verified, author_endorsed, content, media_json, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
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
                    media_json,
                    now()
                ],
            );
        }
        let post_info = self
            .posts
            .iter()
            .find(|p| p.id == post_id)
            .map(|p| (p.title.clone(), p.author_name.clone()));
        if let Some((post_title, post_author)) = post_info {
            let reply_target = target_reply_author.unwrap_or(post_author);
            if self.msg_settings.notify_reply {
                self.push_notification(
                    &reply_target,
                    author_name,
                    "reply",
                    &format!("{author_name} 回复了「{post_title}」"),
                    &final_content,
                    None,
                    Some(post_id),
                );
            }
            self.emit_mentions(&final_content, author_name, "mention", &post_title, None, Some(post_id));
        }
        self.new_comment_draft.clear();
        self.new_comment_media.clear();
        self.reply_to_comment_id = None;
        self.reply_to_author = None;
        self.reload_local(user_id);
    }

    pub fn toggle_like(&mut self, post_id: &str, user_id: &str, liker_name: &str) {
        let mut newly_liked = false;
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
                newly_liked = true;
            }
        }
        if newly_liked && self.msg_settings.notify_like {
            if let Some(p) = self.posts.iter().find(|x| x.id == post_id).cloned() {
                self.push_notification(
                    &p.author_name,
                    liker_name,
                    "like",
                    &format!("{liker_name} 赞了你的博客「{}」", p.title),
                    "",
                    None,
                    Some(post_id),
                );
            }
        }
        self.reload_local(user_id);
    }

    pub fn toggle_bookmark(&mut self, post_id: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let existed: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM blog_bookmarks WHERE post_id = ?1 AND user_id = ?2)",
                    params![post_id, user_id],
                    |r| r.get::<_, i64>(0).map(|v| v != 0),
                )
                .unwrap_or(false);
            if existed {
                let _ = db.execute(
                    "DELETE FROM blog_bookmarks WHERE post_id = ?1 AND user_id = ?2",
                    params![post_id, user_id],
                );
            } else {
                let _ = db.execute(
                    "INSERT OR IGNORE INTO blog_bookmarks(post_id, user_id, created_at) VALUES(?1, ?2, ?3)",
                    params![post_id, user_id, now()],
                );
            }
        }
        self.reload_local(user_id);
    }

    pub fn send_direct_message(&mut self, peer_name: &str, from_name: &str, user_id: &str) {
        let peer = peer_name.trim();
        let content = self.dm_input_draft.trim().to_owned();
        if peer.is_empty() || (content.is_empty() && self.dm_media_draft.is_empty()) {
            return;
        }
        let media_json = serde_json::to_string(&self.dm_media_draft).unwrap_or_else(|_| "[]".into());
        if let Some(db) = &self.db {
            let _ = db.execute(
                "INSERT INTO direct_messages(id, peer_name, from_name, to_name, content, media_json, is_read, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
                params![Uuid::new_v4().to_string(), peer, from_name, peer, content, media_json, now()],
            );
        }
        self.dm_input_draft.clear();
        self.dm_media_draft.clear();
        self.active_dm_peer = Some(peer.to_owned());
        self.reload_local(user_id);
    }

    pub fn mark_dm_peer_read(&mut self, peer_name: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute(
                "UPDATE direct_messages SET is_read = 1 WHERE peer_name = ?1",
                [peer_name],
            );
        }
        self.reload_local(user_id);
    }

    pub fn mark_kind_notifications_read(&mut self, kind: &str, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute(
                "UPDATE community_notifications SET is_read = 1 WHERE kind = ?1",
                [kind],
            );
        }
        self.reload_local(user_id);
    }

    pub fn mark_all_notifications_read(&mut self, user_id: &str) {
        if let Some(db) = &self.db {
            let _ = db.execute("UPDATE community_notifications SET is_read = 1", []);
            let _ = db.execute("UPDATE direct_messages SET is_read = 1", []);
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
        if !self.msg_settings.notify_mention {
            return;
        }
        for word in text.split_whitespace() {
            if let Some(rest) = word.strip_prefix('@') {
                let target = rest.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-');
                if !target.is_empty() {
                    self.push_notification(
                        target,
                        from_user,
                        kind,
                        &format!("{from_user} @了 {target} · {title}"),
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
        writeln!(writer, "{}\r", base64_encode(user.trim().as_bytes())).map_err(|e| e.to_string())?;
        let _ = read_line(&mut reader)?;
        writeln!(writer, "{}\r", base64_encode(pass.trim().as_bytes())).map_err(|e| e.to_string())?;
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
             self_campus TEXT NOT NULL DEFAULT '',
             bio TEXT NOT NULL DEFAULT '',
             research_interests TEXT NOT NULL DEFAULT '',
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
         CREATE TABLE IF NOT EXISTS pool_folders (
             id TEXT PRIMARY KEY,
             pool_id TEXT NOT NULL,
             parent_id TEXT,
             name TEXT NOT NULL,
             created_at TEXT NOT NULL,
             FOREIGN KEY(pool_id) REFERENCES public_pools(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS public_pool_papers (
             id TEXT PRIMARY KEY,
             pool_id TEXT NOT NULL,
             folder_id TEXT,
             sha256 TEXT NOT NULL DEFAULT '',
             pdf_path TEXT NOT NULL DEFAULT '',
             title TEXT NOT NULL,
             authors TEXT NOT NULL DEFAULT '',
             year TEXT NOT NULL DEFAULT '',
             journal TEXT NOT NULL DEFAULT '',
             doi TEXT NOT NULL DEFAULT '',
             abstract_text TEXT NOT NULL DEFAULT '',
             contributor_id TEXT NOT NULL,
             contributor_name TEXT NOT NULL,
             created_at TEXT NOT NULL,
             updated_at TEXT NOT NULL DEFAULT '',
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
             media_json TEXT NOT NULL DEFAULT '[]',
             created_at TEXT NOT NULL,
             FOREIGN KEY(pool_id) REFERENCES public_pools(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS blog_posts (
             id TEXT PRIMARY KEY,
             pool_id TEXT,
             ref_paper_title TEXT NOT NULL DEFAULT '',
             title TEXT NOT NULL,
             summary TEXT NOT NULL DEFAULT '',
             visibility TEXT NOT NULL DEFAULT 'public',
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
             media_json TEXT NOT NULL DEFAULT '[]',
             created_at TEXT NOT NULL,
             FOREIGN KEY(post_id) REFERENCES blog_posts(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS blog_likes (
             post_id TEXT NOT NULL,
             user_id TEXT NOT NULL,
             PRIMARY KEY (post_id, user_id),
             FOREIGN KEY(post_id) REFERENCES blog_posts(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS blog_bookmarks (
             post_id TEXT NOT NULL,
             user_id TEXT NOT NULL,
             created_at TEXT NOT NULL,
             PRIMARY KEY (post_id, user_id),
             FOREIGN KEY(post_id) REFERENCES blog_posts(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS comment_likes (
             comment_id TEXT NOT NULL,
             user_id TEXT NOT NULL,
             PRIMARY KEY (comment_id, user_id)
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
         );
         CREATE TABLE IF NOT EXISTS direct_messages (
             id TEXT PRIMARY KEY,
             peer_name TEXT NOT NULL,
             from_name TEXT NOT NULL,
             to_name TEXT NOT NULL,
             content TEXT NOT NULL,
             media_json TEXT NOT NULL DEFAULT '[]',
             is_read INTEGER NOT NULL DEFAULT 0,
             created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS view_history (
             kind TEXT NOT NULL,
             target_id TEXT NOT NULL,
             title TEXT NOT NULL,
             visited_at TEXT NOT NULL,
             PRIMARY KEY (kind, target_id)
         );",
    )
    .map_err(|e| e.to_string())?;
    // Safe forward migrations for existing local DBs
    for sql in [
        "ALTER TABLE user_verification ADD COLUMN self_campus TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE user_verification ADD COLUMN bio TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE user_verification ADD COLUMN research_interests TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE public_pools ADD COLUMN tags TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE public_pool_papers ADD COLUMN folder_id TEXT",
        "ALTER TABLE public_pool_papers ADD COLUMN sha256 TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE public_pool_papers ADD COLUMN pdf_path TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE public_pool_papers ADD COLUMN updated_at TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE pool_comments ADD COLUMN media_json TEXT NOT NULL DEFAULT '[]'",
        "ALTER TABLE blog_posts ADD COLUMN ref_paper_title TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE blog_posts ADD COLUMN summary TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE blog_posts ADD COLUMN visibility TEXT NOT NULL DEFAULT 'public'",
        "ALTER TABLE blog_posts ADD COLUMN is_markdown INTEGER NOT NULL DEFAULT 1",
        "ALTER TABLE blog_posts ADD COLUMN attachments TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE blog_comments ADD COLUMN media_json TEXT NOT NULL DEFAULT '[]'",
    ] {
        let _ = db.execute(sql, []);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cn_schools_typeahead_and_author_formatter_and_full_community_flow() {
        let hits = search_cn_schools("西安电子", 10);
        assert!(hits.iter().any(|(n, _)| *n == "西安电子科技大学"));
        let single_char = search_cn_schools("职", 10);
        assert!(!single_char.is_empty());

        assert_eq!(
            format_authors_first_and_corr("Alice Zhang; Bob Li*; Carol Wu"),
            "Alice Zhang, Bob Li (通讯)"
        );
        assert_eq!(
            format_authors_first_and_corr("Alice Zhang; Bob Li"),
            "Alice Zhang 等"
        );

        let dir = std::env::temp_dir().join(format!("foliolab_comm2_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut st = CommunityState::open_store(&dir, "u1");

        // Channel 1 + Channel 2 delete code
        st.edu_email_draft = "alice@mails.tsinghua.edu.cn".into();
        st.send_edu_code();
        let code = st.edu_pending_code.as_ref().unwrap().1.clone();
        st.edu_code_draft = code;
        st.verify_edu_code("u1");
        assert!(st.profile.edu_verified);

        st.endorse_max_uses_draft = 5;
        st.create_endorse_code("u1", "Alice");
        assert_eq!(st.endorse_codes.len(), 1);
        let c = st.endorse_codes[0].code.clone();
        st.delete_endorse_code(&c, "u1");
        assert!(st.endorse_codes.is_empty());

        // Pool + folder + paper + delete
        st.new_pool_title = "测试池".into();
        st.create_pool("u1", "Alice");
        let pid = st.pools[0].id.clone();
        st.create_pool_folder(&pid, None, "子目录A", "u1");
        assert_eq!(st.pool_folders.len(), 1);
        st.contribute_paper_to_pool(
            &pid,
            &crate::models::Paper {
                title: "Paper 1".into(),
                authors: "First Author; Corr Author*".into(),
                year: "2025".into(),
                journal: "IEEE TPAMI".into(),
                ..Default::default()
            },
            "u1",
            "Alice",
        );
        assert_eq!(st.pool_papers.len(), 1);
        let paper_id = st.pool_papers[0].id.clone();
        st.delete_pool_papers(&[paper_id], "u1");
        assert!(st.pool_papers.is_empty());

        // Unlinked blog post must have pool_id == None
        st.new_post_title = "普通博客".into();
        st.new_post_body = "内容".into();
        st.new_post_pool_id = None;
        st.publish_post("u1", "Alice");
        assert!(st.posts[0].pool_id.is_none());

        // Direct message
        st.dm_input_draft = "你好，讨论一下这篇论文".into();
        st.send_direct_message("Bob", "Alice", "u1");
        assert_eq!(st.direct_messages.len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
