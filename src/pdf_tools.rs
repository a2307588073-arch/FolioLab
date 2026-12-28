use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn silent_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ScannedMetadata {
    pub title: Option<String>,
    pub authors: Option<String>,
    pub year: Option<String>,
    pub journal: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub doi: Option<String>,
    pub abstract_text: Option<String>,
}

pub(crate) fn extract_text(path: &Path, limit: usize) -> Option<String> {
    let output = silent_command("pdftotext")
        .args(["-layout"])
        .arg(path)
        .arg("-")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&output.stdout)
            .chars()
            .take(limit)
            .collect(),
    )
}

fn extract_pdf_paren_field(raw: &str, key: &str) -> Option<String> {
    let idx = raw.find(key)?;
    let rest = &raw[idx + key.len()..];
    let trimmed = rest.trim_start();
    if !trimmed.starts_with('(') {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut out = String::new();
    let mut i = 1;
    let mut depth = 1usize;
    while i < bytes.len() && depth > 0 {
        match bytes[i] {
            b'\\' if i + 1 < bytes.len() => {
                i += 1;
                match bytes[i] {
                    b'n' => out.push(' '),
                    b'r' => {}
                    b't' => out.push(' '),
                    b'(' => out.push('('),
                    b')' => out.push(')'),
                    b'\\' => out.push('\\'),
                    other if other.is_ascii_graphic() || other == b' ' => out.push(other as char),
                    _ => {}
                }
            }
            b'(' => {
                depth += 1;
                out.push('(');
            }
            b')' => {
                depth -= 1;
                if depth > 0 {
                    out.push(')');
                }
            }
            b if (0x20..0x7F).contains(&b) => out.push(b as char),
            _ => {}
        }
        i += 1;
        if out.len() > 600 {
            break;
        }
    }
    let clean = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (!clean.is_empty()).then_some(clean)
}

fn find_doi_in_text(text: &str) -> Option<String> {
    let mut cursor = 0;
    while let Some(rel) = text[cursor..].find("10.") {
        let start = cursor + rel;
        let tail = &text[start..];
        let mut chars = tail.chars();
        let prefix: String = chars
            .by_ref()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if prefix.len() >= 7 && tail[prefix.len()..].starts_with('/') {
            let doi: String = tail
                .chars()
                .take_while(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, '.' | '/' | '-' | '_' | '(' | ')')
                })
                .collect();
            let doi = doi.trim_end_matches(['.', ',', ';', ')', ']']).to_owned();
            if doi.len() >= 10 && doi.contains('/') {
                return Some(doi);
            }
        }
        cursor = start + 3;
    }
    None
}

fn find_year_in_text(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    for i in 0..=bytes.len() - 4 {
        let slice = &bytes[i..i + 4];
        if slice.iter().all(u8::is_ascii_digit) {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let next_ok = i + 4 == bytes.len() || !bytes[i + 4].is_ascii_digit();
            if prev_ok && next_ok {
                if let Ok(year_str) = std::str::from_utf8(slice) {
                    if let Ok(y) = year_str.parse::<u32>() {
                        if (1980..=2030).contains(&y) {
                            return Some(year_str.to_owned());
                        }
                    }
                }
            }
        }
    }
    None
}

pub(crate) fn extract_arxiv_id(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let start = lower
        .find("arxiv:")
        .map(|p| p + "arxiv:".len())
        .or_else(|| lower.find("arxiv.").map(|p| p + "arxiv.".len()))?;
    let tail = text[start..].trim_start();
    let raw: String = tail
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    // Modern arXiv IDs look like YYMM.NNNNN (4 digits, dot, 4-5 digits)
    let (left, right) = raw.split_once('.')?;
    if left.len() == 4 && (4..=5).contains(&right.len()) {
        Some(raw)
    } else {
        None
    }
}

pub(crate) fn is_preprint_venue(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower.contains("arxiv")
        || lower == "corr"
        || lower.starts_with("corr ")
        || lower.contains("biorxiv")
        || lower.contains("medrxiv")
        || lower.contains("preprint")
        || lower.contains("ssrn")
        || lower.contains("research square")
        || lower.contains("zenodo")
}

fn extract_abstract_from_text(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let start_pos = lower
        .find("abstract")
        .map(|pos| pos + "abstract".len())
        .or_else(|| text.find("摘要").map(|pos| pos + "摘要".len()))?;
    let tail =
        text[start_pos..].trim_start_matches([':', '：', '—', '-', '.', ' ', '\t', '\r', '\n']);
    let lower_tail = tail.to_ascii_lowercase();
    let mut end = tail.len().min(8000);
    for stop in [
        "\nindex terms",
        "\nkeywords",
        "\nkey words",
        "\n1. introduction",
        "\n1 introduction",
        "\ni. introduction",
        "\n关键词",
        "\n1 引言",
        "\n一、",
    ] {
        if let Some(pos) = lower_tail.find(stop) {
            if pos > 40 && pos < end {
                end = pos;
            }
        }
    }
    while !tail.is_char_boundary(end) {
        end -= 1;
    }
    let snippet = tail[..end]
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (snippet.len() >= 30).then_some(snippet)
}

