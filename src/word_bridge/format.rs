use super::*;
/// Build the HTML snippet passed to WordCraft `edit.paste` so superscript and non-superscript
/// are ALWAYS explicit and never depend on previous caret toggle state.
pub(crate) fn citation_paste_html(in_text: &str, superscript: bool) -> String {
    let escaped = xml_escape(in_text);
    if superscript {
        format!("<sup>{escaped}</sup>")
    } else {
        format!("<span>{escaped}</span>")
    }
}

pub(crate) fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub(crate) fn citation_tag(paper: &Paper) -> String {
    let surname = first_author_surname(paper);
    let clean_surname: String = surname
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect();
    let prefix = if clean_surname.is_empty() {
        "Ref".to_owned()
    } else {
        clean_surname
    };
    let year: String = paper
        .year
        .chars()
        .filter(char::is_ascii_digit)
        .take(4)
        .collect();
    let year = if year.is_empty() {
        "nd".to_owned()
    } else {
        year
    };
    format!("{prefix}{year}_{}", paper.id.max(0))
}

/// EndNote CWYW temporary citation placeholder, e.g. `{Zhang, 2025 #12}`.
pub(crate) fn endnote_temp_citation(paper: &Paper) -> String {
    let surname = first_author_surname(paper);
    let year = if paper.year.trim().is_empty() {
        "n.d."
    } else {
        paper.year.trim()
    };
    format!("{{{surname}, {year} #{}}}", paper.id)
}

/// EndNote Tagged format (`.enw`).
pub(crate) fn endnote_enw_for(paper: &Paper) -> String {
    let mut out = String::from("%0 Journal Article\n");
    if !paper.title.trim().is_empty() {
        out.push_str(&format!("%T {}\n", paper.title.trim()));
    }
    for author in paper
        .authors
        .split(';')
        .map(str::trim)
        .filter(|a| !a.is_empty())
    {
        out.push_str(&format!("%A {author}\n"));
    }
    if !paper.journal.trim().is_empty() {
        out.push_str(&format!("%J {}\n", paper.journal.trim()));
    }
    if !paper.year.trim().is_empty() {
        out.push_str(&format!("%D {}\n", paper.year.trim()));
    }
    if !paper.volume.trim().is_empty() {
        out.push_str(&format!("%V {}\n", paper.volume.trim()));
    }
    if !paper.issue.trim().is_empty() {
        out.push_str(&format!("%N {}\n", paper.issue.trim()));
    }
    if !paper.pages.trim().is_empty() {
        out.push_str(&format!("%P {}\n", paper.pages.trim()));
    }
    if !paper.doi.trim().is_empty() {
        out.push_str(&format!("%R {}\n", paper.doi.trim()));
    }
    if !paper.abstract_text.trim().is_empty() {
        let single_line = paper.abstract_text.replace(['\r', '\n'], " ");
        out.push_str(&format!("%X {}\n", single_line.trim()));
    }
    for tag in paper
        .tags
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        out.push_str(&format!("%K {tag}\n"));
    }
    out.push('\n');
    out
}

