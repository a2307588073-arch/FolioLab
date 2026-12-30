//! Non-destructive OpenAlex/Crossref completion. Save only eligible blank fields,
//! never the rest of the live form (which may contain unpublished local edits).
use super::*;

fn unfilled(value: &str, title: bool) -> bool {
    let value = value.trim();
    value.is_empty() || (title && value.eq_ignore_ascii_case("Untitled paper"))
}

impl PaperApp {
    pub(super) fn apply_online_metadata(&mut self, id: i64, meta: pdf_tools::ScannedMetadata) {
        let before = self.lookup_start.take();
        let Some(mut form) = self.selected.as_ref().filter(|p| p.id == id).cloned() else {
            return;
        };
        let lookup = before.as_ref().unwrap_or(&form);
        if lookup.id != id || lookup.title != form.title || lookup.doi != form.doi {
            self.set_notice(NoticeKind::Info, tr(self.language, "lookup_changed"));
            return;
        }
        let Some(mut saved) = self.editor_base(id).cloned() else {
            return;
        };
        // Read committed values independently. Check both the request-time
        // text and the current text in addition to the persisted value.
        let start = lookup.clone();
        let result = (|| -> Result<usize, String> {
            let tx = self.db.transaction().map_err(|e| e.to_string())?;
            let mut total = 0;
            macro_rules! fill {
                ($($field:ident),+ $(,)?) => {
                    $(if let Some(value)=meta.$field.as_deref().map(str::trim).filter(|v|!v.is_empty()) {
                        let is_title=stringify!($field)=="title";
                        if unfilled(&saved.$field,is_title)
                            && unfilled(&form.$field,is_title)
                            && start.$field==form.$field
                            && saved.$field==form.$field
                            && !unfilled(value,is_title)
                        {
                            let rows=tx.execute(concat!(
                                "UPDATE papers SET ",stringify!($field),"=?1 WHERE id=?2 AND ",
                                stringify!($field),"=?3"
                            ),params![value,id,&saved.$field]).map_err(|e|e.to_string())?;
                            if rows == 1 {
                                saved.$field=value.to_owned();
                                form.$field=value.to_owned();
                                total+=1;
                            }
                        }
                    })+
                };
            }
            fill!(
                title,
                authors,
                year,
                journal,
                volume,
                issue,
                pages,
                doi,
                abstract_text
            );
            tx.commit().map_err(|e| e.to_string())?;
            Ok(total)
        })();
        match result {
            Ok(0) => self.set_notice(NoticeKind::Info, tr(self.language, "lookup_no_blanks")),
            Ok(n) => {
                self.editor.base = Some(saved);
                self.selected = Some(form);
                if let Err(err) = self.reload() {
                    self.set_notice(NoticeKind::Error, err);
                } else {
                    self.set_notice(
                        NoticeKind::Success,
                        if self.language == Language::Chinese {
                            format!("已补全并保存 {n} 个空字段，保留已有内容。")
                        } else {
                            format!("Filled and saved {n} empty fields. Existing values were kept.")
                        },
                    );
                }
            }
            Err(error) => self.set_notice(NoticeKind::Error, error),
        }
    }
}
