use super::*;
use crate::support;
use std::sync::mpsc::TryRecvError;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

#[derive(Default)]
pub(super) struct Report {
    lines: Vec<String>,
    top: usize,
    available: bool,
    pending: Option<Receiver<Res<String>>>,
    job: u16,
}
const VISIBLE: usize = 9;

impl Report {
    pub(super) fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub(super) fn writing(&self) -> bool {
        self.busy() && matches!(self.job, 61 | 62)
    }
    pub(super) fn scroll(&mut self, step: i32) {
        self.top = self
            .top
            .saturating_add_signed(step as isize)
            .min(self.lines.len().saturating_sub(VISIBLE));
    }
}

// Keep support calls off the paint path. Sync may wait for an OS location fix.
fn collect(job: u16, english: bool) -> Res<String> {
    if job == 65 {
        return crate::update::check(english);
    }
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
    let result = match job {
        61 => sync(),
        62 => support::repair(),
        _ => Ok(()),
    }
    .and_then(|()| {
        // The installer can safely skip a repair owned by another copy.
        // The interactive UI must not report such a skip as success.
        if matches!(job, 61 | 62) && !healthy() {
            return Err("Schedule verification failed".into());
        }
        Ok(support::diagnostics(english))
    });
    unsafe { RoUninitialize() };
    result
}
impl Ui {
    pub(super) fn begin_report(&mut self, job: u16) {
        if self.report.busy() {
            return;
        }
        let (tx, rx) = channel();
        let english = en(self.lang);
        self.report.job = job;
        self.report.pending = Some(rx);
        self.note.clear();
        std::thread::spawn(move || {
            let _ = tx.send(collect(job, english));
        });
    }
    pub(super) fn poll_report(&mut self) -> bool {
        let Some(rx) = &self.report.pending else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(self
                .tr(
                    "运行状态读取失败，请重试",
                    "Failed to load status. Try again.",
                )
                .into()),
        };
        self.report.pending = None;
        if self.page != 3 {
            return false;
        }
        if self.report.job == 65 {
            self.note = match result {
                Ok(tag) if tag.is_empty() => self
                    .tr("没有更新的正式版", "No newer stable release")
                    .into(),
                Ok(tag) => {
                    self.report.available = true;
                    format!(
                        "{} {tag}  {}",
                        self.tr("发现新版", "Update available"),
                        self.tr(
                            "点击“查看新版”打开发布页",
                            "Select View release to open GitHub"
                        )
                    )
                }
                Err(e) => e,
            };
            return true;
        }
        match result {
            Ok(lines) => {
                self.report.lines = lines.lines().map(String::from).collect();
                self.report.top = 0;
                if self.report.job != 60 {
                    self.refresh_saved();
                    self.note = if self.report.job == 61 && self.c.fallback {
                        self.tr(
                            "已同步，暂用上次的位置",
                            "Synced with the last known location",
                        )
                    } else if self.report.job == 61 {
                        self.tr("已按保存的设置同步", "Synced saved settings")
                    } else {
                        self.tr("已修复计划任务", "Schedule repaired")
                    }
                    .into();
                }
            }
            Err(e) => {
                if matches!(self.report.job, 61 | 62) {
                    self.refresh_saved();
                }
                self.note = access::friendly_error(e, en(self.lang));
            }
        }
        true
    }
    pub(super) fn report_action(&mut self, h: HWND, id: u16) {
        if self.report.writing() {
            return;
        }
        let english = en(self.lang);
        let result = match id {
            65 if !self.report.available => {
                self.begin_report(id);
                return;
            }
            60..=62 => {
                self.begin_report(id);
                return;
            }
            63 => support::copy_diagnostics(h, english),
            64..=66 => support::visit(["repo", "releases", "issues"][(id - 64) as usize], english),
            _ => return,
        };
        self.note = match result {
            Ok(()) if id == 63 => self
                .tr(
                    "已复制脱敏诊断信息",
                    "Copied diagnostics without personal data",
                )
                .into(),
            Ok(()) => String::new(),
            Err(e) => e,
        };
    }
    fn report_button(&mut self, id: u16, r: Box4, label: &str, enabled: bool) {
        let p = self.palette;
        if enabled {
            self.surface(id, r);
            self.hits.push((r, id));
        } else {
            self.cv.tint(r, 4., p.fg, 0.04);
        }
        self.cv
            .text(r, label, 14, false, if enabled { p.fg } else { p.thumb }, 1);
    }
    pub(super) fn about(&mut self) {
        let p = self.palette;
        let ready = !self.report.busy();
        let managed = self.baseline.as_ref().is_some_and(|c| c.mode == 2);
        let writable = ready && !self.dirty && managed;
        if !self.report.writing() {
            self.hot_row(9, [20., 18., 36., 36.]);
        }
        self.cv.icon([20., 18., 36., 36.], "\u{e72b}", 16, p.fg);
        self.cv.text(
            [68., 14., 339., 42.],
            self.tr("关于与诊断", "About & diagnostics"),
            22,
            true,
            p.fg,
            0,
        );
        self.cv.text(
            [414., 17., 144., 36.],
            concat!("v", env!("CARGO_PKG_VERSION")),
            14,
            false,
            p.dim,
            2,
        );
        self.tile(68., 352.);
        self.cv.text(
            [38., 81., 350., 35.],
            self.tr("运行状态", "Status"),
            16,
            true,
            p.fg,
            0,
        );
        self.report_button(
            60,
            [425., 83., 117., 30.],
            self.tr("刷新  F5", "Refresh  F5"),
            ready,
        );
        self.cv.tint([36., 122., 508., 1.], 0., p.fg, 0.1);
        for (i, line) in self
            .report
            .lines
            .iter()
            .skip(self.report.top)
            .take(VISIBLE)
            .enumerate()
        {
            self.cv.text(
                [38., 127. + 24. * i as f32, 496., 24.],
                line,
                13,
                false,
                p.fg,
                0,
            );
        }
        if self.report.lines.len() > VISIBLE {
            let row = 216. / self.report.lines.len() as f32;
            self.cv.fill(
                [
                    547.,
                    127. + row * self.report.top as f32,
                    3.,
                    row * VISIBLE as f32,
                ],
                1.5,
                p.thumb,
            );
        }
        self.report_button(
            61,
            [38., 366., 160., 34.],
            self.tr("立即同步", "Sync now"),
            writable,
        );
        self.report_button(
            62,
            [210., 366., 160., 34.],
            self.tr("修复计划", "Repair schedule"),
            writable,
        );
        self.report_button(
            63,
            [382., 366., 160., 34.],
            self.tr("复制诊断信息", "Copy diagnostics"),
            ready,
        );
        self.cv.text(
            [21., 426., 531., 28.],
            self.tr("SunShift 资源", "SunShift resources"),
            14,
            true,
            p.fg,
            0,
        );
        for (i, label) in [
            self.tr("源码仓库", "Source code"),
            if self.report.available {
                self.tr("查看新版", "View release")
            } else {
                self.tr("检查更新", "Check for updates")
            },
            self.tr("反馈问题", "Report an issue"),
        ]
        .iter()
        .enumerate()
        {
            let x = 20. + 183. * i as f32;
            self.report_button(
                64 + i as u16,
                [x, 460., 174., 36.],
                label,
                !self.report.writing(),
            );
            self.cv
                .icon([x + 145., 460., 26., 36.], "\u{e8a7}", 12, p.dim);
        }
        self.cv.text(
            [21., 507., 539., 24.],
            self.tr(
                "位置仅用于本地匹配城市与计算日出日落，复制诊断时不含坐标。",
                "City matching runs locally. Copied diagnostics exclude coordinates.",
            ),
            12,
            false,
            p.dim,
            0,
        );
        self.cv.text(
            [21., 531., 539., 24.],
            "© Bo Qian  ·  MIT     /     City data © GeoNames  ·  CC BY 4.0",
            12,
            false,
            p.dim,
            0,
        );
        let state = if !ready {
            match self.report.job {
                61 => self.tr("正在同步…", "Syncing…"),
                65 => self.tr("正在检查更新…", "Checking for updates…"),
                62 => self.tr("正在修复…", "Repairing…"),
                _ => self.tr("正在读取状态…", "Loading status…"),
            }
        } else if !self.note.is_empty() {
            &self.note
        } else if self.dirty {
            self.tr(
                "请先应用更改。上方状态仅反映已保存的设置。",
                "Apply changes first. Status reflects saved settings.",
            )
        } else if !managed {
            self.tr(
                "启用自动模式后可同步或修复计划。",
                "Enable automatic mode to sync or repair the schedule.",
            )
        } else {
            self.tr(
                "同步会按已保存的计划立即调整外观。",
                "Sync applies your saved schedule now.",
            )
        };
        self.cv.tint([20., 572., 540., 58.], 8., p.accent, 0.075);
        self.cv
            .text([35., 578., 510., 46.], state, 13, false, p.fg, 0);
        self.focus_ring();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_scroll_stays_in_bounds() {
        let mut r = Report::default();
        r.scroll(1);
        assert_eq!(r.top, 0);
        r.lines = vec![String::new(); VISIBLE + 3];
        r.scroll(100);
        assert_eq!(r.top, 3);
        r.scroll(-50);
        assert_eq!(r.top, 0);
    }
}