/// EndNote native XML format (`.xml`) for direct import into EndNote.
pub(crate) fn endnote_xml_for_papers(papers: &[Paper]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xml>\n<records>\n");
    for paper in papers {
        out.push_str("  <record>\n");
        out.push_str(&format!("    <rec-number>{}</rec-number>\n", paper.id));
        out.push_str("    <ref-type name=\"Journal Article\">17</ref-type>\n");
        out.push_str("    <contributors><authors>\n");
        for author in paper
            .authors
            .split(';')
            .map(str::trim)
            .filter(|a| !a.is_empty())
        {
            out.push_str(&format!("      <author>{}</author>\n", xml_escape(author)));
        }
        out.push_str("    </authors></contributors>\n");
        out.push_str(&format!(
            "    <titles><title>{}</title><secondary-title>{}</secondary-title></titles>\n",
            xml_escape(paper.title.trim()),
            xml_escape(paper.journal.trim())
        ));
        if !paper.pages.trim().is_empty() {
            out.push_str(&format!(
                "    <pages>{}</pages>\n",
                xml_escape(paper.pages.trim())
            ));
        }
        if !paper.volume.trim().is_empty() {
            out.push_str(&format!(
                "    <volume>{}</volume>\n",
                xml_escape(paper.volume.trim())
            ));
        }
        if !paper.issue.trim().is_empty() {
            out.push_str(&format!(
                "    <number>{}</number>\n",
                xml_escape(paper.issue.trim())
            ));
        }
        if !paper.year.trim().is_empty() {
            out.push_str(&format!(
                "    <dates><year>{}</year></dates>\n",
                xml_escape(paper.year.trim())
            ));
        }
        if !paper.doi.trim().is_empty() {
            out.push_str(&format!(
                "    <electronic-resource-num>{}</electronic-resource-num>\n",
                xml_escape(paper.doi.trim())
            ));
        }
        if !paper.abstract_text.trim().is_empty() {
            out.push_str(&format!(
                "    <abstract>{}</abstract>\n",
                xml_escape(paper.abstract_text.trim())
            ));
        }
        if !paper.tags.trim().is_empty() {
            out.push_str("    <keywords>\n");
            for tag in paper
                .tags
                .split(',')
                .map(str::trim)
                .filter(|t| !t.is_empty())
            {
                out.push_str(&format!("      <keyword>{}</keyword>\n", xml_escape(tag)));
            }
            out.push_str("    </keywords>\n");
        }
        out.push_str("  </record>\n");
    }
    out.push_str("</records>\n</xml>\n");
    out
}

fn split_person_name(author: &str) -> (String, String) {
    let trimmed = author.trim();
    if let Some((last, first)) = trimmed.split_once(',') {
        (last.trim().to_owned(), first.trim().to_owned())
    } else {
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 2 {
            let last = parts.last().copied().unwrap_or_default().to_owned();
            let first = parts[..parts.len() - 1].join(" ");
            (last, first)
        } else {
            (trimmed.to_owned(), String::new())
        }
    }
}

pub(crate) fn word_source_element(paper: &Paper) -> String {
    let tag = citation_tag(paper);
    let mut out = String::new();
    out.push_str("<b:Source xmlns:b=\"http://schemas.openxmlformats.org/officeDocument/2006/bibliography\">\n");
    out.push_str(&format!("  <b:Tag>{}</b:Tag>\n", xml_escape(&tag)));
    out.push_str("  <b:SourceType>JournalArticle</b:SourceType>\n");
    out.push_str(&format!(
        "  <b:Title>{}</b:Title>\n",
        xml_escape(if paper.title.trim().is_empty() {
            "Untitled paper"
        } else {
            paper.title.trim()
        })
    ));
    if !paper.year.trim().is_empty() {
        out.push_str(&format!(
            "  <b:Year>{}</b:Year>\n",
            xml_escape(paper.year.trim())
        ));
    }
    if !paper.journal.trim().is_empty() {
        out.push_str(&format!(
            "  <b:JournalName>{}</b:JournalName>\n",
            xml_escape(paper.journal.trim())
        ));
    }
    if !paper.volume.trim().is_empty() {
        out.push_str(&format!(
            "  <b:Volume>{}</b:Volume>\n",
            xml_escape(paper.volume.trim())
        ));
    }
    if !paper.issue.trim().is_empty() {
        out.push_str(&format!(
            "  <b:Issue>{}</b:Issue>\n",
            xml_escape(paper.issue.trim())
        ));
    }
    if !paper.pages.trim().is_empty() {
        out.push_str(&format!(
            "  <b:Pages>{}</b:Pages>\n",
            xml_escape(paper.pages.trim())
        ));
    }
    if !paper.doi.trim().is_empty() {
        out.push_str(&format!(
            "  <b:DOI>{}</b:DOI>\n",
            xml_escape(paper.doi.trim())
        ));
    }
    let authors: Vec<&str> = paper
        .authors
        .split(';')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .collect();
    if !authors.is_empty() {
        out.push_str("  <b:Author><b:Author><b:NameList>\n");
        for author in authors {
            let (last, first) = split_person_name(author);
            out.push_str("    <b:Person>");
            out.push_str(&format!("<b:Last>{}</b:Last>", xml_escape(&last)));
            if !first.is_empty() {
                out.push_str(&format!("<b:First>{}</b:First>", xml_escape(&first)));
            }
            out.push_str("</b:Person>\n");
        }
        out.push_str("  </b:NameList></b:Author></b:Author>\n");
    }
    out.push_str("</b:Source>");
    out
}

