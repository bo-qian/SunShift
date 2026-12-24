use super::*;

const DOWN: &str = "\u{e70d}";
const UP: &str = "\u{e70e}";
const RIGHT: &str = "\u{e76c}";
const SUN: &str = "\u{e706}";
const MOON: &str = "\u{e708}";
const CLOCK: &str = "\u{e823}";
const OK: &str = "\u{e73e}";
const CLOSE: &str = "\u{e711}";

// The selected segment already has a distinct surface. A hover overlay
// would wash it back into the track once the mouse button is released.
fn segment_overlay(selected: bool, hovered: bool, pressed: bool) -> f32 {
    if pressed {
        0.09
    } else if hovered && !selected {
        0.04
    } else {
        0.0
    }
}

fn clock(t: i32) -> String {
    format!("{:02}   :   {:02}", t / 60, t % 60)
}
fn shifted(t: i32, column: usize, delta: i32) -> i32 {
    if column == 0 {
        (t / 60 + delta).rem_euclid(24) * 60 + t % 60
    } else {
        t / 60 * 60 + (t % 60 + delta).rem_euclid(60)
    }
}

impl Ui {
    pub(super) fn tile(&self, y: f32, h: f32) {
        let v = &self.cv;
        let p = self.palette;
        if p.contrast {
            v.border([20., y, 540., h], 8., p.edge, 1.);
            return;
        }
        v.tint(
            [20., y, 540., h],
            8.,
            0xffffff,
            if p.bg == DARK.bg { 0.052 } else { 0.71 },
        );
        v.stroke([20., y, 540., h], 8., 0, 0.09);
    }
    fn glyph(&self, x: f32, y: f32, s: &str) {
        self.cv.icon([x, y - 12., 24., 24.], s, 16, self.palette.fg)
    }
    fn label_at(&self, y: f32, icon: &str, name: &str) {
        self.glyph(34., y, icon);
        self.cv.text(
            [70., y - 16., 252., 32.],
            name,
            14,
            false,
            self.palette.fg,
            0,
        );
    }
    pub(super) fn hot_row(&mut self, id: u16, r: Box4) {
        self.hits.push((r, id));
        if self.pressed == id || self.hot == id {
            self.cv.tint(
                r,
                5.,
                self.palette.fg,
                if self.pressed == id { 0.09 } else { 0.045 },
            )
        }
    }
    fn field(&mut self, id: u16, r: Box4) {
        self.surface(id, r);
        self.hits.push((r, id));
    }
    fn combo(&mut self, id: u16, y: f32, name: &str) {
        self.field(id, [360., y - 16., 184., 32.]);
        self.cv.text(
            [372., y - 16., 139., 32.],
            name,
            14,
            false,
            self.palette.fg,
            0,
        );
        self.cv
            .icon([514., y - 16., 28., 32.], DOWN, 12, self.palette.fg);
    }
    fn schedule_labels(&self) -> [&'static str; 2] {
        [
            self.tr("日出与日落", "Sunrise & sunset"),
            self.tr("自定义时间", "Custom times"),
        ]
    }
    fn languages(&self) -> [&'static str; 3] {
        [self.tr("跟随系统", "System default"), "中文", "English"]
    }
    pub(super) fn choices(&mut self) {
        let c = &self.c;
        let p = self.palette;
        let v = &self.cv;
        v.tint(
            [20., 248., 540., 42.],
            6.,
            0,
            if p.bg == DARK.bg { 0.19 } else { 0.066 },
        );
        for (i, (glyph, text)) in [
            (SUN, self.tr("浅色", "Light")),
            (MOON, self.tr("深色", "Dark")),
            (CLOCK, self.tr("自动", "Auto")),
        ]
        .iter()
        .enumerate()
        {
            let id = 1 + i as u16;
            let x = 23. + 178. * i as f32;
            let r = [x, 251., 178., 36.];
            self.hits.push((r, id));
            let selected = c.mode == i as u8;
            if selected {
                if p.contrast {
                    v.border(r, 4., p.fg, 1.5)
                } else {
                    v.tint(r, 4., 0xffffff, if p.bg == DARK.bg { 0.12 } else { 0.9 });
                }
                v.stroke(r, 4., 0, 0.07);
                v.fill([x + 73., 284., 32., 3.], 1.5, p.accent);
            }
            let overlay = segment_overlay(selected, self.hot == id, self.pressed == id);
            if overlay > 0. {
                v.tint(r, 4., p.fg, overlay);
            }
            v.icon(
                [x + 57., 251., 21., 35.],
                glyph,
                16,
                if selected { p.accent } else { p.fg },
            );
            v.text([x + 86., 251., 86., 35.], text, 14, selected, p.fg, 0);
        }
        self.tile(302., 164.);
        self.label_at(329., CLOCK, self.tr("切换时间", "Schedule"));
        self.combo(25, 329., self.schedule_labels()[self.c.fixed as usize]);
        for y in [356., 410.] {
            self.cv.tint([21., y, 538., 1.], 0., p.fg, 0.075);
        }
        if self.c.fixed {
            for (i, t) in [self.c.start, self.c.end].iter().enumerate() {
                let y = 383. + 55. * i as f32;
                self.label_at(
                    y,
                    if i == 0 { SUN } else { MOON },
                    if i == 0 {
                        self.tr("浅色 · 本机时间", "Light · local time")
                    } else {
                        self.tr("深色 · 本机时间", "Dark · local time")
                    },
                );
                self.field(27 + i as u16, [360., y - 16., 184., 32.]);
                self.cv
                    .text([360., y - 16., 184., 32.], &clock(*t), 14, false, p.fg, 1);
            }
        } else {
            self.glyph(34., 383., "\u{e81d}");
            self.cv.text(
                [70., 360., 264., 24.],
                self.tr("自动定位", "Automatic location"),
                14,
                false,
                p.fg,
                0,
            );
            self.cv.text(
                [70., 383., 272., 22.],
                self.tr(
                    "仅保存匹配城市的公开坐标",
                    "Stores public city coordinates only",
                ),
                12,
                false,
                p.dim,
                0,
            );
            self.hot_row(7, [342., 361., 208., 44.]);
            let locating = self.rx.is_some();
            let state = if locating {
                self.tr("定位中…", "Locating…")
            } else if self.c.fallback {
                self.tr("沿用当前城市", "Using saved city")
            } else if self.c.locate {
                self.tr("开", "On")
            } else {
                self.tr("关", "Off")
            };
            self.cv
                .text([345., 367., 146., 32.], state, 14, false, p.dim, 2);
            let toggle = [504., 373., 40., 20.];
            if self.c.locate {
                self.cv.fill(toggle, 10., p.accent)
            } else {
                self.cv.border(toggle, 10., p.dim, 1.2)
            }
            self.cv.dot(
                self.motion.x(self.c.locate),
                383.,
                if self.hot == 7 { 7. } else { 6. },
                if self.c.locate { p.on_accent } else { p.dim },
                1.,
            );
            let manual = !self.c.locate || self.c.fallback;
            if manual {
                self.hot_row(6, [23., 412., 534., 51.]);
                self.cv.icon([525., 422., 20., 32.], RIGHT, 12, p.fg)
            }
            self.label_at(
                438.,
                "\u{e707}",
                if manual {
                    self.tr("所在城市 · 点击选择", "City · Select")
                } else {
                    self.tr("所在城市", "City")
                },
            );
            let edge = if manual { 512. } else { 544. };
            self.cv.text(
                [edge - 330., 415., 330., 23.],
                self.c.title(en(self.lang)),
                14,
                false,
                p.fg,
                2,
            );
            self.cv.text(
                [edge - 330., 437., 330., 21.],
                &format!("{:.2}°, {:.2}°  ·  {}", self.c.lat, self.c.lon, self.c.zone),
                12,
                false,
                p.dim,
                2,
            );
        }
        self.tile(478., 64.);
        self.hot_row(8, [21., 479., 538., 62.]);
        self.glyph(34., 510., "\u{e713}");
        self.cv.text(
            [70., 486., 420., 24.],
            self.tr("高级设置", "Advanced settings"),
            14,
            false,
            p.fg,
            0,
        );
        self.cv.text(
            [70., 508., 435., 24.],
            self.tr(
                "切换范围、时间偏移和界面语言",
                "Targets, offsets and language",
            ),
            12,
            false,
            p.dim,
            0,
        );
        self.cv.icon([525., 494., 20., 32.], RIGHT, 12, p.fg);
    }
    pub(super) fn advanced(&mut self) {
        let p = self.palette;
        self.hot_row(9, [20., 18., 36., 36.]);
        self.cv.icon([20., 18., 36., 36.], "\u{e72b}", 16, p.fg);
        self.cv.text(
            [68., 14., 480., 42.],
            self.tr("高级设置", "Advanced settings"),
            22,
            true,
            p.fg,
            0,
        );
        self.cv.text(
            [20., 64., 540., 28.],
            self.tr("切换范围", "Apply appearance to"),
            14,
            true,
            p.fg,
            0,
        );
        self.tile(96., 112.);
        for (i, (name, desc, on)) in [
            (
                self.tr("Windows 系统", "Windows"),
                self.tr(
                    "任务栏、开始菜单和操作中心",
                    "Taskbar, Start menu and action center",
                ),
                self.c.system,
            ),
            (
                self.tr("应用程序", "Apps"),
                self.tr(
                    "支持跟随系统外观的应用",
                    "Apps that follow the Windows theme",
                ),
                self.c.apps,
            ),
        ]
        .iter()
        .enumerate()
        {
            let y = 96. + i as f32 * 56.;
            self.hot_row(10 + i as u16, [23., y + 2., 534., 52.]);
            let r = [37., y + 18., 20., 20.];
            if *on {
                self.cv.fill(r, 4., p.accent);
                self.cv.icon(r, OK, 12, p.on_accent)
            } else {
                self.cv.border(r, 4., p.dim, 1.2)
            }
            self.cv
                .text([70., y + 6., 465., 23.], name, 14, false, p.fg, 0);
            self.cv
                .text([70., y + 28., 465., 22.], desc, 12, false, p.dim, 0);
        }
        self.cv.tint([21., 152., 538., 1.], 0., p.fg, 0.075);
        self.cv.text(
            [20., 217., 530., 30.],
            self.tr("日出与日落偏移", "Sunrise and sunset offsets"),
            14,
            true,
            p.fg,
            0,
        );
        self.tile(251., 110.);
        self.cv.tint([21., 306., 538., 1.], 0., p.fg, 0.075);
        for i in 0..2 {
            let y = 278. + 55. * i as f32;
            self.label_at(
                y,
                if i == 0 { SUN } else { MOON },
                if i == 0 {
                    self.tr("日出偏移（分钟）", "Sunrise offset (min)")
                } else {
                    self.tr("日落偏移（分钟）", "Sunset offset (min)")
                },
            );
            let id = 30 + i;
            let active = self.focus == id;
            let t = if i == 0 { self.c.rise } else { self.c.set };
            let val = if active && self.typing {
                self.digits.clone()
            } else {
                t.to_string()
            };
            let field = [398., y - 16., 146., 32.];
            if active {
                self.cv.fill(field, 4., p.input);
                self.cv.border(field, 4., p.edge, 0.8)
            } else {
                self.surface(id, field)
            }
            self.hits.push(([398., y - 16., 78., 32.], id));
            if active {
                self.cv.line(401., y + 15., 541., y + 15., 2., p.accent);
                if !self.typing {
                    self.cv.tint([407., y - 11., 53., 22.], 2., p.accent, 0.24)
                }
            }
            self.cv
                .text([410., y - 16., 63., 32.], &val, 14, false, p.fg, 0);
            if active && self.typing {
                let x = 410.
                    + val
                        .chars()
                        .map(|c| if c == '-' { 6. } else { 8. })
                        .sum::<f32>();
                self.cv.line(x, y - 9., x, y + 9., 1., p.fg)
            }
            for j in 0..2 {
                let r = [477. + j as f32 * 33., y - 15., 32., 30.];
                let enabled = if j == 0 { t < 120 } else { t > -120 };
                if enabled {
                    self.hot_row(13 + i * 2 - j, r)
                }
                self.cv.icon(
                    r,
                    if j == 0 { UP } else { DOWN },
                    12,
                    if enabled { p.fg } else { p.thumb },
                );
            }
        }
        self.cv.text(
            [22., 364., 534., 24.],
            self.tr(
                "负数提前，正数推迟。可输入 −120 到 120 分钟。",
                "Negative is earlier, positive is later. Range: −120 to 120 min.",
            ),
            12,
            false,
            p.dim,
            0,
        );
        self.tile(397., 54.);
        self.label_at(424., "\u{e774}", self.tr("界面语言", "Language"));
        self.combo(26, 424., self.languages()[self.lang as usize]);
        self.tile(463., 85.);
        self.hot_row(59, [22., 465., 536., 81.]);
        self.cv.icon([523., 488., 22., 32.], RIGHT, 12, p.fg);
        self.glyph(34., 487., "\u{e946}");
        self.cv.text(
            [70., 471., 295., 28.],
            self.tr("关于 SunShift", "About SunShift"),
            14,
            false,
            p.fg,
            0,
        );
        self.cv.text(
            [320., 471., 190., 28.],
            concat!("v", env!("CARGO_PKG_VERSION")),
            13,
            false,
            p.dim,
            2,
        );
        self.cv.text(
            [70., 500., 300., 20.],
            self.tr(
                "运行诊断、检查更新与反馈",
                "Diagnostics, updates and feedback",
            ),
            12,
            false,
            p.dim,
            0,
        );
        self.cv.text(
            [70., 520., 340., 20.],
            "City data © GeoNames · CC BY 4.0",
            12,
            false,
            p.dim,
            0,
        );
        let state = match self.scheduled {
            None => self.tr("未启用计划", "No schedule"),
            Some(true) => self.tr("计划任务正常", "Task ready"),
            Some(false) => self.tr("需检查计划任务", "Check schedule"),
        };
        self.cv
            .text([316., 501., 194., 25.], state, 12, false, p.dim, 2);
    }

