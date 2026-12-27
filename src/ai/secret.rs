//! Optional Windows-local key persistence. The key is bound to the configured
//! endpoint via DPAPI entropy, so changing the endpoint cannot silently transfer it.
#[cfg(windows)]
fn transform(bytes: &[u8], endpoint: &str, protect: bool) -> Result<Vec<u8>, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    if bytes.is_empty() || bytes.len() > 65536 || endpoint.len() > 8192 {
        return Err("密钥内容或地址无效。".into());
    }
    let blob = |data: &[u8]| CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    };
    let input = blob(bytes);
    let entropy = blob(endpoint.as_bytes());
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: input slices are alive for the duration of these calls. DPAPI
    // allocates the successful output, which is copied then freed by LocalFree.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                null(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return Err("Windows 无法存取此密钥，请重新输入或关闭记住密钥。".into());
        }
        let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(data)
    }
}

#[cfg(not(windows))]
fn transform(_bytes: &[u8], _endpoint: &str, _protect: bool) -> Result<Vec<u8>, String> {
    Err("当前平台仅支持本次会话使用 API Key。".into())
}

pub(crate) fn protect(key: &str, endpoint: &str) -> Result<String, String> {
    let bytes = transform(key.as_bytes(), endpoint, true)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
pub(crate) fn reveal(value: &str, endpoint: &str) -> Result<String, String> {
    if !value.is_ascii() || value.len() % 2 != 0 || value.len() > 131072 {
        return Err("密钥存储记录无效。".into());
    }
    let bytes = (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    String::from_utf8(transform(&bytes, endpoint, false)?).map_err(|e| e.to_string())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn protected_key_is_endpoint_bound() {
        let protected = protect("test-secret", "http://localhost:1234/v1").unwrap();
        assert!(!protected.contains("test-secret"));
        assert_eq!(
            reveal(&protected, "http://localhost:1234/v1").unwrap(),
            "test-secret"
        );
        assert!(reveal(&protected, "http://localhost:9999/v1").is_err());
    }
}