fn extract_journal_from_text(text: &str) -> Option<String> {
    for line in text.lines().take(25) {
        let trimmed = line.trim();
        if trimmed.len() < 6 || trimmed.len() > 140 {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("ieee transactions")
            || lower.contains("proceedings of")
            || lower.contains("journal of")
            || lower.contains("nature ")
            || lower.contains("science ")
            || lower.contains("optics express")
            || lower.contains("sensors")
            || lower.contains("conference on")
            || lower.contains("symposium on")
            || lower.contains("cvpr")
            || lower.contains("iccv")
            || lower.contains("neurips")
            || lower.contains("arxiv:")
            || trimmed.contains("学报")
            || trimmed.contains("期刊")
        {
            return Some(trimmed.to_owned());
        }
    }
    None
}

/// Scan a local PDF for title, authors, year, journal, DOI, and abstract using both
/// raw PDF metadata streams and extracted first-page text (if `pdftotext` is available).
pub(crate) fn scan_pdf_metadata(path: &Path, extracted_text: Option<&str>) -> ScannedMetadata {
    let mut meta = ScannedMetadata::default();

    if let Ok(mut file) = fs::File::open(path) {
        use std::io::{Read, Seek, SeekFrom};
        let mut head_bytes = vec![];
        let mut tail_bytes = vec![];
        let _ = (&mut file).take(65_536).read_to_end(&mut head_bytes);
        if let Ok(size) = file.metadata().map(|m| m.len()) {
            if size > 65_536 && file.seek(SeekFrom::Start(size - 65_536)).is_ok() {
                let _ = file.take(65_536).read_to_end(&mut tail_bytes);
            }
        }
        let head = String::from_utf8_lossy(&head_bytes);
        let tail = String::from_utf8_lossy(&tail_bytes);
        // Document-level /Info dictionary lives near the PDF tail; embedded SVG/figure
        // objects (e.g. "orcid_button-web", "Fig8") appear near the head, so scan tail first.
        for chunk in [tail.as_ref(), head.as_ref()] {
            if meta.title.is_none() {
                if let Some(t) = extract_pdf_paren_field(chunk, "/Title") {
                    let cleaned = clean_metadata_title(&t);
                    if !is_junk_pdf_title(&cleaned) {
                        meta.title = Some(cleaned);
                    }
                }
            }
            if meta.authors.is_none() {
                if let Some(a) = extract_pdf_paren_field(chunk, "/Author") {
                    let cleaned = decode_html_entities(&a).replace(',', ";");
                    if !cleaned.trim().is_empty() {
                        meta.authors = Some(cleaned);
                    }
                }
            }
            if meta.year.is_none() {
                if let Some(d) = extract_pdf_paren_field(chunk, "/CreationDate")
                    .or_else(|| extract_pdf_paren_field(chunk, "/ModDate"))
                {
                    if let Some(y) = find_year_in_text(&d) {
                        meta.year = Some(y);
                    }
                }
            }
            if meta.doi.is_none() {
                meta.doi = find_doi_in_text(chunk);
            }
            if meta.journal.is_none() {
                if let Some(s) = extract_pdf_paren_field(chunk, "/Subject") {
                    if s.len() >= 5 && s.len() <= 120 {
                        meta.journal = Some(s);
                    }
                }
            }
        }
    }

    if let Some(text) = extracted_text {
        let head: String = text.chars().take(16_000).collect();
        if meta.doi.is_none() {
            meta.doi = find_doi_in_text(&head);
        }
        if meta.year.is_none() {
            meta.year = find_year_in_text(&head);
        }
        if meta.journal.is_none() {
            meta.journal = extract_journal_from_text(&head);
        }
        if meta.abstract_text.is_none() {
            meta.abstract_text = extract_abstract_from_text(&head);
        }
    }

    meta
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(15))
        .user_agent("LocalPaperVault/0.6 (mailto:research@localhost)")
        .build()
}