    pub(super) fn footer(&mut self) {
        let p = self.palette;
        self.cv.tint([0., 588., 580., 1.], 0., p.fg, 0.085);
        if !p.contrast {
            self.cv.tint(
                [0., 589., 580., 68.],
                0.,
                0xffffff,
                if p.bg == DARK.bg { 0.032 } else { 0.39 },
            );
        }
        let ready =
            (!self.saved || self.dirty || self.scheduled == Some(false)) && self.rx.is_none();
        for (id, x, label, enabled) in [
            (
                21,
                20.,
                self.tr("恢复原有外观", "Restore original"),
                self.saved,
            ),
            (22, 412., self.tr("应用设置", "Apply"), ready),
        ] {
            let r = [x, 605., 148., 34.];
            if enabled {
                self.hits.push((r, id));
                if id == 21 {
                    self.surface(id, r);
                } else {
                    self.cv.tint(r, 4., p.accent, 0.97);
                }
                if self.hot == id || self.pressed == id {
                    self.cv.tint(
                        r,
                        4.,
                        if id == 22 { p.on_accent } else { p.fg },
                        if self.pressed == id { 0.17 } else { 0.08 },
                    )
                }
            } else {
                self.cv.tint(r, 4., p.fg, 0.05)
            }
            self.cv.text(
                r,
                label,
                14,
                false,
                if !enabled {
                    p.thumb
                } else if id == 22 {
                    p.on_accent
                } else {
                    p.fg
                },
                1,
            );
        }
        if self.popup != 0 {
            if self.glass.is_some() {
                self.hits.clear();
                return;
            }
            self.flyout()
        }
        self.focus_ring();
    }
    pub(super) fn focus_ring(&self) {
        let p = self.palette;
        if self.keyboard
            && self.focus != 0
            && !matches!(self.focus, 30 | 31)
            && let Some((r, _)) = self.hits.iter().find(|(_, id)| *id == self.focus)
        {
            self.cv.border(*r, 4., p.fg, 1.5)
        }
    }
    fn panel(&self, r: Box4) {
        if self.glass.is_some() {
            self.cv.tint(r, 8., self.palette.card, 0.32);
            self.cv.stroke(r, 8., self.palette.fg, 0.12);
            return;
        }
        let [x, y, w, h] = r;
        for i in 1..=6 {
            let d = i as f32;
            self.cv.tint(
                [x - d, y + 3. - d, w + 2. * d, h + 2. * d],
                8. + d,
                0,
                0.025,
            )
        }
        self.cv.fill(r, 8., self.palette.card);
        self.cv.border(r, 8., self.palette.edge, 0.8)
    }
    pub(super) fn flyout(&mut self) {
        self.hits.clear();
        let p = self.palette;
        if self.popup <= 26 {
            let schedule = self.popup == 25;
            let y = if schedule { 350. } else { 322. };
            let name = self.schedule_labels();
            let lang = self.languages();
            let (labels, base, index): (&[&str], u16, usize) = if schedule {
                (&name, 4, self.c.fixed as usize)
            } else {
                (&lang, 16, self.lang as usize)
            };
            self.panel([356., y, 192., labels.len() as f32 * 36. + 8.]);
            for (i, s) in labels.iter().enumerate() {
                let top = y + 4. + i as f32 * 36.;
                let r = [360., top, 184., 36.];
                self.hot_row(base + i as u16, r);
                if index == i {
                    self.cv.tint(r, 4., p.fg, 0.05);
                    self.cv.fill([360., top + 10., 3., 16.], 1.5, p.accent)
                }
                self.cv.text([373., top, 162., 36.], s, 14, false, p.fg, 0);
            }
        } else {
            let y = if self.popup == 27 { 289. } else { 344. };
            self.panel([358., y, 188., 234.]);
            for col in 0..2 {
                let x = 363. + col as f32 * 90.;
                for i in 0..5 {
                    let id = 40 + (col * 5 + i) as u16;
                    let t = shifted(self.draft, col, i as i32 - 2);
                    let r = [x, y + 6. + 36. * i as f32, 88., 35.];
                    self.hot_row(id, r);
                    if i == 2 {
                        self.cv.tint(
                            r,
                            4.,
                            p.accent,
                            if col == self.column { 0.22 } else { 0.08 },
                        );
                        if col == self.column {
                            self.cv.fill([x, r[1] + 9., 3., 17.], 1.5, p.accent)
                        }
                    }
                    self.cv.text(
                        r,
                        &format!("{:02}", if col == 0 { t / 60 } else { t % 60 }),
                        16,
                        i == 2,
                        if i == 2 { p.accent } else { p.fg },
                        1,
                    );
                }
                let r = [x, y + 191., 88., 38.];
                self.hot_row(50 + col as u16, r);
                self.cv.icon(r, if col == 0 { OK } else { CLOSE }, 16, p.fg);
            }
            self.cv.line(359., y + 188., 545., y + 188., 1., p.line)
        }
    }
    pub(super) fn open_menu(&mut self, id: u16) {
        self.popup = id;
        self.hits.clear();
        self.hot = 0;
        self.wheel = 0;
        self.focus = match id {
            25 => 4 + self.c.fixed as u16,
            26 => 16 + self.lang as u16,
            _ => {
                self.draft = if id == 27 { self.c.start } else { self.c.end };
                self.column = 0;
                self.digits.clear();
                0
            }
        };
    }
    pub(super) fn close_menu(&mut self) {
        self.focus = self.popup;
        self.popup = 0;
        self.hot = 0;
        self.hits.clear();
        self.digits.clear();
    }
    pub(super) fn time_step(&mut self, n: i32) {
        self.digits.clear();
        self.draft = shifted(self.draft, self.column, n);
    }
    pub(super) fn menu_key(&mut self, key: usize) -> u16 {
        if key == 27 {
            return 51;
        }
        if self.popup <= 26 {
            let (a, b) = if self.popup == 25 { (4, 5) } else { (16, 18) };
            match key {
                13 | 32 => return self.focus,
                37 | 38 => self.focus = if self.focus <= a { b } else { self.focus - 1 },
                9 | 39 | 40 => self.focus = if self.focus >= b { a } else { self.focus + 1 },
                _ => {}
            }
        } else {
            match key {
                13 | 32 => return 50,
                9 | 37 | 39 => {
                    self.column ^= 1;
                    self.digits.clear()
                }
                38 => self.time_step(-1),
                40 => self.time_step(1),
                48..=57 | 96..=105 => {
                    let n = if key >= 96 { key - 96 } else { key - 48 };
                    self.digits.push((b'0' + n as u8) as char);
                    let mut v = self.digits.parse::<i32>().unwrap_or(0);
                    if v >= if self.column == 0 { 24 } else { 60 } {
                        v = n as i32;
                    }
                    if self.column == 0 {
                        self.draft = v * 60 + self.draft % 60
                    } else {
                        self.draft = self.draft / 60 * 60 + v
                    }
                    if self.digits.len() == 2 {
                        self.column ^= 1;
                        self.digits.clear()
                    }
                }
                _ => {}
            }
        }
        0
    }
    pub(super) fn finish_number(&mut self) {
        if !self.typing {
            return;
        }
        self.typing = false;
        self.note.clear();
        if let Ok(v) = self.digits.parse::<i32>() {
            let t = if self.focus == 30 {
                &mut self.c.rise
            } else {
                &mut self.c.set
            };
            *t = v.clamp(-120, 120);
            if *t != v {
                self.note = self
                    .tr("已限制在 −120 到 120 分钟之间", "Clamped to −120 … 120 min")
                    .into()
            }
        }
        self.digits.clear();
        self.modified();
    }
    pub(super) fn number_key(&mut self, key: usize, ctrl: bool) -> bool {
        let id = self.focus;
        match key {
            9 | 13 | 27 | 38 | 40 => {
                if key == 27 {
                    self.typing = false;
                    self.digits.clear();
                    self.note.clear();
                    self.modified();
                } else {
                    self.finish_number()
                }
                if matches!(key, 38 | 40) {
                    let v = if id == 30 {
                        &mut self.c.rise
                    } else {
                        &mut self.c.set
                    };
                    *v = (*v + if key == 38 { 1 } else { -1 }).clamp(-120, 120);
                    self.modified();
                } else if key == 9 {
                    return false;
                } else {
                    self.focus = 0
                }
            }
            65 if ctrl => {
                self.typing = false;
                self.digits.clear()
            }
            8 | 46 | 109 | 189 | 48..=57 | 96..=105 => {
                if !self.typing {
                    self.digits.clear();
                    self.typing = true
                }
                match key {
                    8 => {
                        self.digits.pop();
                    }
                    46 => self.digits.clear(),
                    109 | 189 => {
                        if self.digits.starts_with('-') {
                            self.digits.remove(0);
                        } else {
                            self.digits.insert(0, '-');
                        }
                    }
                    _ => {
                        if self.digits.trim_start_matches('-').len() < 3 {
                            let d = if key >= 96 { key - 96 } else { key - 48 };
                            self.digits.push((b'0' + d as u8) as char);
                        }
                    }
                }
                self.dirty = true;
                self.note.clear();
                if self.digits.parse::<i32>().is_ok_and(|v| v.abs() > 120) {
                    self.note = self
                        .tr(
                            "允许范围为 −120 到 120 分钟",
                            "Range is −120 to 120 minutes",
                        )
                        .into()
                }
            }
            _ => return true,
        }
        true
    }
    pub(super) fn modified(&mut self) {
        self.dirty = !same_options(
            &self.c,
            self.baseline.as_ref().unwrap_or(&Config::default()),
        );
    }
}
fn same_options(a: &Config, b: &Config) -> bool {
    a.mode == b.mode
        && a.system == b.system
        && a.apps == b.apps
        && a.fixed == b.fixed
        && a.start == b.start
        && a.end == b.end
        && a.rise == b.rise
        && a.set == b.set
        && a.locate == b.locate
        && a.zone == b.zone
        && a.name == b.name
        && a.lat == b.lat
        && a.lon == b.lon
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_preserves_selection_under_pointer() {
        assert_eq!(segment_overlay(true, true, false), 0.);
        assert_eq!(segment_overlay(true, false, false), 0.);
        assert!(segment_overlay(true, true, true) > 0.);
        assert!(segment_overlay(false, true, false) > 0.);
        assert_eq!(segment_overlay(false, false, false), 0.);
    }
    #[test]
    fn picker_wrap() {
        assert_eq!(shifted(1439, 1, 1), 1380);
        assert_eq!(shifted(0, 0, -1), 1380);
        assert_eq!(shifted(0, 1, -1), 59);
    }
    #[test]
    fn only_preferences_mark_dirty() {
        let a = Config::default();
        let mut b = a.clone();
        b.revision += 1;
        assert!(same_options(&a, &b));
        b.rise = 1;
        assert!(!same_options(&a, &b));
    }
}
