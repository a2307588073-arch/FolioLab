use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

// Keep the REST endpoint, Atom fallback, browser and EXE links on one release channel.
const REPO_SLUG: &str = "a2307588073-arch/FolioLab";

fn latest_api_url() -> String {
    format!("https://api.github.com/repos/{REPO_SLUG}/releases/latest")
}

fn releases_page() -> String {
    format!("https://github.com/{REPO_SLUG}/releases")
}

fn atom_feed_url() -> String {
    format!("{}.atom", releases_page())
}

fn release_url(tag: &str) -> String {
    format!("{}/tag/{tag}", releases_page())
}

fn windows_asset_name(tag: &str) -> String {
    format!("FolioLab-{tag}-windows-x64.exe")
}

fn asset_url(tag: &str, name: &str) -> String {
    format!("{}/download/{tag}/{name}", releases_page())
}

// Use a single path segment for the version and the Windows artifact.
fn valid_segment(value: &str) -> bool {
    !matches!(value, "" | "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
}

fn windows_asset_url(release: &Value, tag: &str) -> Option<String> {
    let expected = windows_asset_name(tag);
    let mut fallback = None;
    for asset in release.get("assets")?.as_array()? {
        let Some(name) = asset.get("name").and_then(Value::as_str) else {
            continue;
        };
        if !valid_segment(name) || !name.to_ascii_lowercase().ends_with(".exe") {
            continue;
        }
        let url = asset_url(tag, name);
        // A response for a different repository or version must never
        // redirect the in-app installer. GitHub handles its own CDN redirect.
        if asset.get("browser_download_url").and_then(Value::as_str) != Some(url.as_str()) {
            continue;
        }
        if name == expected {
            return Some(url);
        }
        fallback.get_or_insert(url);
    }
    // A source archive is not installable. The UI already opens the release
    // page if there is no Windows executable.
    fallback
}

#[derive(Clone, Debug)]
pub(crate) struct ReleaseInfo {
    pub tag_name: String,
    pub version: String,
    pub title: String,
    pub notes: String,
    pub html_url: String,
    pub asset_url: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) enum UpdateDownloadEvent {
    Progress { downloaded: u64, total: Option<u64> },
    ReadyToRestart(PathBuf),
    Error(String),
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
    let url = latest_api_url();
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

    parse_release_from_api(&val)
}

fn parse_release_from_api(val: &Value) -> Result<ReleaseInfo, String> {
    let tag_name = val
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    if !valid_segment(&tag_name) {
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
    let html_url = release_url(&tag_name);
    let asset_url = windows_asset_url(val, &tag_name);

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
    let url = atom_feed_url();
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
    let tag = if let Some((_, rest)) = entry.split_once("href=\"") {
        let (href, _) = rest.split_once('"')?;
        href.strip_prefix(&format!("{}/tag/", releases_page()))?
    } else {
        // GitHub's entry id ends in the tag even if the link is absent.
        xml_between(entry, "<id>", "</id>")?.rsplit_once('/')?.1
    };
    if !valid_segment(tag) {
        return None;
    }
    let tag_name = tag.to_owned();
    let html_url = release_url(tag);
    let version = tag_name.trim_start_matches(['v', 'V']).to_owned();
    let title = xml_between(entry, "<title>", "</title>")
        .map(unescape_html_entities)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tag_name.clone());
    let notes = xml_between(entry, "<content", "</content>")
        .map(|c| strip_html_tags(&unescape_html_entities(c)))
        .unwrap_or_default();
    let asset_url = Some(asset_url(tag, &windows_asset_name(tag)));
    Some(ReleaseInfo {
        tag_name,
        version,
        title,
        notes,
        html_url,
        asset_url,
    })
}

/// Download the new standalone Windows `.exe` with streaming progress and PE header validation.
pub(crate) fn download_update_exe(url: &str, tx: mpsc::Sender<UpdateDownloadEvent>) {
    let result = (|| -> Result<PathBuf, String> {
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("无法获取当前程序路径：{e}"))?;
        let target_dir = current_exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir);
        let tmp_path = {
            let candidate = target_dir.join(".foliolab-update.tmp.exe");
            // Test writability in exe directory; fall back to %TEMP% if installed in Program Files.
            if std::fs::File::create(&candidate).is_ok() {
                candidate
            } else {
                std::env::temp_dir().join("foliolab-update.tmp.exe")
            }
        };

        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(12))
            .timeout_read(Duration::from_secs(45))
            .build();
        let resp = agent
            .get(url)
            .set("User-Agent", "FolioLab-Updater")
            .call()
            .map_err(|e| format!("下载更新包失败：{e}"))?;
        let total = resp
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok());

        let mut reader = resp.into_reader();
        let mut file = std::fs::File::create(&tmp_path)
            .map_err(|e| format!("无法创建临时更新文件：{e}"))?;
        let mut buf = [0u8; 64 * 1024];
        let mut downloaded: u64 = 0;
        let mut first_two = [0u8; 2];
        let mut header_checked = false;
        let mut last_reported: u64 = 0;

        let _ = tx.send(UpdateDownloadEvent::Progress { downloaded: 0, total });
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("下载中断：{e}"))?;
            if n == 0 {
                break;
            }
            if !header_checked {
                if n >= 2 {
                    first_two.copy_from_slice(&buf[..2]);
                    header_checked = true;
                    if &first_two != b"MZ" {
                        let _ = std::fs::remove_file(&tmp_path);
                        return Err("下载的文件不是有效的 Windows 可执行程序，请稍后重试或前往发布页下载。".to_owned());
                    }
                }
            }
            file.write_all(&buf[..n])
                .map_err(|e| format!("写入更新文件失败：{e}"))?;
            downloaded += n as u64;
            if downloaded.saturating_sub(last_reported) >= 128 * 1024 {
                last_reported = downloaded;
                let _ = tx.send(UpdateDownloadEvent::Progress { downloaded, total });
            }
        }
        file.flush().map_err(|e| format!("保存更新文件失败：{e}"))?;
        drop(file);

        if downloaded < 1_000_000 {
            let _ = std::fs::remove_file(&tmp_path);
            return Err("下载的更新包不完整，请稍后重试。".to_owned());
        }
        let _ = tx.send(UpdateDownloadEvent::Progress { downloaded, total });
        Ok(tmp_path)
    })();

    match result {
        Ok(path) => {
            let _ = tx.send(UpdateDownloadEvent::ReadyToRestart(path));
        }
        Err(err) => {
            let _ = tx.send(UpdateDownloadEvent::Error(err));
        }
    }
}

