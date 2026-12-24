use crate::{platform::Res, support};
use std::ffi::c_void;
use windows::{
    Win32::Networking::WinHttp::*,
    core::{PCWSTR, w},
};
struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> windows::core::Result<Self> {
        if p.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
fn latest(repo: &str) -> windows::core::Result<Vec<u8>> {
    let path: Vec<_> = format!("/repos/{repo}/releases/latest\0")
        .encode_utf16()
        .collect();
    unsafe {
        let s = Handle::new(WinHttpOpen(
            w!("SunShift"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        ))?;
        WinHttpSetTimeouts(s.0, 4000, 4000, 4000, 5000)?;
        let c = Handle::new(WinHttpConnect(s.0, w!("api.github.com"), 443, 0))?;
        let r = Handle::new(WinHttpOpenRequest(
            c.0,
            w!("GET"),
            PCWSTR(path.as_ptr()),
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSetOption(
            Some(r.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&WINHTTP_DISABLE_REDIRECTS.to_ne_bytes()),
        )?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let mut code = 0u32;
        WinHttpQueryHeaders(
            r.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some((&raw mut code).cast()),
            &mut 4,
            std::ptr::null_mut(),
        )?;
        let mut data = Vec::new();
        if code != 200 {
            return Ok(data);
        }
        let mut buf = [0u8; 8192];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n)?;
            if n == 0 {
                return Ok(data);
            }
            data.extend_from_slice(&buf[..n as usize]);
            if data.len() > 524288 {
                return Ok(Vec::new());
            }
        }
    }
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.');
    let mut v = [0; 3];
    for n in &mut v {
        let t = parts.next()?;
        if (t.len() > 1 && t.starts_with('0')) || !t.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = t.parse().ok()?;
    }
    parts.next().is_none().then_some(v)
}
fn newer(tag: &str, current: &str) -> Option<bool> {
    let (here, rc) = current
        .split_once('-')
        .map_or((current, false), |(v, _)| (v, true));
    let a = version(tag)?;
    let b = version(here)?;
    Some(a > b || (rc && a == b))
}
pub fn check(en: bool) -> Res<String> {
    let Some(repo) =
        option_env!("SUNSHIFT_REPOSITORY").filter(|r| support::github(r, "repo").is_some())
    else {
        return Err(if en {
            "No repository linked in this build."
        } else {
            "本地构建尚未关联公开仓库"
        }
        .into());
    };
    interpret(&latest(repo).unwrap_or_default(), en)
}
fn interpret(bytes: &[u8], en: bool) -> Res<String> {
    let result = serde_json::from_slice::<serde_json::Value>(bytes).ok();
    let tag = result
        .as_ref()
        .filter(|v| v["draft"] == false && v["prerelease"] == false)
        .and_then(|v| v["tag_name"].as_str())
        .unwrap_or("");
    match newer(tag, env!("CARGO_PKG_VERSION")) {
        Some(true) => Ok(tag.to_owned()),
        Some(false) => Ok(String::new()),
        None => Err(if en {
            "No stable release found or GitHub unavailable."
        } else {
            "未找到正式版或暂时无法连接 GitHub"
        }
        .into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_release_payloads() {
        for body in [
            r#"{"draft":true,"prerelease":false,"tag_name":"v9.0.0"}"#,
            r#"{"draft":false,"prerelease":true,"tag_name":"v9.0.0"}"#,
            r#"{"message":"Not Found"}"#,
            "",
        ] {
            assert!(interpret(body.as_bytes(), false).is_err());
        }
        assert_eq!(
            interpret(
                br#"{"draft":false,"prerelease":false,"tag_name":"v99.0.0"}"#,
                true
            )
            .unwrap(),
            "v99.0.0"
        );
        assert!(
            interpret(
                br#"{"draft":false,"prerelease":false,"tag_name":"v0.0.1"}"#,
                true
            )
            .unwrap()
            .is_empty()
        );
    }
    #[test]
    fn compares_stable_releases() {
        assert_eq!(newer("vv1.0.1", "1.0.0"), None);
        assert_eq!(newer("v01.0.1", "1.0.0"), None);
        assert_eq!(newer("v1.0.0", "1.0.0-rc.1"), Some(true));
        assert_eq!(newer("v1.0.0", "1.0.0"), Some(false));
        assert_eq!(newer("v1.10.0", "1.9.0"), Some(true));
        assert_eq!(newer("v1.0.1-beta", "1.0.0"), None);
        assert_eq!(newer("https://example.org", "1.0.0"), None);
    }
}
