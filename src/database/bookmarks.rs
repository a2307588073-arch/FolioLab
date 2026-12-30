//! Local page bookmarks are never part of the collaboration journal.
//! A file shared into a group and the original personal PDF have separate scopes.
use rusqlite::{params, Connection};

pub(crate) fn initialize(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS personal_bookmarks(
            id INTEGER PRIMARY KEY,
            owner_id TEXT NOT NULL,
            sha256 TEXT NOT NULL,
            paper_id INTEGER REFERENCES papers(id) ON DELETE CASCADE,
            group_paper_id TEXT REFERENCES group_papers(id) ON DELETE CASCADE,
            page_index INTEGER NOT NULL CHECK(page_index >= 0),
            title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 120),
            CHECK((paper_id IS NULL) <> (group_paper_id IS NULL)),
            UNIQUE(owner_id, sha256, paper_id, page_index),
            UNIQUE(owner_id, sha256, group_paper_id, page_index)
         );",
    )
}

#[derive(Debug, PartialEq)]
pub(crate) struct Bookmark {
    pub page: usize,
    pub title: String,
}

pub(crate) enum Change {
    Add(Bookmark),
    Rename(Bookmark),
    Remove(usize),
}

pub(crate) struct Scope<'a> {
    pub owner: &'a str,
    pub hash: &'a str,
    pub paper: Option<i64>,
    pub room: Option<&'a str>,
}

impl Scope<'_> {
    pub fn load(&self, db: &Connection) -> Result<Vec<Bookmark>, String> {
        let mut st = db
            .prepare_cached(
                "SELECT page_index, title FROM personal_bookmarks
             WHERE owner_id=?1 AND sha256=?2 AND paper_id IS ?3 AND group_paper_id IS ?4
             ORDER BY page_index",
            )
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map(params![self.owner, self.hash, self.paper, self.room], |r| {
                Ok(Bookmark {
                    page: r.get(0)?,
                    title: r.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    pub fn change(&self, db: &Connection, count: usize, change: Change) -> Result<(), String> {
        let page = match &change {
            Change::Add(b) | Change::Rename(b) => {
                let title = b.title.trim();
                if title.is_empty()
                    || title.chars().count() > 120
                    || title.chars().any(char::is_control)
                {
                    return Err("书签名称需为 1 至 120 个字符。".to_owned());
                }
                b.page
            }
            Change::Remove(page) => *page,
        };
        if page >= count || self.paper.is_some() == self.room.is_some() {
            return Err("书签页码或文献无效。".to_owned());
        }
        match change {
            Change::Add(b) => db.execute(
                "INSERT INTO personal_bookmarks(owner_id,sha256,paper_id,group_paper_id,page_index,title)
                 VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT DO NOTHING",
                params![self.owner,self.hash,self.paper,self.room,page,b.title.trim()],
            ),
            Change::Rename(b) => db.execute(
                "UPDATE personal_bookmarks SET title=?6 WHERE owner_id=?1 AND sha256=?2
                 AND paper_id IS ?3 AND group_paper_id IS ?4 AND page_index=?5",
                params![self.owner,self.hash,self.paper,self.room,page,b.title.trim()],
            ),
            Change::Remove(_) => db.execute(
                "DELETE FROM personal_bookmarks WHERE owner_id=?1 AND sha256=?2
                 AND paper_id IS ?3 AND group_paper_id IS ?4 AND page_index=?5",
                params![self.owner,self.hash,self.paper,self.room,page],
            ),
        }.map_err(|e| format!("无法保存个人书签 · {e}"))?;
        Ok(())
    }
}