fn url_encode_query(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode_openalex_inverted_index(inv: &serde_json::Value) -> Option<String> {
    let obj = inv.as_object()?;
    let mut pairs: Vec<(usize, &str)> = Vec::new();
    for (word, positions) in obj {
        if let Some(arr) = positions.as_array() {
            for pos in arr {
                if let Some(idx) = pos.as_u64() {
                    pairs.push((idx as usize, word.as_str()));
                }
            }
        }
    }
    if pairs.is_empty() {
        return None;
    }
    pairs.sort_unstable_by_key(|(idx, _)| *idx);
    let text = pairs
        .into_iter()
        .map(|(_, w)| w)
        .collect::<Vec<_>>()
        .join(" ");
    (!text.trim().is_empty()).then_some(text)
}

pub(crate) fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';').filter(|&pos| pos > 0 && pos <= 12) {
            let entity = &after[..semi];
            let decoded_char = if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(dec) = entity.strip_prefix('#') {
                dec.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some(' '),
                    "times" => Some('×'),
                    "ndash" => Some('–'),
                    "mdash" => Some('—'),
                    "minus" => Some('−'),
                    "plusmn" => Some('±'),
                    "deg" => Some('°'),
                    "mu" => Some('μ'),
                    "alpha" => Some('α'),
                    "beta" => Some('β'),
                    "gamma" => Some('γ'),
                    "delta" => Some('δ'),
                    "Delta" => Some('Δ'),
                    _ => None,
                }
            };
            if let Some(ch) = decoded_char {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

pub(crate) fn clean_metadata_title(input: &str) -> String {
    strip_html_tags(input)
}

pub(crate) fn is_junk_pdf_title(title: &str) -> bool {
    let trimmed = title.trim();
    if trimmed.chars().count() < 6 {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "untitled"
            | "untitled paper"
            | "print"
            | "document"
            | "manuscript"
            | "paper"
            | "article"
            | "draft"
            | "proof"
            | "cover"
            | "main"
            | "output"
            | "export"
    ) {
        return true;
    }
    if lower.contains("orcid_button")
        || lower.contains("orcid-button")
        || lower.contains("button-web")
        || lower.starts_with("microsoft word")
        || lower.starts_with("powerpoint")
        || lower.ends_with(".pdf")
        || lower.ends_with(".doc")
        || lower.ends_with(".docx")
        || lower.ends_with(".tex")
        || lower.ends_with(".dvi")
        || lower.ends_with(".eps")
        || lower.ends_with(".svg")
        || lower.ends_with(".ai")
        || lower.ends_with(".png")
        || lower.ends_with(".jpg")
    {
        return true;
    }
    // Reject figure/table/slide object labels like "Fig8", "Fig. 3", "Figure 1", "Table 2"
    for prefix in ["fig", "figure", "table", "slide", "chart", "img"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let r = rest.trim_start_matches(['.', ' ', '_', '-']);
            if !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric()) && r.len() <= 5 {
                return true;
            }
        }
    }
    // Reject short single-token asset identifiers without spaces (e.g. "ic_logo-web")
    if !trimmed.contains(' ')
        && trimmed.len() < 24
        && (trimmed.contains('_') || trimmed.contains('-'))
        && trimmed
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
    {
        return true;
    }
    false
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_html_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_xml_between(xml: &str, open_tag: &str, close_tag: &str) -> Option<String> {
    let start = xml.find(open_tag)?;
    let content_start = xml[start..].find('>')? + start + 1;
    let end = xml[content_start..].find(close_tag)? + content_start;
    let text = strip_html_tags(&xml[content_start..end]);
    (!text.is_empty()).then_some(text)
}

fn set_venue_preferring_published(meta: &mut ScannedMetadata, candidate: Option<String>) {
    let Some(cand) = candidate.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()) else {
        return;
    };
    let current_is_preprint = meta
        .journal
        .as_deref()
        .is_none_or(is_preprint_venue);
    if current_is_preprint || !is_preprint_venue(&cand) && meta.journal.is_none() {
        if !is_preprint_venue(&cand) || meta.journal.is_none() {
            meta.journal = Some(cand);
        }
    }
}

fn set_abstract_preferring_longer(meta: &mut ScannedMetadata, candidate: Option<String>) {
    let Some(cand) = candidate.map(|s| s.trim().to_owned()).filter(|s| s.len() >= 25) else {
        return;
    };
    let replace = meta
        .abstract_text
        .as_deref()
        .is_none_or(|existing| cand.len() > existing.len() + 20);
    if replace {
        meta.abstract_text = Some(cand);
    }
}

