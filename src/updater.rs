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
        .map_err(|e| format!("检查更新失败：{e}"))?;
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

#[cfg(test)]
mod tests {
    use super::is_newer_version;

    #[test]
    fn compares_semver_tags_correctly() {
        assert!(is_newer_version("0.6.0", "v0.6.1"));
        assert!(is_newer_version("0.6.1", "0.7.0"));
        assert!(is_newer_version("0.6.9", "v1.0.0"));
        assert!(!is_newer_version("0.6.1", "v0.6.1"));
        assert!(!is_newer_version("0.6.2", "v0.6.1"));
    }
}