pub(crate) fn word_sources_xml(papers: &[Paper]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <b:Sources SelectedStyle=\"\" xmlns:b=\"http://schemas.openxmlformats.org/officeDocument/2006/bibliography\" xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/bibliography\">\n",
    );
    for paper in papers {
        out.push_str(&word_source_element(paper));
        out.push('\n');
    }
    out.push_str("</b:Sources>\n");
    out
}

pub(crate) fn format_reference(paper: &Paper, style: CitationStyle) -> String {
    let authors = if paper.authors.trim().is_empty() {
        "Unknown".to_owned()
    } else {
        paper
            .authors
            .split(';')
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let title = paper.title.trim();
    let journal = paper.journal.trim();
    let year = paper.year.trim();
    let vol = paper.volume.trim();
    let issue = paper.issue.trim();
    let pages = paper.pages.trim();
    let doi = paper.doi.trim();

    match style {
        CitationStyle::GbT7714 => {
            let mut s = format!("{authors}. {title}[J].");
            if !journal.is_empty() {
                s.push_str(&format!(" {journal}"));
            }
            if !year.is_empty() {
                s.push_str(&format!(", {year}"));
            }
            if !vol.is_empty() {
                s.push_str(&format!(", {vol}"));
                if !issue.is_empty() {
                    s.push_str(&format!("({issue})"));
                }
            }
            if !pages.is_empty() {
                s.push_str(&format!(": {pages}"));
            }
            s.push('.');
            if !doi.is_empty() {
                s.push_str(&format!(" DOI:{doi}."));
            }
            s
        }
        CitationStyle::Apa | CitationStyle::Harvard => {
            let year_part = if year.is_empty() { "n.d." } else { year };
            let mut s = format!("{authors} ({year_part}). {title}.");
            if !journal.is_empty() {
                s.push_str(&format!(" {journal}"));
            }
            if !vol.is_empty() {
                s.push_str(&format!(", {vol}"));
                if !issue.is_empty() {
                    s.push_str(&format!("({issue})"));
                }
            }
            if !pages.is_empty() {
                s.push_str(&format!(", {pages}"));
            }
            s.push('.');
            if !doi.is_empty() {
                s.push_str(&format!(" https://doi.org/{doi}"));
            }
            s
        }
        CitationStyle::Ieee => {
            let mut s = format!("{authors}, \"{title},\"");
            if !journal.is_empty() {
                s.push_str(&format!(" {journal},"));
            }
            if !vol.is_empty() {
                s.push_str(&format!(" vol. {vol},"));
            }
            if !issue.is_empty() {
                s.push_str(&format!(" no. {issue},"));
            }
            if !pages.is_empty() {
                s.push_str(&format!(" pp. {pages},"));
            }
            if !year.is_empty() {
                s.push_str(&format!(" {year}."));
            }
            if !doi.is_empty() {
                s.push_str(&format!(" doi: {doi}."));
            }
            s
        }
        CitationStyle::Chicago | CitationStyle::Mla => {
            let mut s = format!("{authors}. \"{title}.\"");
            if !journal.is_empty() {
                s.push_str(&format!(" {journal}"));
            }
            if !vol.is_empty() {
                s.push_str(&format!(" {vol}"));
                if !issue.is_empty() {
                    s.push_str(&format!(", no. {issue}"));
                }
            }
            if !year.is_empty() {
                s.push_str(&format!(" ({year})"));
            }
            if !pages.is_empty() {
                s.push_str(&format!(": {pages}"));
            }
            s.push('.');
            s
        }
    }
}

pub(crate) fn format_bibliography_line(
    paper: &Paper,
    number: usize,
    style: CitationStyle,
) -> String {
    let body = format_reference(paper, style);
    if style.is_numerical() {
        format!("[{number}] {body}")
    } else {
        body
    }
}