pub(crate) fn normalize_search_query_title(input: &str) -> String {
    let mut s = clean_metadata_title(input);
    // Strip leading user-added bracket tags such as "[卷积]", "(数据集)", "（韩国134db）"
    loop {
        let trimmed = s.trim_start();
        let next = if let Some(rest) = trimmed.strip_prefix('[') {
            rest.split_once(']').map(|(_, tail)| tail)
        } else if let Some(rest) = trimmed.strip_prefix('(') {
            rest.split_once(')').map(|(_, tail)| tail)
        } else if let Some(rest) = trimmed.strip_prefix('（') {
            rest.split_once('）').map(|(_, tail)| tail)
        } else if let Some(rest) = trimmed.strip_prefix('【') {
            rest.split_once('】').map(|(_, tail)| tail)
        } else {
            None
        };
        match next {
            Some(tail) if !tail.trim().is_empty() => s = tail.trim().to_owned(),
            _ => break,
        }
    }
    // Strip leading conference session numbering like "7.7_" or "7.8 "
    let bytes = s.as_bytes();
    if bytes.len() > 6 && bytes[0].is_ascii_digit() {
        if let Some(pos) = s.find(['_', ' ']) {
            let prefix = &s[..pos];
            if prefix.len() <= 5
                && prefix.contains('.')
                && prefix.chars().all(|c| c.is_ascii_digit() || c == '.')
            {
                s = s[pos + 1..].trim().to_owned();
            }
        }
    }
    s.replace('_', " ")
        .replace('：', ": ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn title_tokens(input: &str) -> Vec<String> {
    input
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| {
            tok.len() >= 3
                && !matches!(
                    *tok,
                    "the" | "and" | "for" | "with" | "from" | "using" | "based" | "via"
                )
        })
        .map(str::to_owned)
        .collect()
}

fn titles_reasonably_match(query: &str, candidate: &str) -> bool {
    let q_norm = normalize_search_query_title(query).to_ascii_lowercase();
    let c_norm = clean_metadata_title(candidate).to_ascii_lowercase();
    if q_norm.is_empty() || c_norm.is_empty() {
        return false;
    }
    if q_norm == c_norm
        || (q_norm.len() >= 14 && (c_norm.contains(&q_norm) || q_norm.contains(&c_norm)))
    {
        return true;
    }
    let q_tokens = title_tokens(&q_norm);
    let c_tokens = title_tokens(&c_norm);
    if q_tokens.is_empty() || c_tokens.is_empty() {
        return false;
    }
    let hits = q_tokens.iter().filter(|t| c_tokens.contains(t)).count();
    let denom = q_tokens.len().min(c_tokens.len());
    hits >= 2 && (hits * 100 / denom) >= 45
}

