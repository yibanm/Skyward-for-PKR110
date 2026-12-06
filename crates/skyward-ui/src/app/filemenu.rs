//! Menus stay over the manager or installer and share its current folder.
use super::*;
use std::path::Path;

impl App {
    pub(super) fn menu_folder(&self) -> String {
        match self.screen() {
            Screen::Choose(place) => {
                let base = match place {
                    Place::Storage => FileRoot::USER_PATH,
                    Place::UsbDrive => USB_DRIVE,
                    Place::VirtualSd => VIRTUAL_SD,
                };
                Path::new(base)
                    .join(&self.state.folder(self.screen()).path)
                    .to_string_lossy()
                    .into_owned()
            }
            _ => self.state.files.path.clone(),
        }
    }

    fn file_menu_rows(&self) -> Vec<(String, Action, bool)> {
        let s = &self.state;
        let l = s.lang;
        let row = |label: &str, action, selected| (label.to_string(), action, selected);
        match s.file_menu {
            Some(Screen::FileSort) => vec![
                row(
                    l.among("名称", "名稱", "Name"),
                    Action::SetFileSort(FileSort::Name),
                    s.file_sort == FileSort::Name,
                ),
                row(
                    l.among("大小", "大小", "Size"),
                    Action::SetFileSort(FileSort::Size),
                    s.file_sort == FileSort::Size,
                ),
                row(
                    l.among("修改时间", "修改時間", "Modified"),
                    Action::SetFileSort(FileSort::Modified),
                    s.file_sort == FileSort::Modified,
                ),
                row(
                    l.among("文件类型", "檔案類型", "File type"),
                    Action::SetFileSort(FileSort::Type),
                    s.file_sort == FileSort::Type,
                ),
                row(
                    if s.file_sort_descending {
                        l.among("降序 ↓", "降序 ↓", "Descending ↓")
                    } else {
                        l.among("升序 ↑", "升序 ↑", "Ascending ↑")
                    },
                    Action::ToggleFileSortDirection,
                    false,
                ),
            ],
            Some(Screen::FileRoot) => vec![
                row(
                    l.among("用户目录", "使用者目錄", "User folder"),
                    Action::SetFileRoot(FileRoot::User),
                    s.file_root == FileRoot::User,
                ),
                row(
                    l.among("系统根目录 /", "系統根目錄 /", "System root /"),
                    Action::SetFileRoot(FileRoot::System),
                    s.file_root == FileRoot::System,
                ),
            ],
            Some(_) => {
                let favorite = s
                    .file_favorites
                    .iter()
                    .any(|p| p.trim_end_matches('/') == self.menu_folder().trim_end_matches('/'));
                let rows = vec![
                    row(
                        l.among("切换目录", "切換目錄", "Location"),
                        Action::Open(Screen::FileRoot),
                        false,
                    ),
                    row(
                        l.among("排序方式", "排序方式", "Sort by"),
                        Action::Open(Screen::FileSort),
                        false,
                    ),
                    row(
                        if favorite {
                            l.among(
                                "取消收藏当前文件夹",
                                "取消收藏目前資料夾",
                                "Remove favourite",
                            )
                        } else {
                            l.among("收藏当前文件夹", "收藏目前資料夾", "Add favourite")
                        },
                        Action::ToggleFavorite,
                        favorite,
                    ),
                    row(
                        l.among("收藏夹", "收藏夾", "Favourites"),
                        Action::Open(Screen::FileFavorites),
                        false,
                    ),
                    row(
                        l.among("在此目录打开终端", "在此目錄開啟終端", "Open terminal here"),
                        Action::TerminalHere,
                        false,
                    ),
                ];
                rows
            }
            None => Vec::new(),
        }
    }

    /// Fixed screen coordinates, also used by read-only diagnostics.
    pub fn file_menu_hits(&self) -> Vec<Hit> {
        if self.state.file_menu.is_none() {
            return Vec::new();
        }
        let t = self.theme();
        let button = widgets::button_rect(&t);
        let w = t.m.dp(268.0).min(self.w as f32 - t.m.dp(32.0));
        let h = t.m.dp(46.0);
        let max_rows = ((self.h as f32 - button.y - button.h - t.m.dp(70.0)) / h).floor() as usize;
        self.file_menu_rows()
            .iter()
            .take(max_rows.max(1))
            .enumerate()
            .map(|(i, (_, action, _))| Hit {
                rect: Rect::new(
                    self.w as f32 - t.m.dp(16.0) - w,
                    button.y + button.h + t.m.dp(8.0) + i as f32 * h,
                    w,
                    h,
                ),
                action: *action,
            })
            .collect()
    }