/// Spawn a hidden detached helper that waits for this process to exit, atomically swaps the
/// downloaded `.exe` over the current executable, and relaunches FolioLab.
pub(crate) fn apply_update_and_relaunch(downloaded_exe: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;

        let current_exe = std::env::current_exe()
            .map_err(|e| format!("无法获取当前程序路径：{e}"))?;
        let pid = std::process::id();
        let src = downloaded_exe
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('\'', "''");
        let dst = current_exe
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('\'', "''");
        let ps_script = format!(
            "$p={pid};$s='{src}';$d='{dst}';\
             for($i=0;$i -lt 60;$i++){{if(-not(Get-Process -Id $p -ErrorAction SilentlyContinue)){{break}};Start-Sleep -Milliseconds 250}};\
             for($i=0;$i -lt 25;$i++){{try{{Move-Item -LiteralPath $s -Destination $d -Force -ErrorAction Stop;break}}catch{{Start-Sleep -Milliseconds 250}}}};\
             Start-Process -FilePath $d"
        );
        let encoded = encode_utf16le_base64(&ps_script);
        std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-ExecutionPolicy",
                "Bypass",
                "-EncodedCommand",
                &encoded,
            ])
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .spawn()
            .map_err(|e| format!("无法启动自动更新器：{e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = downloaded_exe;
        Err("当前平台暂不支持自动替换，请手动下载更新。".to_owned())
    }
}