/// 5-source scholarly metadata & full abstract lookup:
/// 1. Semantic Scholar (published venue + full abstract, supports ARXIV:{id}, DOI, title)
/// 2. DBLP (authoritative CS/EE conference & journal venue, skips CoRR/arXiv)
/// 3. OpenAlex (scans ALL locations to prefer peer-reviewed venue over arXiv + full abstract)
/// 4. Crossref (volume/issue/pages/DOI/container-title/JATS abstract)
/// 5. Official arXiv Atom API (full `<summary>` abstract + `<arxiv:journal_ref>`)
/// 6. Local PDF text fallback if online match succeeded without an abstract.
pub(crate) fn fetch_online_metadata(
    title: &str,
    doi: &str,
    current_journal: &str,
    pdf_path: Option<&Path>,
) -> Result<ScannedMetadata, String> {
    let mut clean_doi = doi
        .trim()
        .trim_start_matches("doi:")
        .trim_start_matches("https://doi.org/")
        .trim_start_matches("http://doi.org/")
        .trim()
        .to_owned();
    let clean_title = normalize_search_query_title(title);
    let mut arxiv_id = extract_arxiv_id(current_journal)
        .or_else(|| extract_arxiv_id(&clean_doi))
        .or_else(|| extract_arxiv_id(&clean_title));

    // If DOI / arXiv ID is missing (e.g. paper had a junk PDF title like "Print" or "Fig8"),
    // inspect the local PDF first so online lookup can identify the exact paper.
    if clean_doi.is_empty() && arxiv_id.is_none() {
        if let Some(path) = pdf_path.filter(|p| p.exists()) {
            let local_text = extract_text(path, 16_000);
            let local_meta = scan_pdf_metadata(path, local_text.as_deref());
            if let Some(d) = local_meta.doi {
                clean_doi = d;
            }
            if arxiv_id.is_none() {
                arxiv_id = local_text.as_deref().and_then(extract_arxiv_id);
            }
        }
    }

    if clean_doi.is_empty()
        && arxiv_id.is_none()
        && (clean_title.is_empty()
            || clean_title.eq_ignore_ascii_case("untitled paper")
            || is_junk_pdf_title(&clean_title))
    {
        return Err("请先填写有效文献标题或 DOI 后再联网搜索。".to_owned());
    }

    let agent = http_agent();
    let mut meta = ScannedMetadata::default();
    let mut found_online = false;
    let has_exact_id = !clean_doi.is_empty() || arxiv_id.is_some();
    if !clean_doi.is_empty() {
        meta.doi = Some(clean_doi.clone());
    }

    // 1. Semantic Scholar Graph API (great for published venue of arXiv papers + complete abstract!)
    let s2_fields = "title,authors,year,venue,publicationVenue,externalIds,abstract,journal";
    let s2_paper: Option<serde_json::Value> = if let Some(ref aid) = arxiv_id {
        agent
            .get(&format!(
                "https://api.semanticscholar.org/graph/v1/paper/ARXIV:{aid}?fields={s2_fields}"
            ))
            .call()
            .ok()
            .and_then(|r| r.into_json().ok())
    } else if !clean_doi.is_empty() {
        agent
            .get(&format!(
                "https://api.semanticscholar.org/graph/v1/paper/DOI:{}?fields={s2_fields}",
                url_encode_query(&clean_doi)
            ))
            .call()
            .ok()
            .and_then(|r| r.into_json().ok())
    } else {
        agent
            .get(&format!(
                "https://api.semanticscholar.org/graph/v1/paper/search?query={}&limit=1&fields={s2_fields}",
                url_encode_query(&clean_title)
            ))
            .call()
            .ok()
            .and_then(|r| r.into_json::<serde_json::Value>().ok())
            .and_then(|v| v.pointer("/data/0").cloned())
            .filter(|v| {
                v.get("title")
                    .and_then(|t| t.as_str())
                    .is_some_and(|t| titles_reasonably_match(&clean_title, t))
            })
    };

    if let Some(s2) = s2_paper {
        found_online = true;
        if let Some(t) = s2.get("title").and_then(|v| v.as_str()) {
            let cleaned = clean_metadata_title(t);
            if !cleaned.is_empty() {
                meta.title = Some(cleaned);
            }
        }
        if let Some(y) = s2.get("year").and_then(|v| v.as_i64()) {
            meta.year = Some(y.to_string());
        }
        if let Some(d) = s2.pointer("/externalIds/DOI").and_then(|v| v.as_str()) {
            if !d.is_empty() {
                meta.doi = Some(d.to_owned());
            }
        }
        if arxiv_id.is_none() {
            if let Some(aid) = s2.pointer("/externalIds/ArXiv").and_then(|v| v.as_str()) {
                arxiv_id = Some(aid.to_owned());
            }
        }
        if let Some(arr) = s2.get("authors").and_then(|v| v.as_array()) {
            let names: Vec<&str> = arr
                .iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                .collect();
            if !names.is_empty() {
                meta.authors = Some(names.join("; "));
            }
        }
        let s2_venue = s2
            .pointer("/publicationVenue/name")
            .and_then(|v| v.as_str())
            .or_else(|| s2.pointer("/journal/name").and_then(|v| v.as_str()))
            .or_else(|| s2.get("venue").and_then(|v| v.as_str()))
            .map(str::to_owned);
        set_venue_preferring_published(&mut meta, s2_venue);
        if let Some(vol) = s2.pointer("/journal/volume").and_then(|v| v.as_str()) {
            if !vol.trim().is_empty() {
                meta.volume = Some(vol.trim().to_owned());
            }
        }
        if let Some(pg) = s2.pointer("/journal/pages").and_then(|v| v.as_str()) {
            if !pg.trim().is_empty() {
                meta.pages = Some(pg.trim().to_owned());
            }
        }
        set_abstract_preferring_longer(
            &mut meta,
            s2.get("abstract").and_then(|v| v.as_str()).map(str::to_owned),
        );
    }

    let search_title = meta
        .title
        .clone()
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| clean_title.clone());

    // 2. DBLP API (best for finding the real published CS/EE conference/journal venue of arXiv papers!)
    if !search_title.is_empty() && meta.journal.as_deref().is_none_or(is_preprint_venue) {
        if let Ok(resp) = agent
            .get(&format!(
                "https://dblp.org/search/publ/api?q={}&format=json&h=5",
                url_encode_query(&search_title)
            ))
            .call()
        {
            if let Ok(val) = resp.into_json::<serde_json::Value>() {
                if let Some(hits) = val.pointer("/result/hits/hit").and_then(|h| h.as_array()) {
                    for hit in hits {
                        let Some(info) = hit.get("info") else {
                            continue;
                        };
                        let hit_title = info
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        if !has_exact_id && !titles_reasonably_match(&search_title, hit_title) {
                            continue;
                        }
                        let venue = info
                            .get("venue")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        if !is_preprint_venue(venue) {
                            found_online = true;
                            if meta.title.is_none() && !hit_title.trim().is_empty() {
                                meta.title = Some(clean_metadata_title(hit_title).trim_end_matches('.').to_owned());
                            }
                            set_venue_preferring_published(&mut meta, Some(venue.to_owned()));
                            if let Some(y) = info.get("year").and_then(|v| v.as_str()) {
                                meta.year = Some(y.to_owned());
                            }
                            if meta.volume.is_none() {
                                if let Some(vol) = info.get("volume").and_then(|v| v.as_str()) {
                                    meta.volume = Some(vol.to_owned());
                                }
                            }
                            if meta.pages.is_none() {
                                if let Some(pg) = info.get("pages").and_then(|v| v.as_str()) {
                                    meta.pages = Some(pg.to_owned());
                                }
                            }
                            if meta.doi.is_none() {
                                if let Some(d) = info.get("doi").and_then(|v| v.as_str()) {
                                    meta.doi = Some(d.to_owned());
                                }
                            }
                            break;
                        }
                    }
                }
            }
        }
    }

    // 3. OpenAlex API (scans ALL locations so published venue wins over arXiv + full abstract)
    let oa_work: Option<serde_json::Value> = if let Some(ref d) = meta.doi {
        agent
            .get(&format!(
                "https://api.openalex.org/works/https://doi.org/{}",
                url_encode_query(d)
            ))
            .call()
            .ok()
            .and_then(|r| r.into_json().ok())
    } else if !search_title.is_empty() {
        agent
            .get(&format!(
                "https://api.openalex.org/works?search={}&per-page=3",
                url_encode_query(&search_title)
            ))
            .call()
            .ok()
            .and_then(|r| r.into_json::<serde_json::Value>().ok())
            .and_then(|v| v.get("results").and_then(|r| r.as_array()).cloned())
            .and_then(|arr| {
                arr.into_iter().find(|item| {
                    item.get("title")
                        .and_then(|t| t.as_str())
                        .is_some_and(|t| titles_reasonably_match(&search_title, t))
                })
            })
    } else {
        None
    };

    if let Some(oa) = oa_work {
        found_online = true;
        if meta.title.is_none() {
            if let Some(t) = oa.get("title").and_then(|v| v.as_str()) {
                let cleaned = clean_metadata_title(t);
                if !cleaned.is_empty() {
                    meta.title = Some(cleaned);
                }
            }
        }
        if meta.year.is_none() {
            if let Some(y) = oa.get("publication_year").and_then(|v| v.as_i64()) {
                meta.year = Some(y.to_string());
            }
        }
        if meta.doi.is_none() {
            if let Some(d) = oa.get("doi").and_then(|v| v.as_str()) {
                meta.doi = Some(
                    d.trim_start_matches("https://doi.org/")
                        .trim_start_matches("http://doi.org/")
                        .to_owned(),
                );
            }
        }
        // Inspect ALL locations and prefer any non-preprint published venue
        if let Some(locs) = oa.get("locations").and_then(|v| v.as_array()) {
            for loc in locs {
                if let Some(name) = loc.pointer("/source/display_name").and_then(|v| v.as_str()) {
                    set_venue_preferring_published(&mut meta, Some(name.to_owned()));
                }
            }
        }
        if let Some(name) = oa
            .pointer("/primary_location/source/display_name")
            .and_then(|v| v.as_str())
        {
            set_venue_preferring_published(&mut meta, Some(name.to_owned()));
        }
        if meta.authors.is_none() {
            if let Some(arr) = oa.get("authorships").and_then(|v| v.as_array()) {
                let names: Vec<&str> = arr
                    .iter()
                    .filter_map(|a| a.pointer("/author/display_name").and_then(|n| n.as_str()))
                    .collect();
                if !names.is_empty() {
                    meta.authors = Some(names.join("; "));
                }
            }
        }
        if let Some(bib) = oa.get("biblio") {
            if meta.volume.is_none() {
                if let Some(v) = bib.get("volume").and_then(|x| x.as_str()) {
                    meta.volume = Some(v.to_owned());
                }
            }
            if meta.issue.is_none() {
                if let Some(v) = bib.get("issue").and_then(|x| x.as_str()) {
                    meta.issue = Some(v.to_owned());
                }
            }
            if meta.pages.is_none() {
                if let Some(fp) = bib.get("first_page").and_then(|x| x.as_str()) {
                    let pages = match bib.get("last_page").and_then(|x| x.as_str()) {
                        Some(lp) if !lp.is_empty() => format!("{fp}-{lp}"),
                        _ => fp.to_owned(),
                    };
                    meta.pages = Some(pages);
                }
            }
        }
        if let Some(inv) = oa.get("abstract_inverted_index") {
            set_abstract_preferring_longer(&mut meta, decode_openalex_inverted_index(inv));
        }
    }

    // 4. Crossref API (supplements published journal/volume/issue/pages/DOI/abstract)
    let cr_item: Option<serde_json::Value> = if let Some(ref d) = meta.doi {
        agent
            .get(&format!(
                "https://api.crossref.org/works/{}",
                url_encode_query(d)
            ))
            .call()
            .ok()
            .and_then(|r| r.into_json::<serde_json::Value>().ok())
            .and_then(|v| v.get("message").cloned())
    } else if !search_title.is_empty() {
        agent
            .get(&format!(
                "https://api.crossref.org/works?query.title={}&rows=3",
                url_encode_query(&search_title)
            ))
            .call()
            .ok()
            .and_then(|r| r.into_json::<serde_json::Value>().ok())
            .and_then(|v| v.pointer("/message/items").and_then(|r| r.as_array()).cloned())
            .and_then(|arr| {
                arr.into_iter().find(|item| {
                    item.pointer("/title/0")
                        .and_then(|t| t.as_str())
                        .is_some_and(|t| titles_reasonably_match(&search_title, t))
                })
            })
    } else {
        None
    };

    if let Some(cr) = cr_item {
        found_online = true;
        if meta.title.is_none() {
            if let Some(t) = cr.pointer("/title/0").and_then(|v| v.as_str()) {
                let cleaned = clean_metadata_title(t);
                if !cleaned.is_empty() {
                    meta.title = Some(cleaned);
                }
            }
        }
        if let Some(j) = cr.pointer("/container-title/0").and_then(|v| v.as_str()) {
            set_venue_preferring_published(&mut meta, Some(j.to_owned()));
        }
        if meta.doi.is_none() {
            if let Some(d) = cr.get("DOI").and_then(|v| v.as_str()) {
                meta.doi = Some(d.to_owned());
            }
        }
        if meta.volume.is_none() {
            if let Some(v) = cr.get("volume").and_then(|x| x.as_str()) {
                meta.volume = Some(v.to_owned());
            }
        }
        if meta.issue.is_none() {
            if let Some(v) = cr.get("issue").and_then(|x| x.as_str()) {
                meta.issue = Some(v.to_owned());
            }
        }
        if meta.pages.is_none() {
            if let Some(v) = cr.get("page").and_then(|x| x.as_str()) {
                meta.pages = Some(v.to_owned());
            }
        }
        if meta.year.is_none() {
            if let Some(y) = cr
                .pointer("/issued/date-parts/0/0")
                .and_then(|v| v.as_i64())
            {
                meta.year = Some(y.to_string());
            }
        }
        if meta.authors.is_none() {
            if let Some(arr) = cr.get("author").and_then(|v| v.as_array()) {
                let mut names = Vec::new();
                for a in arr {
                    let family = a.get("family").and_then(|v| v.as_str()).unwrap_or("");
                    let given = a.get("given").and_then(|v| v.as_str()).unwrap_or("");
                    if !family.is_empty() && !given.is_empty() {
                        names.push(format!("{family}, {given}"));
                    } else if !family.is_empty() {
                        names.push(family.to_owned());
                    }
                }
                if !names.is_empty() {
                    meta.authors = Some(names.join("; "));
                }
            }
        }
        if let Some(abs) = cr.get("abstract").and_then(|v| v.as_str()) {
            set_abstract_preferring_longer(&mut meta, Some(strip_html_tags(abs)));
        }
    }

    // 5. Official arXiv Atom API (guarantees full `<summary>` abstract + `<arxiv:journal_ref>`!)
    if let Some(ref aid) = arxiv_id {
        if meta.abstract_text.is_none() || meta.journal.as_deref().is_none_or(is_preprint_venue) {
            if let Ok(resp) = agent
                .get(&format!("https://export.arxiv.org/api/query?id_list={aid}"))
                .call()
            {
                if let Ok(xml) = resp.into_string() {
                    if let Some(entry_start) = xml.find("<entry>") {
                        found_online = true;
                        let entry = &xml[entry_start..];
                        if let Some(jref) =
                            extract_xml_between(entry, "<arxiv:journal_ref", "</arxiv:journal_ref>")
                        {
                            set_venue_preferring_published(&mut meta, Some(jref));
                        }
                        if let Some(summary) = extract_xml_between(entry, "<summary", "</summary>")
                        {
                            set_abstract_preferring_longer(&mut meta, Some(summary));
                        }
                        if meta.title.is_none() {
                            if let Some(t) = extract_xml_between(entry, "<title", "</title>") {
                                meta.title = Some(t);
                            }
                        }
                    }
                }
            }
        }
    }

    // 6. Local PDF abstract fallback (only if online lookup matched, so we never falsely report an online hit!)
    if found_online && meta.abstract_text.is_none() {
        if let Some(path) = pdf_path.filter(|p| p.exists()) {
            if let Some(text) = extract_text(path, 20_000) {
                set_abstract_preferring_longer(&mut meta, extract_abstract_from_text(&text));
            }
        }
    }

    if !found_online
        || (meta.title.is_none()
            && meta.authors.is_none()
            && meta.journal.is_none()
            && meta.year.is_none()
            && meta.abstract_text.is_none())
    {
        return Err("未在网上检索到该文献的匹配元数据，请检查标题或补充 DOI 后重试。".to_owned());
    }

    Ok(meta)
}

