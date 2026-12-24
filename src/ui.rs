mod about;
mod access;
mod controls;
mod material;
use crate::{
    core::{Config, Place, plan, search},
    paint::{Box4, Canvas},
    platform::*,
};
use chrono::Utc;
use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, channel},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};
#[derive(Clone, Copy, PartialEq)]
struct Palette {
    contrast: bool,
    fg: u32,
    dim: u32,
    accent: u32,
    card: u32,
    bg: u32,
    input: u32,
    line: u32,
    edge: u32,
    underline: u32,
    icon_hover: u32,
    separator: u32,
    thumb: u32,
    notice: u32,
    on_accent: u32,
}
const DARK: Palette = Palette {
    contrast: false,
    fg: 0xf8f8f8,
    dim: 0xc4c4c4,
    accent: 0x75ceff,
    card: 0x2b2b2b,
    bg: 0x202020,
    input: 0x101520,
    line: 0x343434,
    edge: 0x494949,
    underline: 0x808896,
    icon_hover: 0x384354,
    separator: 0x455060,
    thumb: 0x8892a3,
    notice: 0xffc78e,
    on_accent: 0x171d29,
};
const LIGHT: Palette = Palette {
    contrast: false,
    fg: 0x1b1b1b,
    dim: 0x525a64,
    accent: 0x0067c0,
    card: 0xffffff,
    bg: 0xf3f3f3,
    input: 0xffffff,
    line: 0xe4e4e4,
    edge: 0xd4d4d4,
    underline: 0x686e76,
    icon_hover: 0xe7ebef,
    separator: 0xc8ced6,
    thumb: 0x757d86,
    notice: 0x844800,
    on_accent: 0xffffff,
};
fn current_palette() -> Palette {
    if let Some(p) = unsafe { access::contrast_palette() } {
        return p;
    }
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    let light = themes()[1] == 1;
    let mut p = if light { LIGHT } else { DARK };
    if let Ok(c) = UISettings::new().and_then(|ui| {
        ui.GetColorValue(if light {
            UIColorType::AccentDark1
        } else {
            UIColorType::AccentLight2
        })
    }) {
        p.accent = u32::from_be_bytes([0, c.R, c.G, c.B]);
    }
    p
}
fn gdi_color(rgb: u32) -> COLORREF {
    COLORREF(rgb.swap_bytes() >> 8)
}
const REFRESH_THEME: u32 = WM_APP + 7;
unsafe fn backdrop(h: HWND, p: Palette, kind: DWM_SYSTEMBACKDROP_TYPE) -> bool {
    use windows::Win32::UI::Controls::MARGINS;
    if p.contrast {
        let _ = DwmSetWindowAttribute(
            h,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &DWMSBT_NONE as *const _ as _,
            4,
        );
        let _ = DwmExtendFrameIntoClientArea(h, &MARGINS::default());
        return false;
    }
    let dark = i32::from(p.bg == DARK.bg);
    let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const _ as _, 4).is_ok()
        && DwmExtendFrameIntoClientArea(h, &margins).is_ok()
}
unsafe fn title_theme(h: HWND, p: Palette) -> bool {
    let ok = backdrop(h, p, DWMSBT_MAINWINDOW);
    let value = gdi_color(p.fg);
    let _ = DwmSetWindowAttribute(h, DWMWA_TEXT_COLOR, &value as *const _ as _, 4);
    ok
}
const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);

const ROWS: usize = 9;
const ROW: f32 = 52.;
const TOP: f32 = 162.;
const TRACK: f32 = ROWS as f32 * ROW;

