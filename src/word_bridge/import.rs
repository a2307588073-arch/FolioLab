use super::Paper;
pub(crate) fn parse_endnote_or_ris(content: &str, ext: &str) -> Vec<Paper> {
    let lower = ext.to_ascii_lowercase();
    if lower == "enw" {
        parse_enw(content)
    } else if lower == "xml" {
        parse_endnote_xml(content)
    } else {
        parse_ris(content)
    }
}

fn parse_enw(content: &str) -> Vec<Paper> {
    let mut papers = Vec::new();
    let mut current = Paper::default();
    let mut authors = Vec::new();
    let mut tags = Vec::new();
    let mut has_data = false;

    let flush = |papers: &mut Vec<Paper>,
                 current: &mut Paper,
                 authors: &mut Vec<String>,
                 tags: &mut Vec<String>,
                 has_data: &mut bool| {
        if *has_data {
            current.authors = authors.join("; ");
            current.tags = tags.join(", ");
            if current.title.trim().is_empty() {
                current.title = "Untitled paper".to_owned();
            }
            current.reading_status = "To read".to_owned();
            papers.push(std::mem::take(current));
            authors.clear();
            tags.clear();
            *has_data = false;
        }
    };

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            flush(
                &mut papers,
                &mut current,
                &mut authors,
                &mut tags,
                &mut has_data,
            );
            continue;
        }
        if line.starts_with("%0 ") {
            flush(
                &mut papers,
                &mut current,
                &mut authors,
                &mut tags,
                &mut has_data,
            );
            has_data = true;
            continue;
        }
        if line.len() >= 3 && line.starts_with('%') && line.as_bytes()[2] == b' ' {
            let tag = line.as_bytes()[1] as char;
            let value = line[3..].trim();
            has_data = true;
            match tag {
                'T' => current.title = value.to_owned(),
                'A' => authors.push(value.to_owned()),
                'J' | 'B' => {
                    if current.journal.is_empty() {
                        current.journal = value.to_owned();
                    }
                }
                'D' => current.year = value.chars().take(4).collect(),
                'V' => current.volume = value.to_owned(),
                'N' => current.issue = value.to_owned(),
                'P' => current.pages = value.to_owned(),
                'R' => current.doi = value.to_owned(),
                'X' => current.abstract_text = value.to_owned(),
                'K' => tags.push(value.to_owned()),
                _ => {}
            }
        }
    }
    flush(
        &mut papers,
        &mut current,
        &mut authors,
        &mut tags,
        &mut has_data,
    );
    papers
}

fn parse_ris(content: &str) -> Vec<Paper> {
    let mut papers = Vec::new();
    let mut current = Paper::default();
    let mut authors = Vec::new();
    let mut tags = Vec::new();
    let mut start_page = String::new();
    let mut end_page = String::new();
    let mut has_data = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.starts_with("ER  -") {
            if has_data {
                current.authors = authors.join("; ");
                current.tags = tags.join(", ");
                if !start_page.is_empty() {
                    current.pages = if end_page.is_empty() {
                        start_page.clone()
                    } else {
                        format!("{start_page}-{end_page}")
                    };
                }
                if current.title.trim().is_empty() {
                    current.title = "Untitled paper".to_owned();
                }
                current.reading_status = "To read".to_owned();
                papers.push(std::mem::take(&mut current));
                authors.clear();
                tags.clear();
                start_page.clear();
                end_page.clear();
                has_data = false;
            }
            continue;
        }
        if let Some((tag, val)) = line.split_once("  - ") {
            let tag = tag.trim();
            let value = val.trim();
            has_data = true;
            match tag {
                "TI" | "T1" => current.title = value.to_owned(),
                "AU" | "A1" => authors.push(value.to_owned()),
                "JO" | "JF" | "T2" => {
                    if current.journal.is_empty() {
                        current.journal = value.to_owned();
                    }
                }
                "PY" | "Y1" => current.year = value.chars().take(4).collect(),
                "VL" => current.volume = value.to_owned(),
                "IS" => current.issue = value.to_owned(),
                "SP" => start_page = value.to_owned(),
                "EP" => end_page = value.to_owned(),
                "DO" => current.doi = value.to_owned(),
                "AB" | "N2" => current.abstract_text = value.to_owned(),
                "KW" => tags.push(value.to_owned()),
                _ => {}
            }
        }
    }
    papers
}

fn strip_xml_tags(input: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .trim()
        .to_owned()
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start_pos = block.find(&open)?;
    let content_start = block[start_pos..].find('>')? + start_pos + 1;
    let end_pos = block[content_start..].find(&close)? + content_start;
    let val = strip_xml_tags(&block[content_start..end_pos]);
    (!val.is_empty()).then_some(val)
}

fn extract_all_xml_tags(block: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(rel) = block[cursor..].find(&open) {
        let start_pos = cursor + rel;
        let Some(gt) = block[start_pos..].find('>') else {
            break;
        };
        let content_start = start_pos + gt + 1;
        let Some(end_rel) = block[content_start..].find(&close) else {
            break;
        };
        let end_pos = content_start + end_rel;
        let val = strip_xml_tags(&block[content_start..end_pos]);
        if !val.is_empty() {
            out.push(val);
        }
        cursor = end_pos + close.len();
    }
    out
}

fn parse_endnote_xml(content: &str) -> Vec<Paper> {
    let mut papers = Vec::new();
    let mut cursor = 0;
    while let Some(rel) = content[cursor..].find("<record") {
        let start = cursor + rel;
        let Some(end_rel) = content[start..].find("</record>") else {
            break;
        };
        let block = &content[start..start + end_rel + "</record>".len()];
        let mut paper = Paper {
            title: extract_xml_tag(block, "title").unwrap_or_else(|| "Untitled paper".to_owned()),
            authors: extract_all_xml_tags(block, "author").join("; "),
            journal: extract_xml_tag(block, "secondary-title")
                .or_else(|| extract_xml_tag(block, "full-title"))
                .unwrap_or_default(),
            year: extract_xml_tag(block, "year").unwrap_or_default(),
            volume: extract_xml_tag(block, "volume").unwrap_or_default(),
            issue: extract_xml_tag(block, "number").unwrap_or_default(),
            pages: extract_xml_tag(block, "pages").unwrap_or_default(),
            doi: extract_xml_tag(block, "electronic-resource-num").unwrap_or_default(),
            abstract_text: extract_xml_tag(block, "abstract").unwrap_or_default(),
            tags: extract_all_xml_tags(block, "keyword").join(", "),
            reading_status: "To read".to_owned(),
            ..Paper::default()
        };
        if paper.year.len() > 4 {
            paper.year = paper.year.chars().take(4).collect();
        }
        papers.push(paper);
        cursor = start + end_rel + "</record>".len();
    }
    papers
}
