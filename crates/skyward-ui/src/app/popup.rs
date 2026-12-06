//! Shared Recovery confirmation and context menus, using the existing metrics.
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub title: String,
    pub message: String,
    pub actions: Vec<(String, Action, bool)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_dims_the_existing_page_without_replacing_it_with_transparent_gray() {
        let mut app = App::new(Screen::Settings, 540, 1188, 1.5);
        app.act(Action::AskResetSettings, 1000);
        let mut canvas = Canvas::new(540, 1188);
        canvas.clear(Rgba::rgb(100, 160, 200));
        app.paint_popup(&mut canvas, &crate::font::bundled());
        let pixel = &canvas.data[..4];
        assert_eq!(pixel[3], 255);
        assert!(pixel[0] > 0 && pixel[0] < 100);
        assert!(pixel[1] > pixel[0] && pixel[2] > pixel[1]);
    }

    #[test]
    fn mcp_menu_is_ready_on_release_and_exposes_only_host_actions() {
        use crate::app::testing::*;
        let (f, info) = (fonts(), info());
        for android in [false, true] {
            let mut app = App::new(Screen::Mcp, W, H, PPD);
            app.state.mcp_enabled = true;
            app.state.mcp_key = Secret("test-key-only".into());
            app.state.mcp_address = Some("http://127.0.0.1:12345/mcp".into());
            app.state.clipboard_system = android;
            tap_at(&mut app, &f, &info, Action::CopyMcpConfiguration, 1000);
            let hits = app.popup_hits();
            assert!(hits.iter().any(|h| h.action == Action::ExportMcpConfiguration));
            assert_eq!(hits.iter().any(|h| h.action == Action::ShareMcpConfiguration), android);
            let export = hits.iter().find(|h| h.action == Action::ExportMcpConfiguration).unwrap().rect.centre();
            app.touch(Touch::Down(export.0, export.1), &f, 1000);
            assert!(matches!(app.touch(Touch::Up, &f, 1000).as_slice(), [Effect::ExportMcpConfiguration(_)]));
        }
    }

    #[test]
    fn error_dialog_exports_both_logs_without_disclosing_the_current_key() {
        use crate::app::testing::*;
        let (f, info) = (fonts(), info());
        let mut app = App::new(Screen::Home, W, H, PPD);
        app.state.mcp_key = Secret("fixture-secret".into());
        app.state.logs = [false, false];
        app.report_error("failure with fixture-secret", 20);
        assert_eq!(app.state.diagnostic_error.as_deref(), Some("failure with [redacted]"));
        assert_eq!(tap_at(&mut app, &f, &info, Action::ExportDiagnosticLogs, 21),
            vec![Effect::ExportLogs { recovery: true, kernel: true, storage: false }]);
    }
}

impl App {
    pub(super) fn show_popup(&mut self, title: &str, message: &str, actions: Vec<(String, Action, bool)>, _now: u64) {
        self.row_press = None;
        self.state.popup = Some(Popup { title:title.into(), message:message.into(), actions });
        self.dirty = true;
    }

    fn popup_rect(&self) -> Rect {
        let t = self.theme(); let m = t.m;
        let popup = self.state.popup.as_ref().expect("popup exists");
        let height = m.dp(if popup.message.is_empty() { 64.0 } else { 112.0 + 20.0 * (popup.message.lines().count().min(3) - 1) as f32 } + popup.actions.len() as f32 * 50.0);
        Rect::new(m.margin, (self.h as f32-height)/2.0, self.w as f32-m.margin*2.0, height)
    }

    pub fn popup_hits(&self) -> Vec<Hit> {
        let Some(popup) = &self.state.popup else { return Vec::new(); };
        let m = self.theme().m; let r = self.popup_rect();
        let y = r.y + m.dp(if popup.message.is_empty() { 64.0 } else { 112.0 + 20.0 * (popup.message.lines().count().min(3) - 1) as f32 });
        popup.actions.iter().enumerate().map(|(i,(_, action,_))| Hit { rect: Rect::new(r.x,y+i as f32*m.dp(50.0),r.w,m.dp(50.0)), action:*action }).collect()
    }

