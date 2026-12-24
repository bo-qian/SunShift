//! Read-only support information. Never export raw task XML, errors or saved configuration.
use crate::{
    core::{Config, plan},
    platform::{self, Res},
};
use chrono::{DateTime, Local, Utc};
use windows::{
    Win32::{
        Foundation::*,
        System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT},
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{PCWSTR, w},
};

fn choice<'a>(en: bool, zh: &'a str, english: &'a str) -> &'a str {
    if en { english } else { zh }
}
fn timestamp(ts: Option<i64>) -> String {
    ts.and_then(|t| DateTime::<Utc>::from_timestamp(t, 0))
        .map_or_else(
            || "—".to_owned(),
            |t| {
                t.with_timezone(&Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
            },
        )
}
struct Snapshot<'a> {
    cfg: Option<&'a Config>,
    unreadable: bool,
    colors: [u32; 2],
    task: bool,
    healthy: bool,
    last: Option<i64>,
    result: Option<i32>,
}
fn render(en: bool, s: Snapshot<'_>) -> String {
    let cfg = s.cfg;
    let tr = |z, e| choice(en, z, e);
    let appearance = |n| {
        if n == 1 {
            tr("浅色", "Light")
        } else {
            tr("深色", "Dark")
        }
    };
    let mode = match cfg {
        _ if s.unreadable => tr("配置不可用", "Configuration unavailable"),
        None => tr("仅预览", "Preview only"),
        Some(c) if c.mode == 2 && c.fixed => tr("自定义时间", "Custom times"),
        Some(c) if c.mode == 2 => tr("日出与日落", "Sunrise and sunset"),
        Some(c) => appearance(u32::from(c.mode == 0)),
    };
    let auto = cfg.is_some_and(|c| c.mode == 2);
    let status = match (s.task, auto, s.healthy) {
        (false, false, _) => tr("未启用", "Off"),
        (true, true, true) => tr("正常", "Ready"),
        (false, true, _) => tr("缺失", "Missing"),
        _ => tr("需检查", "Check required"),
    };
    let next = cfg.filter(|_| auto).and_then(|c| {
        plan(c, Utc::now())
            .future
            .first()
            .map(|(t, _)| t.timestamp())
    });
    let location = match cfg {
        Some(c) if c.locate && c.mode == 2 && !c.fixed => {
            if c.fallback {
                tr("暂用上次位置", "Using previous city")
            } else {
                tr("已启用", "Enabled")
            }
        }
        _ => tr("未使用", "Off"),
    };
    let result = match (s.last, s.result) {
        (Some(_), Some(n)) => format!("  (0x{:08X})", n as u32),
        _ => String::new(),
    };
    [
        format!(
            "SunShift {}  ·  Windows {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH
        ),
        format!(
            "{}  {}     {}  {}",
            tr("系统", "Shell"),
            appearance(s.colors[0]),
            tr("应用", "Apps"),
            appearance(s.colors[1])
        ),
        format!("{}  {mode}", tr("已保存模式", "Saved mode")),
        format!("{}  {status}", tr("计划任务", "Scheduled task")),
        format!(
            "{}  {}{result}",
            tr("上次执行", "Last run"),
            timestamp(s.last)
        ),
        format!(
            "{}  {}",
            tr("预计切换（本机）", "Expected (local)"),
            timestamp(next)
        ),
        format!(
            "{}  {}",
            tr("上次切换", "Last change"),
            timestamp(cfg.map(|c| c.switched).filter(|&t| t > 0))
        ),
        format!("{}  {location}", tr("自动定位", "Auto location")),
    ]
    .join("\n")
}

pub fn diagnostics(en: bool) -> String {
    let cfg = platform::read();
    let (task, last, result) = platform::task_info();
    render(
        en,
        Snapshot {
            cfg: cfg.as_ref().ok().and_then(|v| v.as_ref()),
            unreadable: cfg.is_err(),
            colors: platform::themes(),
            task,
            healthy: task && platform::healthy(),
            last,
            result,
        },
    )
}
pub fn repair() -> Res<()> {
    platform::repair()
}

pub fn copy_diagnostics(h: HWND, en: bool) -> Res<()> {
    let data: Vec<u16> = diagnostics(en)
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain([0])
        .collect();
    unsafe { copy_text(h, &data) }.map_err(|_| {
        choice(
            en,
            "无法复制，请稍后重试",
            "Clipboard unavailable. Try again.",
        )
        .into()
    })
}
unsafe fn copy_text(h: HWND, data: &[u16]) -> windows::core::Result<()> {
    let mem = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data))?;
    let ptr = GlobalLock(mem).cast::<u16>();
    if ptr.is_null() {
        let err = windows::core::Error::from_thread();
        let _ = GlobalFree(Some(mem));
        return Err(err);
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
    let _ = GlobalUnlock(mem);
    let transfer = OpenClipboard(Some(h)).and_then(|_| {
        let result = EmptyClipboard().and_then(|_| {
            SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(mem.0))).map(|_| ())
        });
        let _ = CloseClipboard();
        result
    });
    // Only a successful SetClipboardData transfers ownership to Windows.
    if transfer.is_err() {
        let _ = GlobalFree(Some(mem));
    }
    transfer
}
pub(crate) fn github(repo: &str, page: &str) -> Option<String> {
    let (account, project) = repo.split_once('/')?;
    if !project.eq_ignore_ascii_case("SunShift")
        || account.is_empty()
        || account.len() > 39
        || !account
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return None;
    }
    let suffix = match page {
        "repo" => "",
        "issues" => "/issues",
        "releases" => "/releases",
        _ => return None,
    };
    Some(format!("https://github.com/{repo}{suffix}"))
}
pub fn visit(page: &str, en: bool) -> Res<()> {
    let Some(url) = option_env!("SUNSHIFT_REPOSITORY").and_then(|repo| github(repo, page)) else {
        return Err(choice(
            en,
            "本地构建尚未关联公开仓库",
            "No public repository linked in this build.",
        )
        .into());
    };
    let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let code = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if code.0 as isize <= 32 {
        return Err(choice(en, "无法打开浏览器", "Could not open browser").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostics_exclude_sensitive_fields() {
        let cfg = Config {
            name: "Sensitive city".into(),
            english: "Never copied".into(),
            ..Config::default()
        };
        for e in [true, false] {
            let report = render(
                e,
                Snapshot {
                    cfg: Some(&cfg),
                    unreadable: false,
                    colors: [0, 1],
                    task: true,
                    healthy: true,
                    last: Some(1750000000),
                    result: Some(0),
                },
            );
            assert!(report.lines().count() <= 9);
            for secret in [
                &cfg.name,
                &cfg.english,
                &cfg.zone,
                &cfg.lat.to_string(),
                &cfg.lon.to_string(),
            ] {
                assert!(!report.contains(secret.as_str()))
            }
        }
    }
    #[test]
    fn links_require_explicit_repository() {
        for bad in [
            "",
            "a/b/c",
            "a@example.com/SunShift",
            "evil\\host/SunShift",
            "/SunShift",
            "x/y",
        ] {
            assert!(github(bad, "repo").is_none())
        }
        assert!(github("test/SunShift", "../").is_none());
        assert_eq!(
            github("test/SunShift", "releases").unwrap(),
            "https://github.com/test/SunShift/releases"
        );
    }
}
