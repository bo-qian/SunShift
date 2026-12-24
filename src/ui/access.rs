use super::*;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};

pub(super) fn friendly_error(error: String, english: bool) -> String {
    let (zh, en) = match error.as_str() {
        msg if msg.contains("Rollback incomplete") => (
            "恢复未完成，请检查外观和计划任务",
            "Rollback incomplete. Check appearance and schedule.",
        ),
        "Busy" => (
            "设置正在使用中，请稍后重试",
            "Settings are busy. Try again shortly.",
        ),
        "Coincident times" => (
            "浅色和深色时间不能相同",
            "Choose different times for light and dark.",
        ),
        "Invalid settings" => (
            "设置无效，请检查时间和城市",
            "Invalid settings. Check times and city.",
        ),
        "Restore WinUI SunShift first" => (
            "请先在 WinUI 版 SunShift 中恢复原有外观",
            "Restore the original appearance in SunShift WinUI first.",
        ),
        msg if msg.starts_with("Another SunShift copy") => (
            "请先在另一个 SunShift 副本中恢复原有外观",
            "Restore the original appearance in the other copy first.",
        ),
        "Schedule verification failed" => (
            "未验证当前副本的计划任务，请检查是否由其他副本管理",
            "Schedule not verified. Check for another SunShift copy.",
        ),
        "Settings changed. Reopen SunShift." | "Settings were restored. Reopen SunShift." => (
            "设置已在其他位置更改，请重新打开 SunShift",
            "Settings changed elsewhere. Reopen SunShift.",
        ),
        "Invalid configuration" => (
            "配置文件损坏，请检查备份",
            "Invalid configuration. Check the backup.",
        ),
        msg if msg.starts_with("Newer SunShift configuration") => (
            "配置由新版 SunShift 保存，请升级后再试",
            "Update SunShift to read these settings.",
        ),
        msg if msg.starts_with("Corrupt configuration isolated") => (
            "损坏的配置已隔离，请检查设置后再应用",
            "Damaged settings isolated. Review before applying.",
        ),
        "Unsupported executable path" => (
            "路径不受支持，请将程序移至其他目录",
            "Unsupported path. Move SunShift to another folder.",
        ),
        "Unexpected task action" => (
            "计划任务与预期不符，请检查任务操作",
            "Unexpected task action. Check the schedule.",
        ),
        _ => return error,
    };
    if english { en } else { zh }.into()
}
fn inside(path: &Path, root: &Path) -> bool {
    let normalize = |p: &Path| {
        p.to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_lowercase()
    };
    !root.as_os_str().is_empty() && Path::new(&normalize(path)).starts_with(normalize(root))
}
unsafe fn volatile_install() -> bool {
    use windows::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
    };
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if inside(&exe, &std::env::temp_dir()) {
        return true;
    }
    let Ok(dir) = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) else {
        return false;
    };
    let path = dir.to_string();
    CoTaskMemFree(Some(dir.0.cast()));
    path.is_ok_and(|root| inside(&exe, Path::new(&root)))
}

pub(super) unsafe fn contrast_palette() -> Option<Palette> {
    let size = std::mem::size_of::<HIGHCONTRASTW>() as u32;
    let mut hc = HIGHCONTRASTW {
        cbSize: size,
        ..Default::default()
    };
    if SystemParametersInfoW(
        SPI_GETHIGHCONTRAST,
        size,
        Some((&raw mut hc).cast()),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    )
    .is_err()
        || !hc.dwFlags.contains(HCF_HIGHCONTRASTON)
    {
        return None;
    }
    let rgb = |index| GetSysColor(index).swap_bytes() >> 8;
    let fg = rgb(COLOR_WINDOWTEXT);
    let bg = rgb(COLOR_WINDOW);
    Some(Palette {
        contrast: true,
        fg,
        bg,
        dim: fg,
        card: bg,
        accent: rgb(COLOR_HIGHLIGHT),
        on_accent: rgb(COLOR_HIGHLIGHTTEXT),
        input: bg,
        line: fg,
        edge: fg,
        underline: fg,
        icon_hover: bg,
        separator: fg,
        thumb: rgb(COLOR_GRAYTEXT),
        notice: fg,
    })
}
#[derive(Default)]
pub(super) struct Motion {
    start: Option<Instant>,
    from: f32,
}
impl Motion {
    fn phase(&self) -> f32 {
        self.start
            .map_or(1., |t| (t.elapsed().as_secs_f32() / 0.135).min(1.))
    }
    pub(super) fn x(&self, on: bool) -> f32 {
        let end = if on { 534. } else { 514. };
        end + (self.from - end) * (1. - self.phase()).powi(3)
    }
    pub(super) unsafe fn toggle(&mut self, h: HWND, on: bool, contrast: bool) {
        let mut animations = 0i32;
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animations).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        if !contrast && animations != 0 && SetTimer(Some(h), 4, 16, None) != 0 {
            self.from = self.x(on);
            self.start = Some(Instant::now());
        }
    }
    pub(super) unsafe fn frame(&mut self, h: HWND) {
        if self
            .start
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(135))
        {
            self.start = None;
            let _ = KillTimer(Some(h), 4);
        }
    }
}