    pub(super) fn popup_touch(&mut self, ev: Touch, now: u64) -> Option<Vec<Effect>> {
        self.state.popup.as_ref()?;
        match ev {
            Touch::Down(x,y) => {
                let action = self.popup_hits().iter().find(|h|h.rect.contains(x,y)).map(|h|h.action);
                if self.popup_rect().contains(x,y) { self.drag = Drag::Press { action, x, y, at:now, edge:None }; }
                else { self.state.popup = None; self.state.security.confirmation = None; self.drag = Drag::Held; }
            }
            Touch::Move(x,y) => {
                if let Drag::Press { x:start_x,y:start_y,.. } = self.drag {
                    if (x-start_x).hypot(y-start_y) > self.theme().m.dp(8.0) { self.drag = Drag::Held; }
                }
            }
            Touch::Up => {
                let action = match self.drag { Drag::Press {action,..} => action, _ => None };
                self.drag = Drag::Idle;
                if let Some(action) = action { self.state.popup = None; self.dirty = true; return Some(self.act(action, now)); }
            }
        }
        self.stir(now); self.dirty = true; Some(Vec::new())
    }

    pub(super) fn paint_popup(&self, out:&mut Canvas, f:&Fonts) {
        let Some(popup) = &self.state.popup else { return; };
        let t=self.theme();let m=t.m;let r=self.popup_rect();
        // Menus appear immediately, with no animation frames on Recovery.
        out.dim(0.66);
        out.fill_round_rect(r.x,r.y,r.w,r.h,m.card_radius,t.pal.card);
        out.text_center_in(&f.heading,&popup.title,r.centre().0,r.y+m.dp(31.0),m.row_title_px,t.pal.text,r.w-2.0*m.inner);
        for (line, text) in popup.message.lines().take(3).enumerate() {
            out.text_center_in(&f.body, text, r.centre().0, r.y + m.dp(73.0 + line as f32 * 20.0), m.sub_px, t.pal.value, r.w - 2.0 * m.inner);
        }
        for ((label,_,danger),hit) in popup.actions.iter().zip(self.popup_hits()) {
            let y=hit.rect.y;
            out.fill_rect(r.x+m.inner,y,r.w-m.inner*2.0,m.dp(0.5),t.pal.chevron.with_alpha(45));
            out.text_center(&f.body,label,r.centre().0,y+hit.rect.h/2.0+f.body.cap(m.row_title_px)/2.0,m.row_title_px,if *danger {t.pal.danger} else {t.pal.accent});
        }
    }

    pub(super) fn ask_forget_wifi(&mut self, disable:bool, now:u64) {
        let l=self.state.lang;
        self.show_popup(l.among("清除 Wi-Fi 密码？","清除 Wi-Fi 密碼？","Clear saved Wi-Fi?"),l.among("已保存的网络密码将被删除","已儲存的網路密碼將被刪除","Saved network passwords will be deleted"),vec![
            (l.among("取消","取消","Cancel").into(),Action::ClosePopup,false),
            (l.among("清除","清除","Clear").into(),if disable {Action::ConfirmDisableRememberWlan} else {Action::ConfirmForgetWlan},true)
        ],now);
    }

    pub(super) fn backup_menu(&mut self,i:usize,now:u64) {
        if i>=self.state.backups.len() {return;}
        let l=self.state.lang;
        let mut actions=Vec::new();
        if self.state.clipboard_system {
            actions.push((l.among("分享备份","分享備份","Share backup").into(),Action::ShareBackup(i),false));
        }
        actions.extend([
            (l.among("删除备份","刪除備份","Delete backup").into(),Action::AskDeleteBackup(i),true),
            (l.among("取消","取消","Cancel").into(),Action::ClosePopup,false)
        ]);
        self.show_popup(l.among("备份操作","備份操作","Backup options"),"",actions,now);
    }
}