#[allow(dead_code)]
pub(crate) fn ocr_pdf(path: &Path, unique_id: i64, limit: usize) -> Result<String, String> {
    let temp_dir = std::env::temp_dir().join(format!("paper-vault-ocr-{unique_id}"));
    fs::create_dir_all(&temp_dir).map_err(|error| error.to_string())?;
    let prefix = temp_dir.join("page");
    let rendered = silent_command("pdftoppm")
        .args(["-png", "-r", "120", "-f", "1", "-l", "400"])
        .arg(path)
        .arg(&prefix)
        .output()
        .map_err(|_| {
            let _ = fs::remove_dir_all(&temp_dir);
            "PDF rendering needs pdftoppm on PATH.".to_owned()
        })?;
    if !rendered.status.success() {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(String::from_utf8_lossy(&rendered.stderr).trim().to_owned());
    }
    let mut pages: Vec<PathBuf> = fs::read_dir(&temp_dir)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|page| {
            page.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
        })
        .collect();
    pages.sort();
    let result = (|| -> Result<String, String> {
        let mut text = String::new();
        for page in pages {
            let output = silent_command("tesseract")
                .arg(page)
                .args(["stdout", "-l", "eng+chi_sim"])
                .output()
                .map_err(|_| {
                    "Tesseract was not found. Install Tesseract and eng/chi_sim language data."
                        .to_owned()
                })?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
            }
            text.push_str(&String::from_utf8_lossy(&output.stdout));
            if text.chars().count() >= limit {
                break;
            }
        }
        Ok(text.chars().take(limit).collect())
    })();
    let _ = fs::remove_dir_all(&temp_dir);
    result
}

