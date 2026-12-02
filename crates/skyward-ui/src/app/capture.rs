//! Floating screenshot and GIF controls, kept out of captured frames.

use super::*;

impl App {
    fn capture_ball(&self) -> Rect {
        let m = self.theme().m;
        let size = m.dp(56.0);
        let bottom = self.h as f32 - if self.state.navigation_buttons { m.dp(72.0) } else { m.dp(24.0) };
        let x = (self.state.screenshot_ball_x * self.w as f32).clamp(size / 2.0 + m.dp(12.0), self.w as f32 - size / 2.0 - m.dp(12.0));
        let y = (self.state.screenshot_ball_y * self.h as f32).clamp(m.dp(110.0), bottom - size / 2.0);
        Rect::new(x - size / 2.0, y - size / 2.0, size, size)
    }

    fn capture_delete_zone(&self) -> Rect {
        let m = self.theme().m;
        Rect::new(0.0, self.h as f32 - m.dp(144.0), self.w as f32, m.dp(144.0))
    }

    fn capture_menu_rect(&self) -> Rect {
        let m = self.theme().m;
        let ball = self.capture_ball();
        let width = m.dp(184.0);
        let x = (ball.x + ball.w - width).clamp(m.dp(12.0), self.w as f32 - width - m.dp(12.0));
        let y = (ball.y - m.dp(116.0)).max(m.dp(104.0));
        Rect::new(x, y, width, m.dp(104.0))
    }

    /// Capture input is handled before any underlying page or navigation.
    pub(super) fn capture_touch(&mut self, ev: Touch, now: u64) -> Option<Vec<Effect>> {
        if !self.state.screenshot_ball {
            return None;
        }
        match ev {
            Touch::Down(x, y) => {
                let ball = self.capture_ball();
                if ball.contains(x, y) {
                    self.stir(now);
                    self.drag = Drag::Capture { x, y, at: now, moving: false };
                    self.dirty = true;
                    return Some(Vec::new());
                }
                if self.state.capture_menu {
                    let menu = self.capture_menu_rect();
                    self.state.capture_menu = false;
                    self.dirty = true;
                    self.drag = Drag::Held;
                    if menu.contains(x, y) {
                        let action = if y < menu.y + menu.h / 2.0 { Action::CaptureScreenshot } else { Action::CaptureGif };
                        return Some(self.act(action, now));
                    }
                    return Some(Vec::new());
                }
            }
            Touch::Move(x, y) => {
                if let Drag::Capture { x: start_x, y: start_y, at, moving } = self.drag {
                    let moving = moving || now.saturating_sub(at) >= 350;
                    if moving {
                        let m = self.theme().m;
                        self.state.screenshot_ball_x = x.clamp(m.dp(40.0), self.w as f32 - m.dp(40.0)) / self.w as f32;
                        self.state.screenshot_ball_y = y.clamp(m.dp(110.0), self.h as f32 - m.dp(28.0)) / self.h as f32;
                        self.state.capture_menu = false;
                    }
                    self.drag = Drag::Capture { x: if moving { x } else { start_x }, y: if moving { y } else { start_y }, at, moving };
                    self.stir(now);
                    self.dirty = true;
                    return Some(Vec::new());
                }
            }
            Touch::Up => {
                if let Drag::Capture { x, y, at, moving } = self.drag {
                    self.drag = Drag::Idle;
                    self.dirty = true;
                    if moving {
                        if self.capture_delete_zone().contains(x, y) {
                            self.state.screenshot_ball = false;
                            self.state.capture_menu = false;
                            return Some(if self.state.gif_recording { vec![Effect::RecordGif(false)] } else { Vec::new() });
                        }
                        let ball = self.capture_ball();
                        self.state.screenshot_ball_x = ball.centre().0 / self.w as f32;
                        self.state.screenshot_ball_y = ball.centre().1 / self.h as f32;
                    } else if now.saturating_sub(at) < 350 {
                        return Some(self.act(Action::CaptureMenu, now));
                    }
                    return Some(Vec::new());
                }
            }
        }
        None
    }

