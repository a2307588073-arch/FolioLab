use super::*;

impl PaperApp {
    fn refresh_counts(&mut self) -> Result<(), String> {
        let mut counts = self
            .db
            .query_row(
                "SELECT COUNT(*) FILTER (WHERE deleted_at IS NULL),
                    COUNT(*) FILTER (WHERE deleted_at IS NULL AND last_read_at IS NOT NULL),
                    COUNT(*) FILTER (WHERE deleted_at IS NULL AND reading_status = 'To read'),
                    COUNT(*) FILTER (WHERE deleted_at IS NULL AND reading_status = 'Reading'),
                    COUNT(*) FILTER (WHERE deleted_at IS NULL AND reading_status = 'Read'),
                    COUNT(*) FILTER (WHERE deleted_at IS NOT NULL),
                    (SELECT COUNT(*) FROM duplicate_paper_ids)
               FROM papers",
                [],
                |r| {
                    Ok(LibraryCounts {
                        all: r.get(0)?,
                        recent: r.get(1)?,
                        to_read: r.get(2)?,
                        reading: r.get(3)?,
                        read: r.get(4)?,
                        trash: r.get(5)?,
                        duplicates: r.get(6)?,
                        collections: HashMap::new(),
                    })
                },
            )
            .map_err(|e| e.to_string())?;
        // The recursive UNION eliminates repeated (ancestor, paper) pairs,
        // including direct + nested memberships and overlapping branches.
        let mut stmt = self
            .db
            .prepare("SELECT ancestor, COUNT(*) FROM collection_members GROUP BY ancestor")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, usize>(1)?)))
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (id, count) = row.map_err(|e| e.to_string())?;
            counts.collections.insert(id, count);
        }
        self.counts = counts;
        Ok(())
    }

    pub(super) fn reload(&mut self) -> Result<(), String> {
        if self.show_trash != self.loaded_trash {
            self.select_for_edit(None)?;
        }
        self.clear_stale_selection();
        self.refresh_counts()?;
        self.tags = {
            let mut stmt = self
                .db
                .prepare("SELECT id, name, color FROM tags ORDER BY name COLLATE NOCASE")
                .map_err(|e| e.to_string())?;
            let values = stmt
                .query_map([], |row| {
                    Ok(Tag {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        color: row.get(2)?,
                    })
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            values
        };
        self.collections = {
            let mut stmt = self
                .db
                .prepare("SELECT id, name, parent_id FROM collections ORDER BY name COLLATE NOCASE")
                .map_err(|e| e.to_string())?;
            let collections = stmt
                .query_map([], |row| {
                    Ok(Collection {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        parent_id: row.get(2)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            collections
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };
        let pattern = format!("%{}%", self.search.trim());
        self.papers = {
            let mut stmt = self
                .db
                .prepare(&format!(
                    "WITH RECURSIVE subcols(id) AS (
                         SELECT ?1 WHERE ?1 IS NOT NULL
                         UNION
                         SELECT c.id FROM collections c JOIN subcols s ON c.parent_id = s.id
                     )
                     SELECT p.id, p.title, p.authors, p.year, p.journal,
                            p.doi, p.abstract_text, p.pdf_path, p.reading_status, p.rating, p.notes,
                            p.volume, p.issue, p.pages, p.current_page, p.last_read_at,
                            COALESCE(p.file_hash, ''), COALESCE(p.source_path, '')
                     FROM papers p
                     WHERE (?1 IS NULL OR p.id IN (
                         SELECT paper_id FROM paper_collections
                         WHERE collection_id IN (SELECT id FROM subcols)))
                       AND (?3 IS NULL OR p.reading_status = ?3)
                       AND ((?4 = 1 AND p.deleted_at IS NOT NULL) OR (?4 = 0 AND p.deleted_at IS NULL))
                       AND (?5 = 0 OR p.last_read_at IS NOT NULL)
                       AND (?6 = 0 OR p.id IN (SELECT id FROM duplicate_paper_ids))
                       AND (?7 IS NULL OR EXISTS (SELECT 1 FROM paper_tags pt JOIN tags t ON t.id=pt.tag_id WHERE pt.paper_id=p.id AND t.name=?7))
                       AND (?2 = '%%' OR p.title LIKE ?2 OR p.authors LIKE ?2
                            OR p.year LIKE ?2 OR p.journal LIKE ?2 OR p.doi LIKE ?2
                            OR p.abstract_text LIKE ?2 OR p.full_text LIKE ?2
                            OR EXISTS (SELECT 1 FROM paper_tags pt JOIN tags t ON t.id = pt.tag_id
                                       WHERE pt.paper_id = p.id AND t.name LIKE ?2))
                     ORDER BY {}",
                    match self.sort_order {
                        SortOrder::Title => "p.title COLLATE NOCASE, p.id",
                        SortOrder::YearNewest =>
                            "CAST(p.year AS INTEGER) DESC, p.title COLLATE NOCASE",
                        SortOrder::RecentlyAdded => "COALESCE(p.last_read_at, p.created_at) DESC, p.id DESC",
                        SortOrder::Rating => "p.rating DESC, p.title COLLATE NOCASE",
                    }
                ))
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(
                    params![
                        self.selected_collection,
                        pattern,
                        self.status_filter,
                        self.show_trash,
                        self.show_recent,
                        self.show_duplicates,
                        self.tag_filter
                    ],
                    |row| {
                        Ok(Paper {
                            id: row.get(0)?,
                            title: row.get(1)?,
                            authors: row.get(2)?,
                            year: row.get(3)?,
                            journal: row.get(4)?,
                            doi: row.get(5)?,
                            abstract_text: row.get(6)?,
                            pdf_path: row.get(7)?,
                            source_path: row.get(17)?,
                            file_hash: row.get(16)?,
                            tags: String::new(),
                            reading_status: row.get(8)?,
                            rating: row.get(9)?,
                            notes: row.get(10)?,
                            volume: row.get(11)?,
                            issue: row.get(12)?,
                            pages: row.get(13)?,
                            current_page: row.get(14)?,
                            last_read_at: row.get(15)?,
                            collection_ids: Vec::new(),
                        })
                    },
                )
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };

        // Avoid a second pair of queries and a linear search for every paper.
        let rows: HashMap<i64, usize> = self
            .papers
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id, i))
            .collect();
        // Ordinary searches intentionally allow collecting papers across
        // filters for AI organization. A destructive view is always scoped.
        if self.show_trash {
            self.selected_ids.retain(|id| rows.contains_key(id));
        }
        if !rows.is_empty() {
            let mut tags = self
                .db
                .prepare(
                    "SELECT pt.paper_id,t.name FROM paper_tags pt
                JOIN tags t ON t.id=pt.tag_id ORDER BY pt.paper_id, t.name COLLATE NOCASE",
                )
                .map_err(|e| e.to_string())?;
            let mut links = self
                .db
                .prepare(
                    "SELECT paper_id,collection_id FROM paper_collections
                ORDER BY paper_id,collection_id",
                )
                .map_err(|e| e.to_string())?;
            let pairs = tags
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| e.to_string())?;
            for pair in pairs {
                let (id, name) = pair.map_err(|e| e.to_string())?;
                if let Some(&index) = rows.get(&id) {
                    let tags = &mut self.papers[index].tags;
                    if !tags.is_empty() {
                        tags.push_str(", ");
                    }
                    tags.push_str(&name);
                }
            }
            let pairs = links
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
                .map_err(|e| e.to_string())?;
            for pair in pairs {
                let (id, cid) = pair.map_err(|e| e.to_string())?;
                if let Some(&index) = rows.get(&id) {
                    self.papers[index].collection_ids.push(cid);
                }
            }
        }
        self.rebase_editor();
        self.loaded_search = self.search.clone();
        self.loaded_collection = self.selected_collection;
        self.loaded_status_filter = self.status_filter.clone();
        self.loaded_sort_order = self.sort_order;
        self.loaded_trash = self.show_trash;
        self.loaded_recent = self.show_recent;
        self.loaded_duplicates = self.show_duplicates;
        self.loaded_tag_filter = self.tag_filter.clone();
        Ok(())
    }

    pub(super) fn save_selected(&mut self) -> Result<(), String> {
        let Some(paper) = self.selected.clone() else {
            return Ok(());
        };
        let tx = self.db.transaction().map_err(|e| e.to_string())?;
        let updated = tx
            .execute(
                "UPDATE papers SET title=?1, authors=?2, year=?3, journal=?4,
                    doi=?5, abstract_text=?6, reading_status=?7, rating=?8, notes=?9,
                    volume=?10, issue=?11, pages=?12, current_page=?13,
                    last_read_at=CASE WHEN ?14='Read' THEN CURRENT_TIMESTAMP ELSE last_read_at END
                 WHERE id=?15",
                params![
                    paper.title.trim(),
                    paper.authors.trim(),
                    paper.year.trim(),
                    paper.journal.trim(),
                    paper.doi.trim(),
                    paper.abstract_text.trim(),
                    paper.reading_status,
                    paper.rating,
                    paper.notes.trim(),
                    paper.volume.trim(),
                    paper.issue.trim(),
                    paper.pages.trim(),
                    paper.current_page.max(1),
                    paper.reading_status,
                    paper.id
                ],
            )
            .map_err(|e| e.to_string())?;

        if updated != 1 {
            return Err(tr(self.language, "missing_draft_base").into());
        }
        tx.execute("DELETE FROM paper_tags WHERE paper_id=?1", [paper.id])
            .map_err(|e| e.to_string())?;
        for tag in paper
            .tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            tx.execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", [tag])
                .map_err(|e| e.to_string())?;
            let tag_id: i64 = tx
                .query_row("SELECT id FROM tags WHERE name=?1", [tag], |row| row.get(0))
                .map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT OR IGNORE INTO paper_tags (paper_id, tag_id) VALUES (?1, ?2)",
                params![paper.id, tag_id],
            )
            .map_err(|e| e.to_string())?;
        }

        // Keep unchanged membership rows intact so their AI undo records survive saving notes.
        let previous: Vec<i64> = {
            let mut q = tx
                .prepare("SELECT collection_id FROM paper_collections WHERE paper_id=?1")
                .map_err(|e| e.to_string())?;
            let rows = q
                .query_map([paper.id], |r| r.get(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?
        };
        for cid in previous {
            if !paper.collection_ids.contains(&cid) {
                tx.execute(
                    "DELETE FROM paper_collections WHERE paper_id=?1 AND collection_id=?2",
                    [paper.id, cid],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        for collection_id in paper.collection_ids {
            tx.execute(
                "INSERT OR IGNORE INTO paper_collections (paper_id, collection_id) VALUES (?1, ?2)",
                params![paper.id, collection_id],
            )
            .map_err(|e| e.to_string())?;
        }
        database::drafts::clear(&tx, paper.id)?;
        tx.commit().map_err(|e| e.to_string())?;
        self.mark_form_saved();
        let duplicate: bool = self
            .db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM duplicate_paper_ids WHERE id=?1)",
                [paper.id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        self.notice = if duplicate {
            "Saved. A paper with a matching title or DOI already exists."
        } else {
            "Paper details saved."
        }
        .to_owned();
        self.reload()
    }

    pub(super) fn add_collection(&mut self) -> Result<(), String> {
        let name = self.new_collection.trim();
        if name.is_empty() {
            return Ok(());
        }
        self.db
            .execute(
                "INSERT OR IGNORE INTO collections (name) VALUES (?1)",
                [name],
            )
            .map_err(|e| e.to_string())?;
        self.new_collection.clear();
        self.reload()
    }

    pub(super) fn remove_to_trash(&mut self, paper_id: i64) -> Result<(), String> {
        if self.selected.as_ref().is_some_and(|p| p.id == paper_id) {
            self.select_for_edit(None)?;
        }
        self.db
            .execute(
                "UPDATE papers SET deleted_at=CURRENT_TIMESTAMP WHERE id=?1 AND deleted_at IS NULL",
                [paper_id],
            )
            .map_err(|e| e.to_string())?;
        self.reload()
    }

    pub(super) fn restore_from_trash(&mut self, paper_id: i64) -> Result<(), String> {
        if self.selected.as_ref().is_some_and(|p| p.id == paper_id) {
            self.select_for_edit(None)?;
        }
        self.db
            .execute(
                "UPDATE papers SET deleted_at=NULL WHERE id=?1 AND deleted_at IS NOT NULL",
                [paper_id],
            )
            .map_err(|e| e.to_string())?;
        self.reload()
    }

    pub(super) fn create_empty_paper(&mut self) -> Result<(), String> {
        self.checkpoint_form()?;
        self.db.execute("INSERT INTO papers (title, created_at) VALUES ('Untitled paper', CURRENT_TIMESTAMP)", [])
            .map_err(|e| e.to_string())?;
        let id = self.db.last_insert_rowid();
        if let Some(collection_id) = self.selected_collection {
            self.db.execute("INSERT OR IGNORE INTO paper_collections (paper_id, collection_id) VALUES (?1, ?2)", params![id, collection_id])
                .map_err(|e| e.to_string())?;
        }
        self.reload()?;
        self.select_for_edit(self.papers.iter().find(|paper| paper.id == id).cloned())
    }

    pub(super) fn batch_set_status(&mut self, status: &str) -> Result<(), String> {
        for id in &self.selected_ids {
            self.db
                .execute(
                    "UPDATE papers SET reading_status=?1 WHERE id=?2",
                    params![status, id],
                )
                .map_err(|e| e.to_string())?;
        }
        self.notice = if self.language == Language::Chinese {
            format!("已更新 {} 篇文献。", self.selected_ids.len())
        } else {
            format!("Updated {} papers.", self.selected_ids.len())
        };
        self.reload()
    }

    pub(super) fn batch_trash(&mut self) -> Result<(), String> {
        if self
            .selected
            .as_ref()
            .is_some_and(|p| self.selected_ids.contains(&p.id))
        {
            self.select_for_edit(None)?;
        }
        for id in &self.selected_ids {
            self.db
                .execute(
                    "UPDATE papers SET deleted_at=CURRENT_TIMESTAMP WHERE id=?1 AND deleted_at IS NULL",
                    [id],
                )
                .map_err(|e| e.to_string())?;
        }
        self.selected_ids.clear();
        self.reload()
    }

    pub(super) fn add_subcollection(
        &mut self,
        parent_id: Option<i64>,
        raw_name: &str,
    ) -> Result<(), String> {
        let name = raw_name.trim();
        if name.is_empty() {
            return Ok(());
        }
        let stored_name = if let Some(pid) = parent_id {
            // Avoid UNIQUE(name) collision across different parents by disambiguating if needed.
            let exists_other: bool = self
                .db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM collections WHERE name=?1 AND COALESCE(parent_id, -1) != ?2)",
                    params![name, pid],
                    |r| r.get(0),
                )
                .unwrap_or(false);
            if exists_other {
                let parent_name = self
                    .collections
                    .iter()
                    .find(|c| c.id == pid)
                    .map(|c| c.name.as_str())
                    .unwrap_or("");
                if parent_name.is_empty() {
                    name.to_owned()
                } else {
                    format!("{parent_name} / {name}")
                }
            } else {
                name.to_owned()
            }
        } else {
            name.to_owned()
        };
        self.db
            .execute(
                "INSERT OR IGNORE INTO collections (name, parent_id) VALUES (?1, ?2)",
                params![stored_name, parent_id],
            )
            .map_err(|e| e.to_string())?;
        if let Some(pid) = parent_id {
            self.expanded_collections.insert(pid);
        }
        self.reload()
    }

    pub(super) fn collection_display_name(&self, col: &Collection) -> String {
        if let Some(pid) = col.parent_id {
            if let Some(parent) = self.collections.iter().find(|c| c.id == pid) {
                let prefix = format!("{} / ", parent.name);
                if let Some(stripped) = col.name.strip_prefix(&prefix) {
                    return stripped.to_owned();
                }
            }
        }
        col.name.clone()
    }

    pub(super) fn collection_full_path(&self, id: i64) -> String {
        let mut parts = Vec::new();
        let mut cur = Some(id);
        for _ in 0..8 {
            let Some(cid) = cur else { break };
            let Some(col) = self.collections.iter().find(|c| c.id == cid) else {
                break;
            };
            parts.push(self.collection_display_name(col));
            cur = col.parent_id;
        }
        parts.reverse();
        parts.join(" / ")
    }

    pub(super) fn move_collection(
        &mut self,
        id: i64,
        new_parent: Option<i64>,
    ) -> Result<(), String> {
        if new_parent == Some(id) {
            return Ok(());
        }
        // Prevent cycles: ensure `new_parent` is not a descendant of `id`.
        let mut cursor = new_parent;
        for _ in 0..32 {
            let Some(cid) = cursor else { break };
            if cid == id {
                return Err("不能将父合集移动到自己的子合集中。".into());
            }
            cursor = self
                .collections
                .iter()
                .find(|c| c.id == cid)
                .and_then(|c| c.parent_id);
        }
        self.db
            .execute(
                "UPDATE collections SET parent_id=?1 WHERE id=?2",
                params![new_parent, id],
            )
            .map_err(|e| e.to_string())?;
        if let Some(pid) = new_parent {
            self.expanded_collections.insert(pid);
        }
        self.reload()
    }

    pub(super) fn rename_collection(&mut self, id: i64, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(());
        }
        self.db
            .execute(
                "UPDATE collections SET name=?1 WHERE id=?2",
                params![name, id],
            )
            .map_err(|e| e.to_string())?;
        self.rename_collection_id = None;
        self.reload()
    }

    pub(super) fn delete_collection(&mut self, id: i64) -> Result<(), String> {
        self.db
            .execute("DELETE FROM collections WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        if self.selected_collection == Some(id) {
            self.selected_collection = None;
        }
        self.reload()
    }

    pub(super) fn rename_tag(&mut self, id: i64, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(());
        }
        self.db
            .execute("UPDATE tags SET name=?1 WHERE id=?2", params![name, id])
            .map_err(|e| e.to_string())?;
        self.rename_tag_id = None;
        self.reload()
    }

    pub(super) fn set_tag_color(&mut self, id: i64, color: &str) -> Result<(), String> {
        self.db
            .execute("UPDATE tags SET color=?1 WHERE id=?2", params![color, id])
            .map_err(|e| e.to_string())?;
        self.reload()
    }

    pub(super) fn load_annotations(&mut self, paper_id: i64) -> Result<(), String> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, page, quote, note FROM annotations WHERE paper_id=?1 ORDER BY page, id",
            )
            .map_err(|e| e.to_string())?;
        self.annotations = stmt
            .query_map([paper_id], |row| {
                Ok(Annotation {
                    id: row.get(0)?,
                    page: row.get(1)?,
                    quote: row.get(2)?,
                    note: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub(super) fn add_annotation(&mut self) -> Result<(), String> {
        let Some(paper) = &self.selected else {
            return Ok(());
        };
        self.db
            .execute(
                "INSERT INTO annotations (paper_id, page, quote, note) VALUES (?1, ?2, ?3, ?4)",
                params![
                    paper.id,
                    self.annotation_page.max(1),
                    self.annotation_quote.trim(),
                    self.annotation_note.trim()
                ],
            )
            .map_err(|e| e.to_string())?;
        self.annotation_quote.clear();
        self.annotation_note.clear();
        self.load_annotations(paper.id)
    }

    pub(super) fn delete_annotation(&mut self, id: i64) -> Result<(), String> {
        self.db
            .execute("DELETE FROM annotations WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        if let Some(paper) = &self.selected {
            self.load_annotations(paper.id)?;
        }
        Ok(())
    }

    pub(super) fn papers_for_action(&self) -> Vec<Paper> {
        if !self.selected_ids.is_empty() {
            self.papers
                .iter()
                .filter(|paper| self.selected_ids.contains(&paper.id))
                .cloned()
                .collect()
        } else if let Some(paper) = &self.selected {
            vec![paper.clone()]
        } else {
            Vec::new()
        }
    }
}
