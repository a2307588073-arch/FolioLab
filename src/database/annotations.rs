use crate::models::PdfAnnotation;
use rusqlite::{params, Connection};

// NULL means private. "IS" compares a nullable group id without sharing a
// private annotation with a group that has the same file content.
pub(crate) fn annotations(
    db: &Connection,
    hash: &str,
    group: Option<&str>,
) -> Result<Vec<PdfAnnotation>, String> {
    let mut stmt = db
        .prepare(
            "SELECT id, page_index, kind, color, rects_json, selected_text, comment,
                author_id, author_name, version, updated_at, author_color
         FROM pdf_annotations WHERE paper_sha256=?1 AND group_id IS ?2
            AND deleted_at IS NULL ORDER BY page_index, updated_at, id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![hash, group], |row| {
            let json: String = row.get(4)?;
            let rects = serde_json::from_str(&json).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    4,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
            Ok(PdfAnnotation {
                id: row.get(0)?,
                paper_sha256: hash.into(),
                group_id: group.map(str::to_owned),
                page_index: row.get(1)?,
                kind: row.get(2)?,
                color: row.get(3)?,
                rects,
                selected_text: row.get(5)?,
                comment: row.get(6)?,
                author_id: row.get(7)?,
                author_name: row.get(8)?,
                author_color: row.get(11)?,
                version: row.get(9)?,
                updated_at: row.get(10)?,
                deleted_at: None,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

/// Accept only the next version of the same author's live annotation.
/// An old network event cannot move a UUID across groups or resurrect a tombstone.
pub(crate) fn put_annotation(db: &Connection, a: &PdfAnnotation) -> Result<bool, String> {
    a.validate()?;
    let rects = serde_json::to_string(&a.rects).map_err(|e| e.to_string())?;
    db.execute(
        "INSERT INTO pdf_annotations
            (id, paper_sha256, group_id, page_index, kind, color, rects_json, selected_text, comment,
             author_id, author_name, version, updated_at, deleted_at, author_color)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
         ON CONFLICT(id) DO UPDATE SET
            color=excluded.color, comment=excluded.comment, author_name=excluded.author_name, author_color=excluded.author_color,
            version=excluded.version, updated_at=excluded.updated_at, deleted_at=excluded.deleted_at
         WHERE pdf_annotations.version+1=excluded.version AND pdf_annotations.deleted_at IS NULL
           AND pdf_annotations.author_id=excluded.author_id
           AND pdf_annotations.paper_sha256=excluded.paper_sha256
           AND pdf_annotations.group_id IS excluded.group_id",
        params![a.id,a.paper_sha256,a.group_id,a.page_index,a.kind,a.color,rects,
            a.selected_text,a.comment,a.author_id,a.author_name,a.version,a.updated_at,a.deleted_at,a.author_color]
    ).map(|count|count==1).map_err(|e|e.to_string())
}

pub(crate) fn restore_private_annotation(db: &Connection, a: &PdfAnnotation) -> Result<bool, String> {
    a.validate()?;
    let rects = serde_json::to_string(&a.rects).map_err(|e| e.to_string())?;
    db.execute(
        "INSERT INTO pdf_annotations
            (id, paper_sha256, group_id, page_index, kind, color, rects_json, selected_text, comment,
             author_id, author_name, version, updated_at, deleted_at, author_color)
         VALUES (?1,?2,NULL,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,NULL,?13)
         ON CONFLICT(id) DO UPDATE SET
            color=excluded.color,
            comment=excluded.comment,
            author_name=excluded.author_name,
            author_color=excluded.author_color,
            version=pdf_annotations.version+1,
            updated_at=excluded.updated_at,
            deleted_at=NULL
         WHERE pdf_annotations.group_id IS NULL
           AND pdf_annotations.paper_sha256=excluded.paper_sha256",
        params![
            a.id,
            a.paper_sha256,
            a.page_index,
            a.kind,
            a.color,
            rects,
            a.selected_text,
            a.comment,
            a.author_id,
            a.author_name,
            a.version,
            a.updated_at,
            a.author_color
        ],
    )
    .map(|count| count == 1)
    .map_err(|e| e.to_string())
}

pub(crate) fn soft_delete_annotation(
    db: &Connection,
    hash: &str,
    group: Option<&str>,
    id: &str,
    deleted_at: &str,
) -> Result<bool, String> {
    db.execute(
        "UPDATE pdf_annotations SET deleted_at=?1, updated_at=?1, version=version+1
        WHERE id=?2 AND paper_sha256=?3 AND group_id IS ?4 AND deleted_at IS NULL",
        params![deleted_at, id, hash, group],
    )
    .map(|count| count == 1)
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{now, NormRect};

    #[test]
    fn private_and_group_annotations_stay_separate_across_edit_and_soft_delete() {
        let db = Connection::open_in_memory().unwrap();
        crate::database::initialize(&db).unwrap();
        let hash = "a".repeat(64);
        let mut a = PdfAnnotation {
            id: "private".into(),
            paper_sha256: hash.clone(),
            group_id: None,
            page_index: 3,
            kind: "underline".into(),
            color: "#FDE047".into(),
            rects: vec![NormRect {
                x: 0.12,
                y: 0.4,
                w: 0.7,
                h: 0.02,
            }],
            selected_text: "paper".into(),
            comment: String::new(),
            author_id: "id".into(),
            author_name: "Ada".into(),
            author_color: "#CC785C".into(),
            version: 1,
            updated_at: now(),
            deleted_at: None,
        };
        assert!(put_annotation(&db, &a).unwrap());
        assert!(!put_annotation(&db, &a).unwrap());
        let mut shared = a.clone();
        shared.group_id = Some("group".into());
        shared.version = 2;
        assert!(!put_annotation(&db, &shared).unwrap());
        shared.id = "shared".into();
        shared.version = 1;
        assert!(put_annotation(&db, &shared).unwrap());
        a.version += 1;
        a.comment = "观察".into();
        assert!(put_annotation(&db, &a).unwrap());
        let saved = annotations(&db, &hash, None).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].comment, "观察");
        assert_eq!(saved[0].rects, a.rects);
        assert!(!soft_delete_annotation(&db, &hash, None, &shared.id, &now()).unwrap());
        assert!(soft_delete_annotation(&db, &hash, None, &a.id, &now()).unwrap());
        a.version = 4;
        assert!(!put_annotation(&db, &a).unwrap());
        assert!(annotations(&db, &hash, None).unwrap().is_empty());
        assert_eq!(annotations(&db, &hash, Some("group")).unwrap().len(), 1);
        assert_eq!(
            db.query_row(
                "SELECT version FROM pdf_annotations WHERE id='private'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            3
        );
    }
}