    pub(super) fn paint_capture(&self, out: &mut Canvas, f: &Fonts) {
        if !self.state.screenshot_ball || self.charge_shown() {
            return;
        }
        let t = self.theme();
        let m = t.m;
        let white = Rgba::rgb(255, 255, 255);
        if let Drag::Capture { x, y, moving: true, .. } = self.drag {
            let zone = self.capture_delete_zone();
            let active = zone.contains(x, y);
            out.fill_rect(zone.x, zone.y, zone.w, zone.h, Rgba::rgb(210, 35, 48).with_alpha(if active { 215 } else { 160 }));
            let (cx, cy) = (self.w as f32 / 2.0, zone.y + m.dp(42.0));
            crate::icons::glyph(out, crate::icons::Icon::Wipe, cx, cy, m.dp(28.0), white);
            out.text_center(&f.body, self.state.lang.among("松手关闭", "鬆手關閉", "Release to remove"), cx, cy + m.dp(35.0), m.sub_px, white);
        }
        let r = self.capture_ball();
        let (cx, cy) = r.centre();
        out.fill_circle(cx, cy, r.w / 2.0, Rgba::rgb(20, 103, 224));
        let sw = m.dp(2.0);
        let (left, right, top, bottom) = (cx - m.dp(12.0), cx + m.dp(12.0), cy - m.dp(8.0), cy + m.dp(10.0));
        for (x0, y0, x1, y1) in [(left, top, right, top), (left, bottom, right, bottom), (left, top, left, bottom), (right, top, right, bottom)] {
            out.line(x0, y0, x1, y1, sw, white);
        }
        out.stroke_circle(cx, cy + m.dp(1.0), m.dp(5.0), sw, white);
        out.line(cx - m.dp(5.0), top - m.dp(3.0), cx + m.dp(5.0), top - m.dp(3.0), sw, white);
        if self.state.gif_recording {
            out.fill_circle(cx + m.dp(18.0), cy - m.dp(18.0), m.dp(7.0), Rgba::rgb(235, 40, 55));
        }
        if self.state.capture_menu {
            let menu = self.capture_menu_rect();
            out.fill_round_rect(menu.x, menu.y, menu.w, menu.h, m.dp(16.0), t.pal.card);
            let labels = [self.state.lang.among("截屏", "截圖", "Screenshot"), if self.state.gif_recording { self.state.lang.among("结束 GIF 录制", "結束 GIF 錄製", "Stop GIF") } else { self.state.lang.among("录制 GIF · 10 帧/秒", "錄製 GIF · 10 幀/秒", "Record GIF · 10 fps") }];
            for (i, label) in labels.iter().enumerate() {
                out.text_center(&f.heading, label, menu.centre().0, menu.y + menu.h * (0.25 + i as f32 * 0.5), m.row_title_px, t.pal.text);
            }
            out.fill_rect(menu.x + m.inner, menu.y + menu.h / 2.0, menu.w - m.inner * 2.0, m.dp(0.5), t.pal.chevron.with_alpha(65));
        }
    }

    /// Compose a clean capture while retaining the shortcut on the panel.
    pub fn compose_capture(&mut self, out: &mut Canvas, f: &Fonts, info: &DeviceInfo, clock: &str, now: u64) {
        let enabled = self.state.screenshot_ball;
        self.state.screenshot_ball = false;
        self.compose(out, f, info, clock, now);
        self.state.screenshot_ball = enabled;
        self.dirty = true;
    }

    pub fn gif_recording(&mut self, recording: bool) {
        self.state.gif_recording = recording;
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    #[test]
    fn the_capture_ball_opens_both_actions_and_dragging_to_remove_disables_it() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Home, W, H, PPD);
        app.state.screenshot_ball = true;
        app.frame(&f, &i);
        let (x, y) = app.capture_ball().centre();
        app.touch(Touch::Down(x, y), &f, 1000);
        app.touch(Touch::Up, &f, 1050);
        assert!(app.state.capture_menu);
        let menu = app.capture_menu_rect();
        assert_eq!(app.touch(Touch::Down(menu.centre().0, menu.y + menu.h * 0.75), &f, 1100), vec![Effect::RecordGif(true)]);
        assert!(!app.state.capture_menu);
        app.touch(Touch::Up, &f, 1150);
        app.touch(Touch::Down(x, y), &f, 2000);
        app.touch(Touch::Move(x, H as f32 - 50.0), &f, 2400);
        app.touch(Touch::Up, &f, 2450);
        assert!(!app.state.screenshot_ball);
        assert_eq!(app.screen(), Screen::Home);
    }

    #[test]
    fn capturing_hides_the_floating_controls_and_preserves_the_setting() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Home, W, H, PPD);
        app.state.screenshot_ball = true;
        app.state.capture_menu = true;
        let mut visible = Canvas::new(W, H);
        app.compose(&mut visible, &f, &i, "12:00", 0);
        let mut captured = Canvas::new(W, H);
        app.compose_capture(&mut captured, &f, &i, "12:00", 0);
        let ball = app.capture_ball();
        let (x, y) = ball.centre();
        let at = ((y as u32 * W + x as u32) * 4) as usize;
        assert_ne!(visible.data[at..at + 4], captured.data[at..at + 4]);
        assert!(app.state.screenshot_ball && app.state.capture_menu);
    }
}
