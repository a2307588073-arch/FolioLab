use serde_json::Value;
use std::time::Duration;

pub(crate) const REPO_SLUG: &str = "shiscool/FolioLab";
pub(crate) const RELEASES_PAGE_URL: &str = "https://github.com/shiscool/FolioLab/releases";

#[derive(Clone, Debug)]
pub(crate) struct ReleaseInfo {
    pub tag_name: String,
    pub version: String,
    pub title: String,
    pub notes: String,
    pub html_url: String,
    pub asset_url: Option<String>,
}

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub(crate) fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub(crate) fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    match fetch_latest_release_via_api() {
        Ok(info) => Ok(info),
        Err(api_err) => fetch_latest_release_via_atom().map_err(|atom_err| {
            format!("检查更新失败（GitHub 接口限流或网络异常）：{api_err}；备用源：{atom_err}")
        }),
    }
}

fn fetch_latest_release_via_api() -> Result<ReleaseInfo, String> {
    let url = format!("https://api.github.com/repos/{REPO_SLUG}/releases/latest");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(10))
        .timeout(Duration::from_secs(14))
        .build();
    let resp = agent
        .get(&url)
        .set("User-Agent", "FolioLab-Updater")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("{e}"))?;
    let val: Value = resp
        .into_json()
        .map_err(|e| format!("解析发布信息失败：{e}"))?;

    let tag_name = val
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    if tag_name.is_empty() {
        return Err("未检测到有效发行版本号。".into());
    }
    let version = tag_name.trim_start_matches(['v', 'V']).to_owned();
    let title = val
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&tag_name)
        .to_owned();
    let notes = val
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    let html_url = val
        .get("html_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(RELEASES_PAGE_URL)
        .to_owned();
    let asset_url = val
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .find(|a| {
                    a.get("name")
                        .and_then(Value::as_str)
                        .is_some_and(|n| n.to_ascii_lowercase().ends_with(".exe"))
                })
                .or_else(|| {
                    arr.iter().find(|a| {
                        a.get("name")
                            .and_then(Value::as_str)
                            .is_some_and(|n| n.to_ascii_lowercase().ends_with(".zip"))
                    })
                })
                .or_else(|| arr.first())
                .and_then(|a| a.get("browser_download_url"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        });

    Ok(ReleaseInfo {
        tag_name,
        version,
        title,
        notes,
        html_url,
        asset_url,
    })
}

/// Fallback update check using GitHub's public Atom feed (no GitHub REST API rate limit).
fn fetch_latest_release_via_atom() -> Result<ReleaseInfo, String> {
    let url = format!("https://github.com/{REPO_SLUG}/releases.atom");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(10))
        .timeout(Duration::from_secs(14))
        .build();
    let xml = agent
        .get(&url)
        .set("User-Agent", "FolioLab-Updater")
        .call()
        .map_err(|e| format!("{e}"))?
        .into_string()
        .map_err(|e| format!("读取发布列表失败：{e}"))?;
    parse_release_from_atom(&xml).ok_or_else(|| "未在发布源中检测到有效版本。".to_owned())
}

fn xml_between<'a>(src: &'a str, start_tag: &str, end_tag: &str) -> Option<&'a str> {
    let s = src.find(start_tag)? + start_tag.len();
    let rest = &src[s..];
    let gt = if start_tag.ends_with('>') {
        0
    } else {
        rest.find('>')? + 1
    };
    let body = &rest[gt..];
    let e = body.find(end_tag)?;
    Some(&body[..e])
}

fn unescape_html_entities(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
            }
            '>' => {
                in_tag = false;
                if !out.ends_with('\n') {
                    out.push(' ');
                }
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_release_from_atom(xml: &str) -> Option<ReleaseInfo> {
    let entry = xml_between(xml, "<entry>", "</entry>")?;
    let html_url = entry
        .find("href=\"")
        .and_then(|idx| {
            let rest = &entry[idx + 6..];
            rest.find('"').map(|end| rest[..end].to_owned())
        })
        .unwrap_or_else(|| RELEASES_PAGE_URL.to_owned());
    let tag_name = html_url
        .rsplit("/tag/")
        .next()
        .filter(|s| !s.is_empty() && !s.contains('/'))
        .map(str::to_owned)
        .or_else(|| {
            xml_between(entry, "<id>", "</id>")
                .and_then(|id| id.rsplit('/').next())
                .map(str::to_owned)
        })?;
    if tag_name.is_empty() {
        return None;
    }
    let version = tag_name.trim_start_matches(['v', 'V']).to_owned();
    let title = xml_between(entry, "<title>", "</title>")
        .map(unescape_html_entities)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tag_name.clone());
    let notes = xml_between(entry, "<content", "</content>")
        .map(|c| strip_html_tags(&unescape_html_entities(c)))
        .unwrap_or_default();
    Some(ReleaseInfo {
        tag_name,
        version,
        title,
        notes,
        html_url,
        asset_url: None,
    })
}

#[cfg(test)]
mod tests {
    use super::{is_newer_version, parse_release_from_atom};

    #[test]
    fn compares_semver_tags_correctly() {
        assert!(is_newer_version("0.6.0", "v0.6.1"));
        assert!(is_newer_version("0.6.1", "0.7.0"));
        assert!(is_newer_version("0.6.9", "v1.0.0"));
        assert!(!is_newer_version("0.6.1", "v0.6.1"));
        assert!(!is_newer_version("0.6.2", "v0.6.1"));
    }

    #[test]
    fn parses_github_releases_atom_feed() {
        let xml = r#"<feed><entry>
            <id>tag:github.com,2008:Repository/1513648258/v0.6.2</id>
            <link rel="alternate" type="text/html" href="https://github.com/shiscool/FolioLab/releases/tag/v0.6.2"/>
            <title>FolioLab v0.6.2 (Windows x64)</title>
            <content type="html">&lt;h2&gt;FolioLab v0.6.2&lt;/h2&gt;&lt;p&gt;Bug fixes&lt;/p&gt;</content>
        </entry></feed>"#;
        let info = parse_release_from_atom(xml).expect("should parse atom entry");
        assert_eq!(info.tag_name, "v0.6.2");
        assert_eq!(info.version, "0.6.2");
        assert_eq!(info.title, "FolioLab v0.6.2 (Windows x64)");
        assert!(info.notes.contains("Bug fixes"));
    }
}