#[cfg(windows)]
fn encode_utf16le_base64(input: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(input.len() * 2);
    for u in input.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PAGE: &str = "https://github.com/a2307588073-arch/FolioLab/releases/tag/v0.7.1";
    const EXE: &str = "https://github.com/a2307588073-arch/FolioLab/releases/download/v0.7.1/FolioLab-v0.7.1-windows-x64.exe";

    #[test]
    fn both_update_checks_use_the_desktop_repository() {
        assert_eq!(
            latest_api_url(),
            "https://api.github.com/repos/a2307588073-arch/FolioLab/releases/latest"
        );
        assert_eq!(
            atom_feed_url(),
            "https://github.com/a2307588073-arch/FolioLab/releases.atom"
        );
        assert_eq!(release_url("v0.7.1"), PAGE);
        assert!(is_newer_version("0.7.0", "v0.7.1"));
        assert!(!is_newer_version("0.7.1", "v0.7.1"));
        assert!(is_newer_version("0.7.1", "v0.7.2"));
    }

    #[test]
    fn api_and_atom_choose_identical_release_page_and_executable() {
        let data = json!({
            "tag_name":"v0.7.1", "name":"FolioLab v0.7.1", "body":"更新来源",
            "html_url": PAGE,
            "assets":[
                {"name":"FolioLab-v0.7.1-source.zip", "browser_download_url":asset_url("v0.7.1","FolioLab-v0.7.1-source.zip")},
                {"name":"FolioLab.exe", "browser_download_url":asset_url("v0.7.1","FolioLab.exe")},
                {"name":"FolioLab-v0.7.1-windows-x64.exe", "browser_download_url":EXE}
            ]
        });
        let api = parse_release_from_api(&data).unwrap();
        let xml = format!(
            r#"<feed><entry><link rel="alternate" href="{PAGE}"/><title>FolioLab v0.7.1</title><content type="html">更新来源</content></entry></feed>"#
        );
        let feed = parse_release_from_atom(&xml).unwrap();
        for release in [api, feed] {
            assert_eq!(release.tag_name, "v0.7.1");
            assert_eq!(release.version, "0.7.1");
            assert_eq!(release.notes, "更新来源");
            assert_eq!(release.html_url, PAGE);
            assert_eq!(release.asset_url.as_deref(), Some(EXE));
        }
    }

    #[test]
    fn stale_or_missing_assets_open_the_current_release_instead() {
        for url in [
            "https://github.com/another/FolioLab/releases/download/v0.7.1/FolioLab.exe",
            "https://github.com/a2307588073-arch/FolioLab/releases/download/v0.7.0/FolioLab.exe",
            "https://github.com/a2307588073-arch/FolioLab-copy/releases/download/v0.7.1/FolioLab.exe",
        ] {
            let release = parse_release_from_api(&json!({
                "tag_name":"v0.7.1", "html_url":"https://github.com/another/FolioLab/releases/tag/v0.7.1",
                "assets":[{"name":"FolioLab.exe","browser_download_url":url},
                    {"name":"FolioLab-source.zip","browser_download_url":asset_url("v0.7.1","FolioLab-source.zip")}]
            })).unwrap();
            assert_eq!(release.html_url, PAGE);
            assert!(release.asset_url.is_none());
        }
        let empty = parse_release_from_api(&json!({"tag_name":"v0.7.1"})).unwrap();
        assert_eq!(empty.html_url, PAGE);
        assert!(empty.asset_url.is_none());
    }

    #[test]
    fn other_windows_exe_names_from_the_same_tag_keep_working() {
        let url =
            "https://github.com/a2307588073-arch/FolioLab/releases/download/v0.7.1/FolioLab.exe";
        let release = parse_release_from_api(&json!({
            "tag_name":"v0.7.1", "assets":[{"name":"FolioLab.exe","browser_download_url":url}]
        }))
        .unwrap();
        assert_eq!(release.asset_url.as_deref(), Some(url));
    }

    #[test]
    fn atom_id_fallback_cannot_leave_the_repository() {
        let feed =
            "<feed><entry><id>tag:github.com,2008:Repository/1517869429/v0.7.1</id></entry></feed>";
        let release = parse_release_from_atom(feed).unwrap();
        assert_eq!(release.html_url, PAGE);
        assert_eq!(release.asset_url.as_deref(), Some(EXE));
        let wrong = r#"<feed><entry><link href="https://github.com/another/FolioLab/releases/tag/v0.7.1"/></entry></feed>"#;
        assert!(parse_release_from_atom(wrong).is_none());
        for tag in ["", "..", "v0.7.1/extra", "v0.7.1?x", "v0.7.1#fragment"] {
            assert!(parse_release_from_api(&json!({"tag_name":tag})).is_err());
            let feed = format!(
                r#"<feed><entry><link href="{}/tag/{tag}"/></entry></feed>"#,
                releases_page()
            );
            assert!(parse_release_from_atom(&feed).is_none());
        }
    }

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
            <id>tag:github.com,2008:Repository/1517869429/v0.6.2</id>
            <link rel="alternate" type="text/html" href="https://github.com/a2307588073-arch/FolioLab/releases/tag/v0.6.2"/>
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