pub(crate) fn file_hash(source: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = input.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_arxiv_id_and_prefers_published_venue_over_preprint() {
        assert_eq!(
            extract_arxiv_id("arXiv:2511.13720v2 [cs.CV] 7 Jan 2026").as_deref(),
            Some("2511.13720")
        );
        assert!(is_preprint_venue("arXiv (Cornell University)"));
        assert!(is_preprint_venue("CoRR"));
        assert!(!is_preprint_venue("IEEE/CVF Conference on Computer Vision and Pattern Recognition (CVPR)"));

        let mut meta = ScannedMetadata::default();
        set_venue_preferring_published(&mut meta, Some("arXiv (Cornell University)".to_owned()));
        assert_eq!(meta.journal.as_deref(), Some("arXiv (Cornell University)"));
        set_venue_preferring_published(&mut meta, Some("CVPR 2026".to_owned()));
        assert_eq!(meta.journal.as_deref(), Some("CVPR 2026"));
        // Preprint must not overwrite an already-found published venue
        set_venue_preferring_published(&mut meta, Some("CoRR".to_owned()));
        assert_eq!(meta.journal.as_deref(), Some("CVPR 2026"));
    }

    #[test]
    fn long_chinese_abstract_ends_at_a_character_boundary() {
        let source = format!("摘要：{}", "单光子成像".repeat(800));
        let result = extract_abstract_from_text(&source).unwrap();
        assert!(result.len() <= 8000 && result.len() >= 7990);
    }

    #[test]
    fn decodes_html_entities_and_filters_junk_pdf_titles() {
        assert_eq!(
            clean_metadata_title("A 32&#x00D7;32 Flash LiDAR &amp; <i>SPAD</i>"),
            "A 32×32 Flash LiDAR & SPAD"
        );
        assert!(is_junk_pdf_title("Print"));
        assert!(is_junk_pdf_title("Fig8"));
        assert!(is_junk_pdf_title("orcid_button-web"));
        assert!(is_junk_pdf_title("Microsoft Word - paper.docx"));
        assert!(!is_junk_pdf_title("A 32×32 Flash LiDAR SPAD Sensor"));
        assert_eq!(
            normalize_search_query_title("(数据集)LED：A Large-scale Real-world Paired Dataset"),
            "LED: A Large-scale Real-world Paired Dataset"
        );
        assert_eq!(
            normalize_search_query_title("(韩国134db)7.7_A_Fully_Reconfigurable_Hybrid_SPAD"),
            "A Fully Reconfigurable Hybrid SPAD"
        );
        assert!(titles_reasonably_match(
            "LED: A Large-scale Real-world Paired Dataset",
            "LED: A Large-scale Real-world Paired Dataset for Event-based Low-light Enhancement"
        ));
        assert!(!titles_reasonably_match(
            "SciDVS: A Scientific Event Camera",
            "Completely Unrelated Chemistry Synthesis Paper"
        ));
    }
}
