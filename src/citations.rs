use crate::models::Paper;
use csv::Writer;
use std::path::Path;

pub(crate) fn bibtex_escape(value: &str) -> String {
    value
        .replace('\\', "\\textbackslash{}")
        .replace('{', "\\{")
        .replace('}', "\\}")
        .replace('&', "\\&")
        .replace('%', "\\%")
        .replace('$', "\\$")
        .replace('#', "\\#")
        .replace('_', "\\_")
}

pub(crate) fn bibtex_for(paper: &Paper) -> String {
    let surname = paper
        .authors
        .split(';')
        .next()
        .unwrap_or("paper")
        .split_whitespace()
        .last()
        .unwrap_or("paper");
    let year = if paper.year.is_empty() {
        "nd"
    } else {
        &paper.year
    };
    let title_word = paper.title.split_whitespace().next().unwrap_or("paper");
    let surname: String = surname
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let authors = paper
        .authors
        .split(';')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" and ");
    let key = format!(
        "{}{}{}{}",
        surname.to_lowercase(),
        year,
        title_word
            .chars()
            .take(3)
            .collect::<String>()
            .to_lowercase(),
        paper.id
    );
    format!("@article{{{},\n  title = {{{}}},\n  author = {{{}}},\n  journal = {{{}}},\n  year = {{{}}},\n  volume = {{{}}},\n  number = {{{}}},\n  pages = {{{}}},\n  doi = {{{}}}\n}}\n\n",
        key, bibtex_escape(&paper.title), bibtex_escape(&authors), bibtex_escape(&paper.journal),
        bibtex_escape(&paper.year), bibtex_escape(&paper.volume), bibtex_escape(&paper.issue),
        bibtex_escape(&paper.pages), bibtex_escape(&paper.doi))
}

pub(crate) fn ris_for(paper: &Paper) -> String {
    let mut ris = format!("TY  - JOUR\nTI  - {}\n", paper.title);
    for author in paper
        .authors
        .split(';')
        .map(str::trim)
        .filter(|author| !author.is_empty())
    {
        ris.push_str(&format!("AU  - {author}\n"));
    }
    for (field, value) in [
        ("JO", paper.journal.as_str()),
        ("PY", paper.year.as_str()),
        ("VL", paper.volume.as_str()),
        ("IS", paper.issue.as_str()),
        ("SP", paper.pages.as_str()),
        ("DO", paper.doi.as_str()),
        ("AB", paper.abstract_text.as_str()),
    ] {
        if !value.is_empty() {
            ris.push_str(&format!("{field}  - {value}\n"));
        }
    }
    ris.push_str("ER  - \n\n");
    ris
}

pub(crate) fn write_csv_rows(path: &Path, papers: &[Paper]) -> Result<(), String> {
    let mut writer = Writer::from_path(path).map_err(|error| error.to_string())?;
    writer
        .write_record([
            "title",
            "authors",
            "year",
            "journal",
            "volume",
            "issue",
            "pages",
            "doi",
            "abstract",
            "tags",
            "reading_status",
            "rating",
            "notes",
            "pdf_path",
        ])
        .map_err(|error| error.to_string())?;
    for paper in papers {
        writer
            .write_record([
                paper.title.as_str(),
                paper.authors.as_str(),
                paper.year.as_str(),
                paper.journal.as_str(),
                paper.volume.as_str(),
                paper.issue.as_str(),
                paper.pages.as_str(),
                paper.doi.as_str(),
                paper.abstract_text.as_str(),
                paper.tags.as_str(),
                paper.reading_status.as_str(),
                &paper.rating.to_string(),
                paper.notes.as_str(),
                paper.pdf_path.as_str(),
            ])
            .map_err(|error| error.to_string())?;
    }
    writer.flush().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bibtex_escapes_special_characters_and_exports_extended_fields() {
        let paper = Paper {
            title: "A & B study".to_owned(),
            authors: "Zhang, Mei".to_owned(),
            year: "2025".to_owned(),
            volume: "12".to_owned(),
            issue: "3".to_owned(),
            pages: "44-52".to_owned(),
            doi: "10.1000/example".to_owned(),
            ..Paper::default()
        };
        let entry = bibtex_for(&paper);
        assert!(entry.contains("A \\& B study"));
        assert!(entry.contains("volume = {12}"));
        assert!(entry.contains("doi = {10.1000/example}"));
    }

    #[test]
    fn ris_exports_authors_and_metadata() {
        let paper = Paper {
            title: "Example paper".to_owned(),
            authors: "Zhang, Mei; Li, Wei".to_owned(),
            doi: "10.1000/example".to_owned(),
            ..Paper::default()
        };
        let entry = ris_for(&paper);
        assert!(entry.contains("AU  - Zhang, Mei"));
        assert!(entry.contains("AU  - Li, Wei"));
        assert!(entry.contains("DO  - 10.1000/example"));
    }
}
