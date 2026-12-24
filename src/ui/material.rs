use super::*;
use windows_numerics::Matrix3x2;

// The flyout is owned, never activated. Hit testing remains in the main
// window so the same keyboard, mouse and DPI paths work in fallback mode.
unsafe extern "system" fn flyout_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            UI.with(|s| {
                if let Ok(mut state) = s.try_borrow_mut()
                    && let Some(ui) = state.as_mut()
                    && ui.popup != 0
                {
                    ui.paint_glass(h, dc);
                }
            });
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
pub(super) unsafe fn create_flyout(owner: HWND, inst: HINSTANCE, p: Palette) -> Option<HWND> {
    let class = w!("SunShiftFlyout");
    RegisterClassW(&WNDCLASSW {
        hInstance: inst,
        lpszClassName: class,
        lpfnWndProc: Some(flyout_proc),
        ..Default::default()
    });
    let glass = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class,
        None,
        WS_POPUP,
        0,
        0,
        0,
        0,
        Some(owner),
        None,
        Some(inst),
        None,
    )
    .ok()?;
    let _ = DwmSetWindowAttribute(
        glass,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &DWMWCP_ROUND as *const _ as _,
        4,
    );
    if !backdrop(glass, p, DWMSBT_TRANSIENTWINDOW) {
        let _ = DestroyWindow(glass);
        return None;
    }
    Some(glass)
}
impl Ui {
    fn glass_rect(&self) -> Box4 {
        match self.popup {
            25 => [356., 350., 192., 80.],
            26 => [356., 322., 192., 116.],
            27 => [358., 289., 188., 234.],
            _ => [358., 344., 188., 234.],
        }
    }
    pub(super) unsafe fn position_glass(&mut self, h: HWND) {
        let Some(g) = self.glass else { return };
        if self.popup == 0 || IsIconic(h).as_bool() {
            if IsWindowVisible(g).as_bool() {
                let _ = ShowWindow(g, SW_HIDE);
            }
            return;
        }
        let [x, y, w, height] = self.glass_rect().map(|v| (v * self.scale).round() as i32);
        let mut pt = POINT { x, y };
        if !ClientToScreen(h, &mut pt).as_bool()
            || SetWindowPos(
                g,
                None,
                pt.x,
                pt.y,
                w,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
            )
            .is_err()
        {
            let _ = ShowWindow(g, SW_HIDE);
            self.glass = None;
            let _ = InvalidateRect(Some(h), None, false);
            return;
        }
        let _ = InvalidateRect(Some(g), None, false);
    }
    unsafe fn paint_glass(&mut self, g: HWND, dc: HDC) {
        let mut r = RECT::default();
        let _ = GetClientRect(g, &mut r);
        if self.cv.begin(dc, &r, self.scale).is_err() {
            return;
        }
        self.cv.clear(0, true);
        let [x, y, _, _] = self.glass_rect();
        self.cv.dc.SetTransform(&Matrix3x2::translation(-x, -y));
        self.flyout();
        self.focus_ring();
        self.cv.dc.SetTransform(&Matrix3x2::identity());
        if self.cv.dc.EndDraw(None, None).is_err()
            && let Ok(cv) = Canvas::new()
        {
            self.cv = cv
        }
    }
    pub(super) fn surface(&self, id: u16, r: Box4) {
        let p = self.palette;
        if p.contrast {
            self.cv.border(r, 4., p.fg, 1.);
            if self.pressed == id || self.hot == id {
                self.cv.tint(r, 4., p.fg, 0.12);
            }
            return;
        }
        let dark = p.bg == DARK.bg;
        let pressed = self.pressed == id;
        let hot = self.hot == id;
        let opacity = match (dark, pressed, hot) {
            (true, true, _) => 0.035,
            (true, false, true) => 0.093,
            (true, false, false) => 0.058,
            (false, true, _) => 0.14,
            (false, false, true) => 0.34,
            (false, false, false) => 0.73,
        };
        self.cv.tint(r, 4., 0xffffff, opacity);
        self.cv.stroke(r, 4., if dark { 0xffffff } else { 0 }, 0.11);
        if !pressed {
            let [x, y, w, h] = r;
            self.cv.tint([x + 3., y + h - 1., w - 6., 1.], 0.5, 0, 0.12);
        }
    }
}
