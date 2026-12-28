use super::*;

impl PaperApp {
    pub(super) fn refresh_counts(&mut self) {
        let count_query = |sql: &str| -> usize {
            self.db
                .query_row(sql, [], |row| row.get::<_, i64>(0))
                .unwrap_or(0)
                .max(0) as usize
        };
        let mut counts = LibraryCounts {
            all: count_query("SELECT COUNT(*) FROM papers WHERE deleted_at IS NULL"),
            recent: count_query(
                "SELECT COUNT(*) FROM papers WHERE deleted_at IS NULL AND last_read_at IS NOT NULL",
            ),
            to_read: count_query(
                "SELECT COUNT(*) FROM papers WHERE deleted_at IS NULL AND reading_status = 'To read'",
            ),
            reading: count_query(
                "SELECT COUNT(*) FROM papers WHERE deleted_at IS NULL AND reading_status = 'Reading'",
            ),
            read: count_query(
                "SELECT COUNT(*) FROM papers WHERE deleted_at IS NULL AND reading_status = 'Read'",
            ),
            duplicates: count_query(
                "SELECT COUNT(*) FROM papers WHERE deleted_at IS NULL AND (
                    (doi != '' AND doi IN (SELECT doi FROM papers WHERE deleted_at IS NULL AND doi != '' GROUP BY doi HAVING COUNT(*) > 1))
                    OR (LOWER(title) IN (SELECT LOWER(title) FROM papers WHERE deleted_at IS NULL AND title != '' GROUP BY LOWER(title) HAVING COUNT(*) > 1))
                )",
            ),
            trash: count_query("SELECT COUNT(*) FROM papers WHERE deleted_at IS NOT NULL"),
            collections: HashMap::new(),
        };
        if let Ok(mut stmt) = self.db.prepare(
            "SELECT pc.collection_id, COUNT(*)
             FROM paper_collections pc
             JOIN papers p ON p.id = pc.paper_id
             WHERE p.deleted_at IS NULL
             GROUP BY pc.collection_id",
        ) {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?.max(0) as usize))
            }) {
                for (cid, cnt) in rows.flatten() {
                    counts.collections.insert(cid, cnt);
                }
            }
        }
        self.counts = counts;
    }

    pub(super) fn reload(&mut self) -> Result<(), String> {
        self.refresh_counts();
        self.refresh_summary_index();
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
        // Propagate descendant counts upward so parent collections show total papers in their subtree.
        let mut children_map: HashMap<i64, Vec<i64>> = HashMap::new();
        for c in &self.collections {
            if let Some(pid) = c.parent_id {
                children_map.entry(pid).or_default().push(c.id);
            }
        }
        fn subtree_sum(
            id: i64,
            direct: &HashMap<i64, usize>,
            children: &HashMap<i64, Vec<i64>>,
            depth: usize,
        ) -> usize {
            if depth > 12 {
                return 0;
            }
            let mut total = direct.get(&id).copied().unwrap_or(0);
            if let Some(kids) = children.get(&id) {
                for &kid in kids {
                    total += subtree_sum(kid, direct, children, depth + 1);
                }
            }
            total
        }
        let direct_counts = self.counts.collections.clone();
        for c in &self.collections {
            if children_map.contains_key(&c.id) {
                let total = subtree_sum(c.id, &direct_counts, &children_map, 0);
                self.counts.collections.insert(c.id, total);
            }
        }

        let pattern = format!("%{}%", self.search.trim());
        self.papers = {
            let mut stmt = self
                .db
                .prepare(&format!(
                    "WITH RECURSIVE subcols(id) AS (
                         SELECT ?1 WHERE ?1 IS NOT NULL
                         UNION ALL
                         SELECT c.id FROM collections c JOIN subcols s ON c.parent_id = s.id
                     )
                     SELECT DISTINCT p.id, p.title, p.authors, p.year, p.journal,
                            p.doi, p.abstract_text, p.pdf_path, p.reading_status, p.rating, p.notes,
                            p.volume, p.issue, p.pages, p.current_page, p.last_read_at,
                            COALESCE(p.file_hash, ''), COALESCE(p.source_path, '')
                     FROM papers p
                     LEFT JOIN paper_collections pc ON pc.paper_id = p.id
                     WHERE (?1 IS NULL OR pc.collection_id IN (SELECT id FROM subcols))
                       AND (?3 IS NULL OR p.reading_status = ?3)
                       AND ((?4 = 1 AND p.deleted_at IS NOT NULL) OR (?4 = 0 AND p.deleted_at IS NULL))
                       AND (?5 = 0 OR p.last_read_at IS NOT NULL)
                       AND (?6 = 0 OR (p.doi <> '' AND EXISTS
                           (SELECT 1 FROM papers d WHERE d.id <> p.id AND d.deleted_at IS NULL AND lower(trim(d.doi)) = lower(trim(p.doi))))
                           OR EXISTS (SELECT 1 FROM papers d WHERE d.id <> p.id AND d.deleted_at IS NULL
                               AND lower(trim(d.title)) = lower(trim(p.title)) AND p.title <> ''))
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
        self.db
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

        self.db
            .execute("DELETE FROM paper_tags WHERE paper_id=?1", [paper.id])
            .map_err(|e| e.to_string())?;
        for tag in paper
            .tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            self.db
                .execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", [tag])
                .map_err(|e| e.to_string())?;
            let tag_id: i64 = self
                .db
                .query_row("SELECT id FROM tags WHERE name=?1", [tag], |row| row.get(0))
                .map_err(|e| e.to_string())?;
            self.db
                .execute(
                    "INSERT OR IGNORE INTO paper_tags (paper_id, tag_id) VALUES (?1, ?2)",
                    params![paper.id, tag_id],
                )
                .map_err(|e| e.to_string())?;
        }

        // Keep unchanged membership rows intact so their AI undo records survive saving notes.
        let previous: Vec<i64> = {
            let mut q = self
                .db
                .prepare("SELECT collection_id FROM paper_collections WHERE paper_id=?1")
                .map_err(|e| e.to_string())?;
            let rows = q
                .query_map([paper.id], |r| r.get(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?
        };
        for cid in previous {
            if !paper.collection_ids.contains(&cid) {
                self.db
                    .execute(
                        "DELETE FROM paper_collections WHERE paper_id=?1 AND collection_id=?2",
                        [paper.id, cid],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        for collection_id in paper.collection_ids {
            self.db
                .execute(
                    "INSERT OR IGNORE INTO paper_collections (paper_id, collection_id) VALUES (?1, ?2)",
                    params![paper.id, collection_id],
                )
                .map_err(|e| e.to_string())?;
        }
        let duplicate: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM papers WHERE id<>?1 AND deleted_at IS NULL AND
             ((?2<>'' AND lower(trim(title))=lower(trim(?2))) OR (?3<>'' AND lower(trim(doi))=lower(trim(?3)))))",
            params![paper.id, paper.title, paper.doi], |row| row.get(0)
        ).map_err(|e| e.to_string())?;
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
        self.db
            .execute(
                "UPDATE papers SET deleted_at=CURRENT_TIMESTAMP WHERE id=?1 AND deleted_at IS NULL",
                [paper_id],
            )
            .map_err(|e| e.to_string())?;
        self.reload()
    }

    pub(super) fn restore_from_trash(&mut self, paper_id: i64) -> Result<(), String> {
        self.db
            .execute("UPDATE papers SET deleted_at=NULL WHERE id=?1", [paper_id])
            .map_err(|e| e.to_string())?;
        self.reload()
    }

    pub(super) fn delete_forever(&mut self, paper_id: i64) -> Result<(), String> {
        let path: Option<String> = self
            .db
            .query_row(
                "SELECT pdf_path FROM papers WHERE id=?1",
                [paper_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        self.db
            .execute("DELETE FROM papers WHERE id=?1", [paper_id])
            .map_err(|e| e.to_string())?;
        let _ = fs::remove_file(self.summary_path(paper_id));
        if let Some(path) = path {
            let still_used: bool = self
                .db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM papers WHERE pdf_path=?1)",
                    [&path],
                    |row| row.get(0),
                )
                .map_err(|e| e.to_string())?;
            if !still_used {
                let _ = fs::remove_file(path);
            }
        }
        self.selected = None;
        self.reload()
    }

    pub(super) fn create_empty_paper(&mut self) -> Result<(), String> {
        self.db.execute("INSERT INTO papers (title, created_at) VALUES ('Untitled paper', CURRENT_TIMESTAMP)", [])
            .map_err(|e| e.to_string())?;
        let id = self.db.last_insert_rowid();
        if let Some(collection_id) = self.selected_collection {
            self.db.execute("INSERT OR IGNORE INTO paper_collections (paper_id, collection_id) VALUES (?1, ?2)", params![id, collection_id])
                .map_err(|e| e.to_string())?;
        }
        self.reload()?;
        self.selected = self.papers.iter().find(|paper| paper.id == id).cloned();
        Ok(())
    }

    pub(super) fn set_paper_status(&mut self, paper_id: i64, status: &str) -> Result<(), String> {
        self.db
            .execute(
                "UPDATE papers SET reading_status=?1 WHERE id=?2",
                params![status, paper_id],
            )
            .map_err(|e| e.to_string())?;
        if let Some(sel) = self.selected.as_mut().filter(|p| p.id == paper_id) {
            sel.reading_status = status.to_owned();
        }
        self.reload()
    }

    pub(super) fn rename_paper(&mut self, paper_id: i64, raw_title: &str) -> Result<(), String> {
        let title = raw_title.trim();
        if title.is_empty() {
            return Err(if self.language == Language::Chinese {
                "标题不能为空。".to_owned()
            } else {
                "Title cannot be empty.".to_owned()
            });
        }
        self.db
            .execute(
                "UPDATE papers SET title=?1 WHERE id=?2",
                params![title, paper_id],
            )
            .map_err(|e| e.to_string())?;
        if let Some(sel) = self.selected.as_mut().filter(|p| p.id == paper_id) {
            sel.title = title.to_owned();
        }
        self.rename_paper_id = None;
        self.rename_paper_title.clear();
        self.reload()
    }

    pub(super) fn toggle_paper_collection(
        &mut self,
        paper_id: i64,
        collection_id: i64,
    ) -> Result<bool, String> {
        let exists: bool = self
            .db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM paper_collections WHERE paper_id=?1 AND collection_id=?2)",
                params![paper_id, collection_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists {
            self.db
                .execute(
                    "DELETE FROM paper_collections WHERE paper_id=?1 AND collection_id=?2",
                    params![paper_id, collection_id],
                )
                .map_err(|e| e.to_string())?;
        } else {
            self.db
                .execute(
                    "INSERT OR IGNORE INTO paper_collections (paper_id, collection_id) VALUES (?1, ?2)",
                    params![paper_id, collection_id],
                )
                .map_err(|e| e.to_string())?;
        }
        self.reload()?;
        if let Some(updated) = self.papers.iter().find(|p| p.id == paper_id).cloned() {
            if self.selected.as_ref().is_some_and(|s| s.id == paper_id) {
                self.selected = Some(updated);
            }
        }
        Ok(!exists)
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
        for id in &self.selected_ids {
            self.db
                .execute(
                    "UPDATE papers SET deleted_at=CURRENT_TIMESTAMP WHERE id=?1",
                    [id],
                )
                .map_err(|e| e.to_string())?;
        }
        self.selected_ids.clear();
        self.reload()
    }

    pub(super) fn add_subcollection(&mut self, parent_id: Option<i64>, raw_name: &str) -> Result<(), String> {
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

    pub(super) fn delete_tag(&mut self, id: i64) -> Result<(), String> {
        let removed_name = self
            .tags
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.name.clone());
        self.db
            .execute("DELETE FROM tags WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        if self.rename_tag_id == Some(id) {
            self.rename_tag_id = None;
            self.rename_tag_name.clear();
        }
        if removed_name.is_some() && self.tag_filter == removed_name {
            self.tag_filter = None;
        }
        self.reload()
    }

    pub(super) fn selected_is_dirty(&self) -> bool {
        let Some(sel) = &self.selected else {
            return false;
        };
        let Some(orig) = self.papers.iter().find(|p| p.id == sel.id) else {
            return true;
        };
        sel.title != orig.title
            || sel.authors != orig.authors
            || sel.year != orig.year
            || sel.journal != orig.journal
            || sel.volume != orig.volume
            || sel.issue != orig.issue
            || sel.pages != orig.pages
            || sel.doi != orig.doi
            || sel.reading_status != orig.reading_status
            || sel.rating != orig.rating
            || sel.tags != orig.tags
            || sel.notes != orig.notes
            || sel.abstract_text != orig.abstract_text
            || sel.current_page != orig.current_page
            || sel.collection_ids != orig.collection_ids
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