    pub(super) fn paint_file_menu(&self, out: &mut Canvas, f: &Fonts) {
        let hits = self.file_menu_hits();
        if hits.is_empty() {
            return;
        }
        let t = self.theme();
        let m = t.m;
        let r = hits[0].rect;
        let height = hits.last().unwrap().rect.y + r.h - r.y;
        out.fill_round_rect(
            r.x - m.dp(2.0),
            r.y,
            r.w + m.dp(4.0),
            height + m.dp(4.0),
            m.dp(20.0),
            Rgba::rgb(0, 0, 0).with_alpha(24),
        );
        out.fill_round_rect(r.x, r.y, r.w, height, m.dp(18.0), t.pal.card);
        for ((label, action, selected), hit) in self.file_menu_rows().iter().zip(&hits) {
            let r = hit.rect;
            let star = matches!(action, Action::ToggleFavorite | Action::Open(Screen::FileFavorites));
            let text = if *selected && !star {
                format!("✓  {label}")
            } else {
                label.clone()
            };
            out.text(
                &f.body,
                &text,
                r.x + m.dp(if star { 42.0 } else { 18.0 }),
                r.y + r.h / 2.0 + f.body.cap(m.dp(14.0)) / 2.0,
                m.dp(14.0),
                t.pal.text,
                Some(r.w - m.dp(if star { 60.0 } else { 36.0 })),
            );
            if star {
                crate::icons::glyph(out, crate::icons::Icon::Star, r.x + m.dp(25.0), r.y + r.h / 2.0, m.dp(17.0), Rgba::rgb(233, 173, 32));
            }
        }
    }

    pub(super) fn file_menu_touch(&mut self, ev: Touch, now: u64) -> Option<Vec<Effect>> {
        self.state.file_menu?;
        match ev {
            Touch::Down(x, y) => {
                self.stir(now);
                if let Some(action) = self
                    .file_menu_hits()
                    .iter()
                    .find(|h| h.rect.contains(x, y))
                    .map(|h| h.action)
                {
                    self.drag = Drag::Press { x, y, action: Some(action), edge: None, at: now };
                } else {
                    self.drag = Drag::Held;
                    self.state.file_menu = None;
                    self.dirty = true;
                }
                Some(Vec::new())
            }
            Touch::Move(x, y) => {
                if let Drag::Press { x: start_x, y: start_y, .. } = self.drag {
                    let slop = self.theme().m.dp(8.0);
                    if (x - start_x).abs() > slop || (y - start_y).abs() > slop {
                        self.drag = Drag::Held;
                    }
                }
                Some(Vec::new())
            }
            Touch::Up => {
                let drag = std::mem::replace(&mut self.drag, Drag::Idle);
                Some(match drag {
                    Drag::Press { action: Some(action), .. } => self.act(action, now),
                    _ => Vec::new(),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    #[test]
    fn favourites_return_to_the_original_install_picker() {
        let mut app=App::new(Screen::Choose(Place::Storage),W,H,PPD);
        app.state.file_favorites.push(format!("{}/Download",FileRoot::USER_PATH.trim_end_matches('/')));
        app.act(Action::Open(Screen::FileFavorites),1000);
        assert_eq!(app.screen(),Screen::FileFavorites);
        assert_eq!(app.act(Action::OpenFavorite(0),1100),vec![Effect::ReadPlace(Place::Storage,"Download".into())]);
        assert_eq!(app.screen(),Screen::Choose(Place::Storage));
        assert!(app.state.file_menu.is_none());
    }

    #[test]
    fn menus_stay_over_both_lists_and_back_closes_them_first() {
        let (f, i) = (fonts(), info());
        for page in [Screen::Files, Screen::Choose(Place::Storage)] {
            let mut app = App::new(Screen::Home, W, H, PPD);
            app.open(page);
            app.frame(&f, &i);
            app.act(Action::Open(Screen::FileTools), 0);
            assert_eq!(app.screen(), page);
            app.act(Action::Open(Screen::FileSort), 0);
            assert!(!app.file_menu_hits().is_empty());
            app.act(Action::SetFileSort(FileSort::Size), 0);
            assert!(app.state.file_menu.is_none());
            assert_eq!(app.screen(), page);
            app.act(Action::Open(Screen::FileTools), 0);
            app.key(Key::Back, 1);
            assert_eq!(app.screen(), page);
            assert!(app.state.file_menu.is_none());
        }
    }

    #[test]
    fn menu_selects_on_release_and_dragging_cancels_the_selection() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Home, W, H, PPD);
        app.open(Screen::Files);
        app.frame(&f, &i);
        app.act(Action::Open(Screen::FileSort), 0);
        let hit = app.file_menu_hits().into_iter().find(|h| h.action == Action::SetFileSort(FileSort::Size)).unwrap();
        let (x, y) = hit.rect.centre();
        app.touch(Touch::Down(x, y), &f, 100);
        assert_ne!(app.state.file_sort, FileSort::Size);
        app.touch(Touch::Move(x, y + 50.0), &f, 150);
        app.touch(Touch::Up, &f, 200);
        assert_ne!(app.state.file_sort, FileSort::Size);
        assert!(app.state.file_menu.is_some());
        app.touch(Touch::Down(x, y), &f, 300);
        app.touch(Touch::Up, &f, 350);
        assert_eq!(app.state.file_sort, FileSort::Size);
        assert!(app.state.file_menu.is_none());
    }
}