use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
thread_local! {static COMPOSING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
// Leave character input, selection, clipboard and IME composition with the native edit.
unsafe extern "system" fn edit_proc(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    parent: usize,
) -> LRESULT {
    if m == WM_IME_STARTCOMPOSITION {
        COMPOSING.set(true)
    }
    if matches!(m, WM_IME_ENDCOMPOSITION | WM_KILLFOCUS) {
        COMPOSING.set(false)
    }
    let res = DefSubclassProc(h, m, w, l);
    if matches!(
        m,
        WM_SETFOCUS | WM_KILLFOCUS | WM_IME_ENDCOMPOSITION | WM_IME_STARTCOMPOSITION
    ) {
        let _ = InvalidateRect(Some(HWND(parent as _)), None, false);
        let _ = InvalidateRect(Some(h), None, false);
    }
    if matches!(m, WM_PAINT | WM_PRINTCLIENT) && GetWindowTextLengthW(h) == 0 && !COMPOSING.get() {
        let hint = UI.with(|s| {
            s.try_borrow().ok()?.as_ref().map(|u| {
                (
                    u.tr("搜索城市名称、拼音或英文", "Search by city name or pinyin"),
                    u.palette.dim,
                )
            })
        });
        if let Some((text, dim)) = hint {
            let dc = if m == WM_PAINT {
                GetDC(Some(h))
            } else {
                HDC(w.0 as _)
            };
            let save = SaveDC(dc);
            let font = SendMessageW(h, WM_GETFONT, None, None);
            let _ = SelectObject(dc, HGDIOBJ(font.0 as _));
            let _ = SetTextColor(dc, gdi_color(dim));
            let _ = SetBkMode(dc, TRANSPARENT);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            r.left = (SendMessageW(h, 0xd4, None, None).0 & 65535) as i32;
            DrawTextW(
                dc,
                &mut text.encode_utf16().collect::<Vec<_>>(),
                &mut r,
                DT_SINGLELINE | DT_NOPREFIX,
            );
            let _ = RestoreDC(dc, save);
            if m == WM_PAINT {
                ReleaseDC(Some(h), dc);
            }
        }
    }
    res
}
struct Ui {
    report: about::Report,
    motion: access::Motion,
    mica: bool,
    glass: Option<HWND>,
    baseline: Option<Config>,
    keyboard: bool,
    popup: u16,
    draft: i32,
    column: usize,
    digits: String,
    typing: bool,
    palette: Palette,
    wheel: i32,
    drag: f32,
    cv: Canvas,
    c: Config,
    lang: u8,
    page: u16,
    scale: f32,
    edit: HWND,
    font: HFONT,
    scheduled: Option<bool>,
    pressed: u16,
    query: String,
    results: Vec<Place>,
    offset: usize,
    rx: Option<Receiver<Option<Config>>>,
    note: String,
    saved: bool,
    dirty: bool,
    hits: Vec<(Box4, u16)>,
    hot: u16,
    focus: u16,
    minute: i64,
}
thread_local! {static UI:RefCell<Option<Ui>>=const{RefCell::new(None)};}
impl Ui {
    fn refresh_saved(&mut self) {
        if !self.dirty
            && let Ok(cfg) = read()
        {
            self.saved = cfg.is_some();
            self.baseline = cfg.clone();
            self.c = cfg.unwrap_or_default();
            self.scheduled = (self.saved && self.c.mode == 2).then(healthy);
        }
    }
    unsafe fn update_theme(&mut self, h: HWND) {
        let palette = current_palette();
        self.palette = palette;
        self.mica = title_theme(h, palette);
        if let Some(g) = self.glass
            && (!self.mica || !backdrop(g, palette, DWMSBT_TRANSIENTWINDOW))
        {
            self.glass = None;
            let _ = DestroyWindow(g);
        }
        if self.mica
            && self.glass.is_none()
            && let Ok(instance) = GetModuleHandleW(None)
        {
            self.glass = material::create_flyout(h, instance.into(), palette);
        }
        let _ = InvalidateRect(Some(h), None, false);
        let _ = InvalidateRect(Some(self.edit), None, true);
    }
    fn tr<'a>(&self, zh: &'a str, eng: &'a str) -> &'a str {
        if en(self.lang) { eng } else { zh }
    }
    fn main_page(&mut self) {
        let c = self.c.clone();
        let now = Utc::now();
        let p = plan(&c, now);
        let v = &self.cv;
        let mut city = c.clone();
        city.fixed = false;
        if self.palette.contrast {
            v.border([20., 18., 540., 181.], 8., self.palette.fg, 1.);
            v.text(
                [38., 72., 505., 68.],
                if p.night {
                    self.tr("夜间", "Night")
                } else {
                    self.tr("白天", "Day")
                },
                18,
                true,
                self.palette.fg,
                1,
            )
        } else {
            v.sky(p.night, p.pct);
        }
        v.text(
            [39., 27., 380., 32.],
            c.title(en(self.lang)),
            22,
            true,
            self.color_for_hero(),
            0,
        );
        v.text(
            [423., 27., 117., 32.],
            &city.time(now, "%H:%M"),
            22,
            true,
            self.color_for_hero(),
            2,
        );
        let sunrise = (self.tr("日出", "Sunrise"), p.rise);
        let sunset = (self.tr("日落", "Sunset"), p.set);
        let endpoints = if p.night {
            [sunset, sunrise]
        } else {
            [sunrise, sunset]
        };
        for (i, (name, t)) in endpoints.into_iter().enumerate() {
            let tm = t.map_or("--:--".into(), |t| city.time(t, "%H:%M"));
            v.text(
                [39. + i as f32 * 300., 161., 202., 30.],
                &format!("{name}  {tm}"),
                15,
                true,
                self.color_for_hero(),
                i as u8 * 2,
            );
        }
        v.text(
            [21., 212., 105., 32.],
            self.tr("外观", "Appearance"),
            16,
            true,
            self.palette.fg,
            0,
        );
        let (at, l) = p.future[0];
        let next = if c.mode == 2 {
            format!(
                "{}  {}  →  {}",
                if self.saved && !self.dirty {
                    self.tr("下次切换", "Next")
                } else {
                    self.tr("预计切换", "Preview")
                },
                c.time(at, "%m/%d  %H:%M"),
                if l {
                    self.tr("浅色", "Light")
                } else {
                    self.tr("深色", "Dark")
                }
            )
        } else {
            self.tr("保持所选外观", "Keep selected appearance").into()
        };
        v.text(
            [134., 212., 425., 32.],
            &next,
            14,
            false,
            self.palette.dim,
            2,
        );
        self.choices();
    }
    fn refresh(&mut self) {
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(self.edit, &mut buf) };
        let query = String::from_utf16_lossy(&buf[..n as usize]);
        if self.query != query {
            self.query = query;
            self.results = search(&self.query);
            self.offset = 0;
            self.focus = 0;
            self.hot = 0;
            self.wheel = 0;
            self.hits.clear();
        }
    }
    fn limit(&self) -> usize {
        self.results.len().saturating_sub(ROWS)
    }
    fn bar(&self) -> (f32, f32) {
        let height = (TRACK * ROWS as f32 / self.results.len().max(ROWS) as f32).max(34.);
        (
            TOP + (TRACK - height) * self.offset as f32 / self.limit().max(1) as f32,
            height,
        )
    }
    fn slide(&mut self, y: f32) {
        let (_, height) = self.bar();
        if self.limit() > 0 {
            self.offset = (((y - self.drag - TOP) / (TRACK - height)).clamp(0., 1.)
                * self.limit() as f32)
                .round() as usize;
            self.focus = 0;
            self.hot = 23;
        }
    }
    fn navigate(&mut self, key: usize) {
        if self.results.is_empty() {
            return;
        }
        let end = self.results.len() - 1;
        let idx = self.focus.checked_sub(100).map(usize::from);
        let pos = match key {
            38 => idx.map_or(self.offset, |v| v.saturating_sub(1)),
            40 => idx.map_or(self.offset, |v| v + 1),
            33 => idx.unwrap_or(self.offset).saturating_sub(ROWS),
            34 => idx.unwrap_or(self.offset) + ROWS,
            36 => 0,
            35 => end,
            _ => return,
        }
        .min(end);
        self.offset = self.offset.clamp((pos + 1).saturating_sub(ROWS), pos);
        self.focus = 100 + pos as u16;
        self.hot = 0;
    }
    fn cities(&mut self) {
        let v = &self.cv;
        let english = en(self.lang);
        let active = unsafe { GetFocus() == self.edit };
        let back = [20., 18., 36., 36.];
        self.hits.push((back, 9));
        if self.hot == 9 || self.focus == 9 {
            v.tint(back, 5., self.palette.fg, 0.06)
        }
        v.line(30., 36., 46., 36., 1.6, self.palette.fg);
        v.line(30., 36., 37., 29., 1.6, self.palette.fg);
        v.line(30., 36., 37., 43., 1.6, self.palette.fg);
        v.text(
            [68., 14., 470., 42.],
            self.tr("选择城市", "Choose a city"),
            22,
            true,
            self.palette.fg,
            0,
        );
        let field = [20., 69., 540., 38.];
        v.fill(
            field,
            4.,
            if active {
                self.palette.input
            } else {
                self.palette.card
            },
        );
        v.border(field, 4., self.palette.edge, 1.);
        v.line(
            24.,
            106.,
            556.,
            106.,
            if active { 2. } else { 1. },
            if active {
                self.palette.accent
            } else {
                self.palette.underline
            },
        );
        if !self.query.is_empty() {
            let clear = [484., 72., 32., 31.];
            self.hits.push((clear, 19));
            if self.hot == 19 || self.focus == 19 {
                v.fill(clear, 4., self.palette.icon_hover)
            }
            v.line(495., 83., 505., 93., 1.4, self.palette.fg);
            v.line(495., 93., 505., 83., 1.4, self.palette.fg);
            v.line(519., 79., 519., 97., 1., self.palette.separator);
        }
        let icon = [523., 72., 32., 31.];
        self.hits.push((icon, 20));
        if self.hot == 20 || self.focus == 20 {
            v.fill(icon, 4., self.palette.icon_hover)
        }
        v.border([531., 80., 12., 12.], 6., self.palette.fg, 1.5);
        v.line(541., 90., 547., 96., 1.6, self.palette.fg);
        self.hits.push((field, 24));
        let empty = self.query.trim().is_empty();
        v.text(
            [22., 119., 280., 33.],
            if empty {
                self.tr("热门城市", "Popular cities")
            } else {
                self.tr("搜索结果", "Results")
            },
            14,
            true,
            self.palette.fg,
            0,
        );
        if !empty {
            v.text(
                [300., 119., 258., 33.],
                &format!(
                    "{} {}",
                    self.results.len(),
                    self.tr(
                        "个匹配项",
                        if self.results.len() == 1 {
                            "match"
                        } else {
                            "matches"
                        }
                    )
                ),
                13,
                false,
                self.palette.dim,
                2,
            );
        }
        let height = ROW * self.results.len().clamp(1, ROWS) as f32;
        self.tile(157., height + 10.);
        if self.results.is_empty() {
            v.text(
                [32., TOP, 516., ROW],
                self.tr(
                    "未找到匹配的城市，请尝试其他名称或拼音",
                    "No matches. Try a different spelling.",
                ),
                14,
                false,
                self.palette.dim,
                1,
            );
        }
        for (i, p) in self.results.iter().enumerate().skip(self.offset).take(ROWS) {
            let y = TOP + (i - self.offset) as f32 * ROW;
            let id = 100 + i as u16;
            let r = [25., y + 1., 522., ROW - 2.];
            self.hits.push((r, id));
            let selected = self.focus == id && self.hot < 100;
            if selected || self.hot == id {
                v.tint(
                    r,
                    5.,
                    self.palette.fg,
                    if self.pressed == id { 0.105 } else { 0.055 },
                );
            }
            if selected {
                v.fill([25., y + 12., 3., ROW - 24.], 1.5, self.palette.accent)
            }
            let (name, alias) = if english { (p.en, p.cn) } else { (p.cn, p.en) };
            v.text([40., y + 3., 260., 23.], name, 15, true, self.palette.fg, 0);
            let sub = if name == alias {
                format!("{} · {}", p.country, p.region)
            } else {
                format!("{}  ·  {}", alias, p.country)
            };
            v.text(
                [40., y + 25., 264., 20.],
                &sub,
                12,
                false,
                self.palette.dim,
                0,
            );
            v.text(
                [310., y, 221., ROW],
                &p.zone.replace('_', " "),
                13,
                false,
                self.palette.dim,
                2,
            );
        }
        if self.limit() > 0 {
            let (top, height) = self.bar();
            self.hits.push(([547., TOP, 13., TRACK], 23));
            let w = if self.hot == 23 || self.pressed == 23 {
                6.
            } else {
                3.
            };
            v.fill([553. - w / 2., top, w, height], w / 2., self.palette.thumb);
        }
    }

    fn draw(&mut self) {
        self.hits.clear();
        self.cv.clear(self.palette.bg, self.mica);
        match self.page {
            1 => self.advanced(),
            3 => {
                self.about();
                return;
            }
            2 => {
                self.cities();
                return;
            }
            _ => self.main_page(),
        }
        if !self.note.is_empty() {
            self.cv
                .tint([20., 552., 540., 30.], 4., self.palette.notice, 0.08);
        }
        let state = if !self.note.is_empty() {
            &self.note
        } else if self.rx.is_some() {
            self.tr(
                "正在匹配城市，完成后即可应用设置",
                "Finding your city. Apply settings when ready.",
            )
        } else if self.c.mode == 2 && self.scheduled == Some(false) && !self.dirty {
            self.tr(
                "计划任务异常，请前往高级设置中的关于与诊断检查",
                "Check the schedule in Advanced settings > About.",
            )
        } else if self.c.mode == 2 && !self.saved {
            self.tr(
                "应用后，即使关闭窗口，Windows 也会按计划切换外观",
                "After you apply, switching continues with this window closed.",
            )
        } else if self.dirty {
            self.tr("更改尚未应用", "Unsaved changes")
        } else if self.saved && self.c.mode == 2 {
            self.tr(
                "自动切换已启用，关闭窗口后仍会按计划运行",
                "Automatic switching stays active after you close this window.",
            )
        } else if self.saved {
            self.tr("设置已生效", "Settings active")
        } else {
            self.tr(
                "仅预览，尚未接管系统外观",
                "Preview only. No settings applied.",
            )
        };
        self.cv.text(
            [25., 552., 530., 30.],
            state,
            13,
            false,
            if self.note.is_empty() {
                self.palette.dim
            } else {
                self.palette.notice
            },
            0,
        );
        self.footer();
    }
    unsafe fn action(&mut self, h: HWND, id: u16) {
        if self.report.writing() {
            return;
        }
        self.note.clear();
        let menu = self.popup;
        if menu != 0 && !matches!(id, 40..=49) {
            self.close_menu()
        }
        let prev = self.page;
        match id {
            1..=3 => self.c.mode = id as u8 - 1,
            4 | 5 => {
                self.c.fixed = id == 5;
                self.c.mode = 2;
            }
            6 => {
                self.page = 2;
                self.wheel = 0;
                self.query.clear();
                self.offset = 0;
                self.results = search("");
                let _ = SetWindowTextW(self.edit, w!(""));
                let _ = ShowWindow(self.edit, SW_SHOW);
                let _ = SetFocus(Some(self.edit));
            }
            7 => {
                self.motion.toggle(h, self.c.locate, self.palette.contrast);
                self.c.locate = !self.c.locate;
                self.c.fallback = false;
                self.rx = None;
                if !self.c.locate {
                    self.note = self
                        .tr(
                            "已关闭定位。点击所在城市即可手动选择。",
                            "Location off. Select City to choose a place manually.",
                        )
                        .into();
                }
                if self.c.locate {
                    self.c.mode = 2;
                    let (tx, rx) = channel();
                    self.rx = Some(rx);
                    let request = windows::Devices::Geolocation::Geolocator::RequestAccessAsync();
                    std::thread::spawn(move || {
                        let pos = request
                            .ok()
                            .and_then(|r| r.join().ok())
                            .filter(|a| {
                                *a==windows::Devices::Geolocation::GeolocationAccessStatus::Allowed
                            })
                            .and_then(|_| locate(false).ok());
                        let _ = tx.send(pos);
                    });
                }
            }
            8 => {
                self.page = 1;
                self.scheduled = read()
                    .ok()
                    .flatten()
                    .filter(|c| c.mode == 2)
                    .map(|_| healthy());
            }
            9 => self.page = if self.page == 3 { 1 } else { 0 },
            59 => {
                self.page = 3;
                self.begin_report(60)
            }
            60..=66 => self.report_action(h, id),
            10 | 11 => {
                if id == 10 {
                    self.c.system = !self.c.system
                } else {
                    self.c.apps = !self.c.apps
                }
                if !self.c.system && !self.c.apps {
                    self.c.system = id == 10;
                    self.c.apps = id == 11;
                    self.note = self
                        .tr("至少保留一个切换范围", "Select at least one target")
                        .into();
                }
            }
            12..=15 => {
                let t = if id < 14 {
                    &mut self.c.rise
                } else {
                    &mut self.c.set
                };
                *t = (*t + if id.is_multiple_of(2) { -1 } else { 1 }).clamp(-120, 120);
            }
            16..=18 => {
                self.lang = id as u8 - 16;
                save_lang(self.lang);
            }
            19 | 20 | 24 => {
                if id == 19 {
                    let _ = SetWindowTextW(self.edit, w!(""));
                    self.refresh();
                }
                let _ = SetFocus(Some(self.edit));
            }
            21 => match restore() {
                Ok(()) => {
                    self.rx = None;
                    self.baseline = None;
                    self.scheduled = None;
                    self.saved = false;
                    self.dirty = false;
                    self.c = Config::default();
                    self.page = 0;
                    self.note = self
                        .tr("已恢复原有外观", "Original appearance restored")
                        .into()
                }
                Err(e) => self.note = access::friendly_error(e, en(self.lang)),
            },
            22 => {
                if self.rx.is_some() {
                    self.note = self.tr("请等待定位完成", "Waiting for location").into()
                } else if self.c.start == self.c.end {
                    self.note = self.tr("两个时间不能相同", "Choose different times").into()
                } else if self.confirm_install_path(h) {
                    match apply(&mut self.c, false) {
                        Ok(()) => {
                            self.baseline = Some(self.c.clone());
                            self.scheduled = (self.c.mode == 2).then(healthy);
                            self.saved = true;
                            self.dirty = false;
                            self.page = 0
                        }
                        Err(e) => self.note = access::friendly_error(e, en(self.lang)),
                    }
                }
            }
            25..=28 => self.open_menu(id),
            30 | 31 => {
                self.focus = id;
                self.digits.clear();
                self.typing = false;
            }
            40..=49 => {
                self.column = ((id - 40) / 5) as usize;
                self.time_step(((id - 40) % 5) as i32 - 2);
            }
            50 if matches!(menu, 27 | 28) => {
                if self.draft == (if menu == 27 { self.c.end } else { self.c.start }) {
                    self.note = self
                        .tr(
                            "浅色和深色时间不能相同，已保留原时间",
                            "Choose different times. Previous time kept.",
                        )
                        .into();
                    let _ = InvalidateRect(Some(h), None, false);
                    return;
                }
                if menu == 27 {
                    self.c.start = self.draft
                } else {
                    self.c.end = self.draft
                };
                self.c.mode = 2;
                self.modified();
            }
            51 => {}
            100..=u16::MAX => {
                if let Some(p) = self.results.get((id - 100) as usize) {
                    self.rx = None;
                    self.c.select(p);
                    self.c.locate = false;
                    self.c.mode = 2;
                    self.page = 0;
                }
            }
            _ => return,
        }
        if matches!(id,1..=5|7|10..=15|100..=u16::MAX) {
            self.modified();
        }
        if matches!(id, 21 | 22) {
            self.update_theme(h);
        }
        if prev != self.page {
            self.focus = if self.keyboard {
                match (prev, self.page) {
                    (3, 1) => 59,
                    (1, 0) => 8,
                    (2, 0) => 6,
                    (_, 1 | 3) => 9,
                    _ => 0,
                }
            } else {
                0
            };
            self.hot = 0;
            self.wheel = 0;
            self.hits.clear();
            if prev == 2 {
                let _ = ShowWindow(self.edit, SW_HIDE);
                let _ = SetFocus(Some(h));
            }
        }
        let _ = InvalidateRect(Some(h), None, false);
    }
    unsafe fn resize(&mut self, h: HWND, dpi: u32, x: i32, y: i32, suggested: Option<RECT>) {
        let area = suggested.map_or_else(
            || access::work_area(h, x, y),
            |r| access::work_area(h, (r.left + r.right) / 2, (r.top + r.bottom) / 2),
        );
        let mut r = RECT::default();
        let _ = AdjustWindowRectExForDpi(&mut r, STYLE, false, WINDOW_EX_STYLE(0), dpi);
        let frame = r.bottom - r.top;
        self.scale = access::fit(area, (r.right - r.left, frame), dpi);
        let s = self.scale;
        let w = (580. * s).ceil() as i32 + r.right - r.left;
        let height = (657. * s).ceil() as i32 + frame;
        let (x, y) = if x == CW_USEDEFAULT {
            (
                (area.right + area.left - w) / 2,
                (area.bottom + area.top - height) / 2,
            )
        } else {
            (
                x.clamp(area.left, (area.right - w).max(area.left)),
                y.clamp(area.top, (area.bottom - height).max(area.top)),
            )
        };
        let _ = SetWindowPos(h, None, x, y, w, height, SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = MoveWindow(
            self.edit,
            (30. * s) as i32,
            (78. * s) as i32,
            (451. * s) as i32,
            (21. * s) as i32,
            true,
        );
        let f = CreateFontW(
            -(15. * s) as i32,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        SendMessageW(
            self.edit,
            WM_SETFONT,
            Some(WPARAM(f.0 as usize)),
            Some(LPARAM(1)),
        );
        if !self.font.is_invalid() {
            let _ = DeleteObject(self.font.into());
        }
        self.font = f;
    }
    unsafe fn handle(&mut self, h: HWND, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if m == WM_KEYDOWN {
            self.keyboard = true;
        }
        match m {
            WM_CLOSE => {
                if self.can_close(h) {
                    return None;
                }
            }
            WM_TIMER if w.0 == 4 => self.motion.frame(h),
            WM_PAINT | WM_PRINTCLIENT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = if m == WM_PAINT {
                    BeginPaint(h, &mut ps)
                } else {
                    HDC(w.0 as _)
                };
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                if r.right > 0 && r.bottom > 0 && self.cv.begin(dc, &r, self.scale).is_ok() {
                    // Owner redraws must not discard the visible flyout hit map between mouse down and up.
                    let flyout_hits = (self.popup != 0 && self.glass.is_some())
                        .then(|| std::mem::take(&mut self.hits));
                    self.draw();
                    if let Some(saved) = flyout_hits {
                        self.hits = saved;
                    }
                    if self.cv.dc.EndDraw(None, None).is_err()
                        && let Ok(cv) = Canvas::new()
                    {
                        self.cv = cv;
                    }
                }
                if m == WM_PAINT {
                    let _ = EndPaint(h, &ps);
                    self.position_glass(h);
                }
                return Some(LRESULT(0));
            }
            WM_TIMER if w.0 == 3 => {
                let _ = KillTimer(Some(h), 3);
                self.refresh_saved();
            }
            REFRESH_THEME => {
                self.update_theme(h);
                // Restore broadcasts before removing its config. Delay the read until after the broadcast.
                SetTimer(Some(h), 3, 350, None);
                return Some(LRESULT(0));
            }
            WM_CTLCOLOREDIT => {
                let dc = HDC(w.0 as _);
                let bg = gdi_color(if GetFocus() == self.edit {
                    self.palette.input
                } else {
                    self.palette.card
                });
                let _ = SetBkColor(dc, bg);
                let _ = SetTextColor(dc, gdi_color(self.palette.fg));
                let _ = SetDCBrushColor(dc, bg);
                return Some(LRESULT(GetStockObject(DC_BRUSH).0 as isize));
            }

            WM_COMMAND if self.page == 2 && l.0 == self.edit.0 as isize && (w.0 >> 16) == 0x300 => {
                if GetWindowTextLengthW(self.edit) == 0 {
                    let _ = InvalidateRect(Some(self.edit), None, false);
                }
                SetTimer(Some(h), 2, 65, None);
                return Some(LRESULT(0));
            }
            WM_TIMER if w.0 == 2 => {
                let _ = KillTimer(Some(h), 2);
                if self.page == 2 {
                    self.refresh();
                }
            }
            WM_KILLFOCUS | WM_ENTERSIZEMOVE | WM_CANCELMODE | WM_ACTIVATEAPP
                if self.popup != 0 && (m != WM_ACTIVATEAPP || w.0 == 0) =>
            {
                self.close_menu()
            }
            WM_MOUSEWHEEL if self.popup >= 27 => {
                self.wheel += (w.0 >> 16) as i16 as i32;
                let mut pt = POINT {
                    x: l.0 as i16 as i32,
                    y: (l.0 >> 16) as i16 as i32,
                };
                let _ = ScreenToClient(h, &mut pt);
                self.column = usize::from(pt.x as f32 / self.scale >= 452.);
                self.time_step(-self.wheel / 120);
                self.wheel %= 120;
            }
            WM_KEYDOWN if self.popup != 0 => {
                let id = self.menu_key(w.0);
                if id != 0 {
                    self.action(h, id)
                }
            }
            WM_KEYDOWN
                if matches!(self.focus, 30 | 31) && self.number_key(w.0, GetKeyState(17) < 0) => {}
            WM_KEYDOWN if self.page == 3 && w.0 == 116 => self.action(h, 60),
            WM_KEYDOWN if self.page == 3 && matches!(w.0, 33 | 34) => {
                self.report.scroll(if w.0 == 33 { -8 } else { 8 })
            }
            WM_MOUSEWHEEL if self.page == 3 => {
                self.wheel += (w.0 >> 16) as i16 as i32;
                self.report.scroll(-self.wheel / 120);
                self.wheel %= 120;
            }
            WM_MOUSEWHEEL if self.page == 2 => {
                self.wheel += (w.0 >> 16) as i16 as i32;
                let step = self.wheel / 120;
                self.wheel %= 120;
                self.offset =
                    (self.offset as i32 - step * 3).clamp(0, self.limit() as i32) as usize;
                self.hot = 0;
                self.focus = 0;
            }
            WM_KEYDOWN if self.page == 2 && matches!(w.0, 33..=36 | 38 | 40) => self.navigate(w.0),
            WM_KEYDOWN if self.page == 2 && w.0 == 9 => {
                let _ = SetFocus(Some(self.edit));
                self.focus = 0;
            }
            0x02a3 => {
                self.hot = 0;
            } // WM_MOUSELEAVE
            WM_CAPTURECHANGED => {
                self.pressed = 0;
            }
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_DISPLAYCHANGE => {
                let mut r = RECT::default();
                if GetWindowRect(h, &mut r).is_ok() && !IsIconic(h).as_bool() {
                    self.resize(h, GetDpiForWindow(h), r.left, r.top, Some(r));
                }
            }
            WM_DPICHANGED => {
                let r = *(l.0 as *const RECT);
                self.resize(h, w.0 as u32 & 65535, r.left, r.top, Some(r));
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                let x = l.0 as i16 as f32 / self.scale;
                let y = (l.0 >> 16) as i16 as f32 / self.scale;
                if m == WM_MOUSEMOVE && self.pressed == 23 {
                    self.slide(y);
                    let _ = InvalidateRect(Some(h), None, false);
                    return Some(LRESULT(0));
                }
                let id = self
                    .hits
                    .iter()
                    .find(|([a, b, u, v], _)| x >= *a && y >= *b && x < a + u && y < b + v)
                    .map_or(0, |t| t.1);
                if m == WM_MOUSEMOVE && id >= 100 && self.focus >= 100 {
                    self.focus = 0;
                }
                if m == WM_LBUTTONDOWN {
                    self.keyboard = false;
                    if self.popup != 0 && id == 0 {
                        self.close_menu();
                        self.pressed = 99;
                    } else {
                        self.pressed = id;
                    }
                    self.finish_number();
                    if id == 23 {
                        let (top, height) = self.bar();
                        self.drag = if y >= top && y <= top + height {
                            y - top
                        } else {
                            height / 2.
                        };
                        self.slide(y);
                    }
                    let _ = SetCapture(h);
                } else if m == WM_LBUTTONUP {
                    let _ = ReleaseCapture();
                    if std::mem::take(&mut self.pressed) != id {
                        return Some(LRESULT(0));
                    }
                    self.focus = 0;
                    if id != 0
                        && (id != 22 || !self.saved || self.dirty || self.scheduled == Some(false))
                    {
                        self.action(h, id);
                    }
                } else if self.hot == id {
                    return Some(LRESULT(0));
                } else {
                    self.hot = id;
                    if id != 0 {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            ..Default::default()
                        };
                        let _ = TrackMouseEvent(&mut track);
                    }
                }
            }
            WM_KEYDOWN => match w.0 {
                37 | 39 if (1..=3).contains(&self.focus) => {
                    self.focus = 1 + (self.focus + if w.0 == 39 { 0 } else { 1 }) % 3;
                    self.action(h, self.focus);
                }
                27 => {
                    if self.page != 0 {
                        self.action(h, 9)
                    } else {
                        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
                9 | 37..=40 if !self.hits.is_empty() => {
                    let reverse = matches!(w.0, 37 | 38) || w.0 == 9 && GetKeyState(16) < 0;
                    let n = self.hits.len();
                    let i = self
                        .hits
                        .iter()
                        .position(|v| v.1 == self.focus)
                        .map_or(if reverse { n - 1 } else { 0 }, |i| {
                            (i + if reverse { n - 1 } else { 1 }) % n
                        });
                    self.focus = self.hits[i].1;
                }
                13 | 32 if self.focus != 0 && self.hits.iter().any(|x| x.1 == self.focus) => {
                    self.action(h, self.focus)
                }
                _ => return None,
            },
            WM_TIMER => {
                let mut change = self.poll_report();
                if let Some(loc) = self.rx.as_ref().and_then(|rx| match rx.try_recv() {
                    Ok(fix) => Some(fix),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
                    Err(std::sync::mpsc::TryRecvError::Empty) => None,
                }) {
                    self.rx = None;
                    change = true;
                    if let Some(pos) = loc {
                        set_pos(&mut self.c, pos);
                        self.modified()
                    } else {
                        self.c.fallback = true;
                        self.note = self
                            .tr(
                                "定位失败，沿用当前城市。检查 Windows 定位权限或手动选城市。",
                                "Keeping current city. Check location access or select a city.",
                            )
                            .into();
                    }
                }
                let min = Utc::now().timestamp() / 60;
                if min != self.minute {
                    self.minute = min;
                    self.update_theme(h);
                    change = true;
                    self.refresh_saved();
                    if self.page == 3 && !self.report.busy() && self.note.is_empty() {
                        self.begin_report(60)
                    }
                }
                if !change {
                    return Some(LRESULT(0));
                }
            }
            _ => return None,
        }
        let _ = InvalidateRect(Some(h), None, false);
        Some(LRESULT(0))
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Defer broadcasts sent synchronously during Apply or Restore until the UI borrow ends.
    if matches!(
        m,
        WM_DWMCOMPOSITIONCHANGED
            | WM_DWMCOLORIZATIONCOLORCHANGED
            | WM_SETTINGCHANGE
            | WM_THEMECHANGED
            | WM_SYSCOLORCHANGE
            | WM_ACTIVATEAPP
    ) {
        let _ = PostMessageW(Some(h), REFRESH_THEME, WPARAM(0), LPARAM(0));
    }
    if m == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    UI.with(|s| s.try_borrow_mut().ok()?.as_mut()?.handle(h, m, w, l))
        .unwrap_or_else(|| DefWindowProcW(h, m, w, l))
}
pub fn run() -> Res<()> {
    unsafe { start().map_err(|e| e.to_string()) }
}
unsafe fn start() -> windows::core::Result<()> {
    let cls = w!("SunShiftRustPreview");
    if let Ok(h) = FindWindowW(cls, None) {
        let _ = ShowWindow(h, SW_RESTORE);
        let _ = SetForegroundWindow(h);
        return Ok(());
    }
    let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    let wc = WNDCLASSW {
        hInstance: inst,
        lpszClassName: cls,
        lpfnWndProc: Some(proc),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hIcon: LoadIconW(Some(inst), PCWSTR(1 as _))?,
        ..Default::default()
    };
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        cls,
        w!("SunShift"),
        STYLE,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        600,
        700,
        None,
        None,
        Some(inst),
        None,
    )?;
    let edit = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        w!("EDIT"),
        None,
        WINDOW_STYLE(WS_CHILD.0 | ES_AUTOHSCROLL as u32),
        0,
        0,
        0,
        0,
        Some(h),
        None,
        Some(inst),
        None,
    )?;
    let style = GetWindowLongW(edit, GWL_EXSTYLE);
    SetWindowLongW(edit, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as i32);
    if SetLayeredWindowAttributes(edit, COLORREF(0), 255, LWA_ALPHA).is_err() {
        SetWindowLongW(edit, GWL_EXSTYLE, style);
    }
    SetWindowSubclass(edit, Some(edit_proc), 1, h.0 as usize).ok()?;
    SendMessageW(edit, 0xc5, Some(WPARAM(255)), None);
    let palette = current_palette();
    let mica = title_theme(h, palette);
    let (cfg, note) = match open() {
        Ok(c) => (c, String::new()),
        Err(e) => (None, access::friendly_error(e, en(lang()))),
    };
    let mut ui = Ui {
        report: Default::default(),
        motion: Default::default(),
        glass: if mica {
            material::create_flyout(h, inst, palette)
        } else {
            None
        },
        mica,
        baseline: cfg.clone(),
        keyboard: false,
        popup: 0,
        draft: 0,
        column: 0,
        digits: String::new(),
        typing: false,
        palette,
        cv: Canvas::new()?,
        scheduled: cfg.as_ref().filter(|c| c.mode == 2).map(|_| healthy()),
        saved: cfg.is_some(),
        c: cfg.unwrap_or_default(),
        lang: lang(),
        page: 0,
        scale: 1.,
        edit,
        font: HFONT::default(),
        pressed: 0,
        query: String::new(),
        results: vec![],
        offset: 0,
        wheel: 0,
        drag: 0.,
        rx: None,
        note,
        dirty: false,
        hits: vec![],
        hot: 0,
        focus: 0,
        minute: Utc::now().timestamp() / 60,
    };
    ui.resize(h, GetDpiForWindow(h), CW_USEDEFAULT, 0, None);
    UI.with(|s| *s.borrow_mut() = Some(ui));
    SetTimer(Some(h), 1, 250, None);
    let _ = ShowWindow(h, SW_SHOW);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if msg.hwnd == edit
            && msg.message == WM_KEYDOWN
            && !COMPOSING.get()
            && matches!(msg.wParam.0, 9 | 13 | 27 | 33 | 34 | 38 | 40)
        {
            UI.with(|s| {
                if let Some(u) = s.borrow_mut().as_mut() {
                    u.refresh();
                    match msg.wParam.0 {
                        9 => {
                            let _ = SetFocus(Some(h));
                            u.focus = if GetKeyState(16) < 0 || u.results.is_empty() {
                                9
                            } else {
                                100 + u.offset as u16
                            };
                        }
                        27 => u.action(h, 9),
                        13 => {
                            if !u.results.is_empty() {
                                u.action(
                                    h,
                                    if u.focus >= 100 {
                                        u.focus
                                    } else {
                                        100 + u.offset as u16
                                    },
                                )
                            }
                        }
                        k => u.navigate(k),
                    }
                    let _ = InvalidateRect(Some(h), None, false);
                }
            });
            continue;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    UI.with(|s| {
        if let Some(u) = s.borrow_mut().take() {
            let _ = DeleteObject(u.font.into());
        }
    });
    Ok(())
}