pub(super) unsafe fn work_area(h: HWND, x: i32, y: i32) -> RECT {
    let monitor = if x == CW_USEDEFAULT {
        MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
    } else {
        // A suggested window can straddle monitors. Its centre is a better anchor than the title corner.
        MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST)
    };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info).as_bool() {
        info.rcWork
    } else {
        let mut area = RECT::default();
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        area
    }
}
pub(super) fn fit(area: RECT, frame: (i32, i32), dpi: u32) -> f32 {
    let native = dpi as f32 / 96.;
    let w = area.right - area.left - frame.0 - 16;
    let h = area.bottom - area.top - frame.1 - 16;
    if w <= 0 || h <= 0 {
        return native;
    }
    native.min(w as f32 / 580.).min(h as f32 / 657.)
}

impl Ui {
    pub(super) unsafe fn confirm_install_path(&self, h: HWND) -> bool {
        if self.c.mode != 2
            || self.baseline.as_ref().is_some_and(|c| c.mode == 2)
            || !volatile_install()
        {
            return true;
        }
        let text = if en(self.lang) {
            w!(
                "SunShift is in a temporary or Downloads folder. Windows runs this file on schedule even after you close the window. Moving or removing it can prevent automatic switching.\n\nContinue from this folder? Choose No to move SunShift first."
            )
        } else {
            w!(
                "SunShift 位于临时目录或下载目录。关闭窗口后，Windows 会按计划运行此文件。移动或清理文件可能导致自动切换失效。\n\n仍要在当前位置启用吗？选择“否”可先将程序移至固定目录。"
            )
        };
        MessageBoxW(
            Some(h),
            text,
            w!("SunShift"),
            MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2,
        ) == IDYES
    }
    pub(super) unsafe fn can_close(&mut self, h: HWND) -> bool {
        if self.report.writing() {
            self.note = self
                .tr(
                    "操作进行中，请稍后再关闭",
                    "Please wait for the current operation",
                )
                .into();
            return false;
        }
        if !self.dirty && !self.typing {
            return true;
        }
        let text = if en(self.lang) {
            w!("Discard unapplied changes and close SunShift?\n\nNo keeps this window open.")
        } else {
            w!("是否舍弃尚未应用的更改并关闭 SunShift？\n\n选择“否”可继续编辑。")
        };
        MessageBoxW(
            Some(h),
            text,
            w!("SunShift"),
            MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2,
        ) == IDYES
    }
    pub(super) fn color_for_hero(&self) -> u32 {
        if self.palette.contrast {
            self.palette.fg
        } else {
            0xffffff
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volatile_paths_use_directory_boundaries() {
        assert!(inside(
            Path::new(r"\\?\D:\Temp\extract\SunShift.exe"),
            Path::new(r"d:\temp")
        ));
        assert!(!inside(
            Path::new(r"D:\Temporary\SunShift.exe"),
            Path::new(r"D:\Temp")
        ));
    }
    #[test]
    fn localized_failures_keep_rollback_priority() {
        assert!(
            friendly_error(
                "Busy. Rollback incomplete. Check settings and task.".into(),
                false
            )
            .contains("恢复未完成")
        );
        assert!(friendly_error("Schedule verification failed".into(), true).contains("another"));
    }
    #[test]
    fn small_and_negative_origin_displays() {
        let area = RECT {
            left: -1366,
            right: 0,
            top: 0,
            bottom: 728,
        };
        assert_eq!(fit(area, (16, 40), 96), 1.);
        for dpi in [120, 144, 168, 192, 288] {
            let s = fit(area, (36, 88), dpi);
            assert!(s > 0. && s * 657. + 88. <= 728.);
        }
    }
}
