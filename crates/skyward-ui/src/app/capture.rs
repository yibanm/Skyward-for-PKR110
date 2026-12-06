//! Floating screenshot and GIF controls, kept out of captured frames.

use super::*;

fn pop_level(ms:u64)->f32 {
    if ms>=650 {return 1.0;}
    let seconds=ms as f32/1000.0;
    1.0-(-10.0*seconds).exp()*((14.0*seconds).cos()+(10.0/14.0)*(14.0*seconds).sin())
}

impl App {
    fn capture_controls_available(&self) -> bool {
        self.state.popup.is_none()
            && self.state.file_menu.is_none()
            && !self.shade_shown()
            && !self.charge_shown()
            && !matches!(self.screen(), Screen::Decrypt | Screen::OperationPassword |
                Screen::McpEdit | Screen::WlanPassword | Screen::WlanAdd)
    }

    pub(super) fn tick_capture(&mut self,now:u64) {
        if self.state.capture_ball_seen!=self.state.screenshot_ball {
            self.state.capture_ball_seen=self.state.screenshot_ball;
            self.state.capture_ball_transition=Some((now,self.state.screenshot_ball));
        }
        if let Some((at, _)) = self.state.capture_ball_transition {
            self.dirty = true;
            if now.saturating_sub(at) >= 650 {
                self.state.capture_ball_transition = None;
            }
        }
    }
    pub fn capture_progress(&self,now:u64)->(f32,f32) {
        let level=|state:bool,transition:Option<(u64,bool)>| match transition {
            Some((at,on))=> {let q=pop_level(now.saturating_sub(at));if on {q} else {(1.0-q).clamp(0.0,1.0)}},
            None=>if state {1.0} else {0.0},
        };
        (level(self.state.screenshot_ball,self.state.capture_ball_transition), if self.state.capture_menu { 1.0 } else { 0.0 })
    }

