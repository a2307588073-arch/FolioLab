//! Authenticated streaming PDF endpoints. Never trust client filenames, size
//! or hash headers. Incomplete uploads are not visible to GET or HEAD.
use super::server::HubState;
use crate::models::valid_hash;
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tokio::{
    fs::{self, File},
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
};
use uuid::Uuid;

pub(super) const MAX_PDF_BYTES: u64 = 1024 * 1024 * 1024;
struct TempUpload(PathBuf);
impl Drop for TempUpload {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub(super) async fn handle_upload(
    State(state): State<HubState>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let Some(dir) = state.files(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(hash) = headers
        .get("X-SHA256")
        .and_then(|v| v.to_str().ok())
        .filter(|s| valid_hash(s))
    else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let dest = dir.join(format!("{hash}.pdf"));
    if fs::try_exists(&dest).await.unwrap_or(false) {
        return StatusCode::OK.into_response();
    }
    let tmp = TempUpload(dir.join(format!("{}.part", Uuid::new_v4())));
    let Ok(mut file) = File::create_new(&tmp.0).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let mut hasher = Sha256::new();
    let mut bytes = 0u64;
    let mut prefix = Vec::new();
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let Ok(chunk) = chunk else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        bytes += chunk.len() as u64;
        if bytes > MAX_PDF_BYTES {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        }
        prefix.extend_from_slice(&chunk[..chunk.len().min(1024 - prefix.len())]);
        hasher.update(&chunk);
        if file.write_all(&chunk).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    if !prefix.windows(5).any(|s| s == b"%PDF-") || format!("{:x}", hasher.finalize()) != hash {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            "PDF 格式或 SHA-256 校验失败",
        )
            .into_response();
    }
    if file.flush().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    drop(file);
    if fs::rename(&tmp.0, &dest).await.is_err() && !fs::try_exists(dest).await.unwrap_or(false) {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    StatusCode::CREATED.into_response()
}

/// A single inclusive byte range. Support explicit, open-ended and suffix ranges.
fn range(value: &str, size: u64) -> Option<(u64, u64)> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if size == 0 {
        return None;
    }
    if start.is_empty() {
        let n = end.parse::<u64>().ok()?;
        return (n > 0).then_some((size.saturating_sub(n), size - 1));
    }
    let start = start.parse::<u64>().ok()?;
    let end = if end.is_empty() {
        size - 1
    } else {
        end.parse::<u64>().ok()?.min(size - 1)
    };
    (start <= end && start < size).then_some((start, end))
}

pub(super) async fn handle_download(
    State(state): State<HubState>,
    headers: HeaderMap,
    Path(hash): Path<String>,
) -> Response {
    let Some(dir) = state.files(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !valid_hash(&hash) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Ok(mut file) = File::open(dir.join(format!("{hash}.pdf"))).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let size = meta.len();
    if size == 0 {
        return StatusCode::NOT_FOUND.into_response();
    }
    let requested = headers.get(header::RANGE);
    let (start, end) = if let Some(value) = requested {
        let Some(pair) = value.to_str().ok().and_then(|s| range(s, size)) else {
            return (
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{size}"))],
            )
                .into_response();
        };
        pair
    } else {
        (0, size - 1)
    };
    if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let len = end - start + 1;
    let stream =
        futures_util::stream::try_unfold((file, len), |(mut file, remaining)| async move {
            if remaining == 0 {
                return Ok::<_, std::io::Error>(None);
            }
            let mut buf = vec![0; remaining.min(64 * 1024) as usize];
            file.read_exact(&mut buf).await?;
            let remaining = remaining - buf.len() as u64;
            Ok(Some((buf, (file, remaining))))
        });
    let mut response = Response::builder()
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, len);
    if requested.is_some() {
        response = response
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
    }
    response.body(Body::from_stream(stream)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn single_range_supports_resume_and_rejects_invalid_offsets() {
        assert_eq!(range("bytes=4-", 10), Some((4, 9)));
        assert_eq!(range("bytes=1-2", 10), Some((1, 2)));
        assert_eq!(range("bytes=-2", 10), Some((8, 9)));
        assert_eq!(range("bytes=10-", 10), None);
        assert_eq!(range("bytes=0-1,4-5", 10), None);
    }
}