    /// The actual floating controls, in screen coordinates for diagnostics.
    pub fn capture_hits(&self) -> Vec<Hit> {
        if !self.state.screenshot_ball || !self.capture_controls_available() {
            return Vec::new();
        }
        let mut hits = vec![Hit { rect: self.capture_ball(), action: Action::CaptureMenu }];
        if self.state.capture_menu {
            let menu = self.capture_menu_rect();
            for (index, action) in [Action::CaptureScreenshot, Action::CaptureGif].into_iter().enumerate() {
                hits.push(Hit { rect: Rect::new(menu.x, menu.y + index as f32 * menu.h / 2.0, menu.w, menu.h / 2.0), action });
            }
        }
        hits
    }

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
        if !self.state.screenshot_ball || !self.capture_controls_available() {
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
                    self.dirty = true;
                    self.drag = Drag::Held;
                    if menu.contains(x, y) {
                        let action = if y < menu.y + menu.h / 2.0 { Action::CaptureScreenshot } else { Action::CaptureGif };
                        self.drag = Drag::CaptureMenu { x, y, action };
                    } else {
                        self.state.capture_menu = false;
                    }
                    return Some(Vec::new());
                }
            }
            Touch::Move(x, y) => {
                if let Drag::CaptureMenu { x: start_x, y: start_y, .. } = self.drag {
                    if (x - start_x).abs() > self.theme().m.dp(8.0) || (y - start_y).abs() > self.theme().m.dp(8.0) {
                        self.drag = Drag::Held;
                    }
                    return Some(Vec::new());
                }
                if let Drag::Capture { x: start_x, y: start_y, at, moving } = self.drag {
                    let slop = self.theme().m.dp(8.0);
                    let moving = moving || (x - start_x).hypot(y - start_y) > slop || now.saturating_sub(at) >= 350;
                    if moving {
                        let m = self.theme().m;
                        let (cx, cy) = self.capture_ball().centre();
                        self.state.screenshot_ball_x = (cx + x - start_x).clamp(m.dp(40.0), self.w as f32 - m.dp(40.0)) / self.w as f32;
                        self.state.screenshot_ball_y = (cy + y - start_y).clamp(m.dp(110.0), self.h as f32 - m.dp(28.0)) / self.h as f32;
                        self.state.capture_menu = false;
                    }
                    self.drag = Drag::Capture { x: if moving { x } else { start_x }, y: if moving { y } else { start_y }, at, moving };
                    self.stir(now);
                    self.dirty = true;
                    return Some(Vec::new());
                }
            }
            Touch::Up => {
                if let Drag::CaptureMenu { action, .. } = self.drag {
                    self.drag = Drag::Idle;
                    return Some(self.act(action, now));
                }
                if self.state.capture_menu && matches!(self.drag, Drag::Held) {
                    self.drag = Drag::Idle;
                    return Some(Vec::new());
                }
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

    pub(super) fn paint_capture(&self, out: &mut Canvas, f: &Fonts,now:u64) {
        let (ball_level, _) = self.capture_progress(now);
        if ball_level<=0.001 || self.state.capture_hidden_for_export || !self.capture_controls_available() {
            return;
        }
        let t = self.theme();
        let m = t.m;
        let white = Rgba::rgb(255, 255, 255).with_alpha((ball_level.clamp(0.0,1.0)*255.0) as u8);
        if let Drag::Capture { x, y, moving: true, .. } = self.drag {
            let zone = self.capture_delete_zone();
            let active = zone.contains(x, y);
            out.fill_rect(zone.x, zone.y, zone.w, zone.h, Rgba::rgb(210, 35, 48).with_alpha(if active { 215 } else { 160 }));
            let (cx, cy) = (self.w as f32 / 2.0, zone.y + m.dp(42.0));
            crate::icons::glyph(out, crate::icons::Icon::Wipe, cx, cy, m.dp(28.0), white);
            out.text_center(&f.body, self.state.lang.among("松手关闭", "鬆手關閉", "Release to remove"), cx, cy + m.dp(35.0), m.sub_px, white);
        }
        let r = self.capture_ball();
        let (base_x, cy) = r.centre();
        let direction=if base_x>self.w as f32/2.0 {1.0} else {-1.0};
        let cx=base_x+direction*m.dp(45.0)*(1.0-ball_level);
        out.fill_circle(cx, cy, r.w / 2.0*ball_level.max(0.0), t.pal.accent.with_alpha((ball_level.clamp(0.0,1.0)*255.0) as u8));
        let scale=ball_level.max(0.0);
        let sw = m.dp(2.0)*scale;
        let (left, right, top, bottom) = (cx - m.dp(12.0)*scale, cx + m.dp(12.0)*scale, cy - m.dp(8.0)*scale, cy + m.dp(10.0)*scale);
        for (x0, y0, x1, y1) in [(left, top, right, top), (left, bottom, right, bottom), (left, top, left, bottom), (right, top, right, bottom)] {
            out.line(x0, y0, x1, y1, sw, white);
        }
        out.stroke_circle(cx, cy + m.dp(1.0)*scale, m.dp(5.0)*scale, sw, white);
        out.line(cx - m.dp(5.0)*scale, top - m.dp(3.0)*scale, cx + m.dp(5.0)*scale, top - m.dp(3.0)*scale, sw, white);
        if self.state.gif_recording {
            out.fill_circle(cx + m.dp(18.0), cy - m.dp(18.0), m.dp(7.0), Rgba::rgb(235, 40, 55));
        }
        if self.state.capture_menu {
            let menu = self.capture_menu_rect();
            out.fill_round_rect(menu.x, menu.y + m.dp(2.0), menu.w, menu.h, m.card_radius, Rgba::rgb(0,0,0).with_alpha(20));
            out.fill_round_rect(menu.x, menu.y, menu.w, menu.h, m.card_radius, t.pal.card);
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
        self.state.capture_hidden_for_export=true;
        self.state.screenshot_ball = false;
        self.compose(out, f, info, clock, now);
        self.state.screenshot_ball = enabled;
        self.state.capture_hidden_for_export=false;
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
    fn a_fast_drag_moves_the_ball_without_opening_the_menu() {
        let f = fonts();
        let mut app = App::new(Screen::Home, W, H, PPD);
        let (x, y) = app.capture_ball().centre();
        app.touch(Touch::Down(x + 10.0, y), &f, 1000);
        app.touch(Touch::Move(x - 90.0, y + 80.0), &f, 1016);
        app.touch(Touch::Up, &f, 1032);
        let (end_x, end_y) = app.capture_ball().centre();
        assert!((end_x - (x - 100.0)).abs() < 1.0);
        assert!((end_y - (y + 80.0)).abs() < 1.0);
        assert!(!app.state.capture_menu);
        assert!(app.state.screenshot_ball);
    }

    #[test]
    fn tap_jitter_still_opens_the_menu_and_cancel_does_not() {
        let f = fonts();
        let mut app = App::new(Screen::Home, W, H, PPD);
        let (x, y) = app.capture_ball().centre();
        app.touch(Touch::Down(x, y), &f, 1000);
        app.touch(Touch::Move(x + 2.0, y + 2.0), &f, 1010);
        app.touch(Touch::Up, &f, 1020);
        assert!(app.state.capture_menu);
        let menu = app.capture_menu_rect();
        let mut first = Canvas::new(W, H);
        app.paint_capture(&mut first, &f, 1020);
        let mut later = Canvas::new(W, H);
        for when in [1036, 1080, 1260, 1700] {
            app.dirty = false;
            app.tick_capture(when);
            assert!(!app.dirty, "an open menu must not schedule animation frames");
            later.clear(Rgba::rgb(0, 0, 0).with_alpha(0));
            app.paint_capture(&mut later, &f, when);
            assert!(first.data == later.data, "the first displayed menu must already be complete");
        }
        // Sample the card interior, clear of the translucent centre divider.
        let at = (((menu.y + menu.h * 0.37) as u32 * W + menu.centre().0 as u32) * 4 + 3) as usize;
        assert_eq!(first.data[at], 255);
        app.state.capture_menu = false;
        app.touch(Touch::Down(x, y), &f, 2000);
        app.cancel_touch();
        app.touch(Touch::Up, &f, 2020);
        assert!(!app.state.capture_menu);
    }

    #[test]
    fn capture_menu_drag_out_cancels_without_starting_a_recording() {
        let f = fonts();
        let mut app = App::new(Screen::Home, W, H, PPD);
        app.state.screenshot_ball = true;
        app.state.capture_menu = true;
        let r = app.capture_menu_rect();
        let (x,y) = (r.centre().0,r.y+r.h*0.75);
        assert!(app.touch(Touch::Down(x,y),&f,1000).is_empty());
        assert!(app.touch(Touch::Move(x-r.w,y),&f,1050).is_empty());
        assert!(app.touch(Touch::Up,&f,1100).is_empty());
        assert!(app.state.capture_menu);
        assert!(!app.state.gif_recording);
    }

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
        assert!(app.touch(Touch::Down(menu.centre().0, menu.y + menu.h * 0.75), &f, 1100).is_empty());
        assert_eq!(app.touch(Touch::Up, &f, 1150), vec![Effect::RecordGif(true)]);
        assert!(!app.state.capture_menu);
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
