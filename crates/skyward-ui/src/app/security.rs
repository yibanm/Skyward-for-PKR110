//! Every authorization is bound to the exact operation and consumed once.
use super::*;
use crate::operation_lock::PasswordRecord;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PasswordFlow { #[default] New, Repeat, Change, Disable, Authorize }

#[derive(Clone, Debug, PartialEq)]
pub enum GuardedOperation { Action(Action), Confirm(Confirm), Effect(Effect) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OperationSecurity {
    pub record: Option<PasswordRecord>,
    pub storage_error: Option<String>,
    pub flow: PasswordFlow,
    pub input: Secret,
    pub show_input: bool,
    pub first: Secret,
    pub error: Option<String>,
    pub pending: Option<Box<GuardedOperation>>,
    pub confirmation: Option<Box<GuardedOperation>>,
    pub confirmation_dispatching: bool,
    pub saving: bool,
    pub resetting: bool,
    pub attempts: u8,
    pub retry_at: u64,
    pub dispatching: bool,
    pub grants: Vec<Effect>,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn locked() -> App {
        static RECORD:std::sync::OnceLock<PasswordRecord>=std::sync::OnceLock::new();
        let record=RECORD.get_or_init(||PasswordRecord::create("123456").unwrap()).clone();
        let mut app=App::new(Screen::Home,540,1188,1.5);
        app.load_operation_password(Ok(Some(record)));app
    }
    #[test]
    fn disabling_optional_confirmation_preserves_password_and_destructive_guards() {
        let mut app=locked(); app.state.confirm_operations=false;
        assert!(!app.guard_confirmation(GuardedOperation::Action(Action::MountToggle(0)),1));
        assert!(app.guard_confirmation(GuardedOperation::Confirm(Confirm::Wipe),2));
        app.state.security.confirmation=None; app.state.popup=None;
        assert!(app.authorize_effect(Effect::Wipe(vec![Wipe::Logs]),3).is_none());
        assert_eq!(app.screen(),Screen::OperationPassword);
        assert!(!app.settings().confirm_operations);
        let old: Settings=serde_json::from_str("{}").unwrap(); assert!(old.confirm_operations);
    }

    #[test]
    fn authorization_is_for_one_exact_operation_and_never_for_the_next_one() {
        let mut app=locked();
        let operation=Effect::Wipe(vec![Wipe::Logs]);
        assert!(app.authorize_effect(operation.clone(),1000).is_none());
        assert_eq!(app.screen(),Screen::OperationPassword);
        app.state.security.input=Secret("wrong-data-password".into());
        assert!(app.password_enter(1100).is_empty());
        assert!(app.state.security.grants.is_empty());
        app.state.security.input=Secret("123456".into());
        let effects=app.password_enter(1200);
        assert_eq!(effects,vec![operation.clone()]);
        assert_eq!(app.authorize_effect(operation.clone(),1300),Some(operation.clone()));
        assert!(app.authorize_effect(operation,1400).is_none());
    }
    #[test]
    fn cancelling_password_does_not_execute_the_queued_action() {
        let mut app=locked();
        assert!(app.act(Action::RebootTo(Target::System),1000).is_empty());
        assert!(app.state.security.confirmation.is_some());
        assert!(app.act(Action::ConfirmDestructive,1001).is_empty());
        assert_eq!(app.screen(),Screen::OperationPassword);
        app.state.security.input=Secret("do-not-retain-this".into());
        app.back(1100);
        assert!(app.state.security.pending.is_none());
        assert!(app.state.security.input.0.is_empty());
        assert!(app.state.security.grants.is_empty());
        assert_eq!(app.screen(),Screen::Home);
    }
    #[test]
    fn unreadable_storage_blocks_operations_instead_of_disabling_the_lock() {
        let mut app=App::new(Screen::Home,540,1188,1.5);
        app.load_operation_password(Err("unreadable metadata".into()));
        assert!(app.authorize_effect(Effect::FactoryReset,1000).is_none());
        assert!(app.act(Action::MountToggle(0),1100).is_empty());
    }
    #[test]
    fn repeated_password_must_match_and_failed_save_does_not_enable_it() {
        let mut app=App::new(Screen::Home,540,1188,1.5);
        app.configure_password(false);
        app.state.security.input=Secret("654321".into());
        assert!(app.password_enter(1000).is_empty());
        app.state.security.input=Secret("not-the-same-password".into());
        assert!(app.password_enter(1100).is_empty());
        assert!(app.state.security.record.is_none());
        app.state.security.input=Secret("654321".into());
        let effects=app.password_enter(1200);
        let Effect::SaveOperationPassword(record)=effects[0].clone() else {panic!("must request durable save")};
        app.operation_password_saved(record,Err("disk full".into()),1300);
        assert!(app.state.security.record.is_none());
        assert!(!app.state.security.saving);
        assert!(app.state.security.error.as_ref().unwrap().contains("disk full"));
    }

    #[test]
    fn six_digit_input_masks_each_step_and_returns_only_after_save() {
        let mut app=App::new(Screen::OperationSecurity,540,1188,1.5);
        app.configure_password(false);
        for ch in "a0012347".chars() { app.act(Action::Type(Cap::Char(ch)),1000); }
        assert_eq!(app.state.security.input.0,"001234");
        app.act(Action::ToggleOperationPasswordVisibility,1010);
        assert!(app.state.security.show_input);
        app.password_enter(1020);
        assert_eq!(app.state.security.flow,PasswordFlow::Repeat);
        assert!(!app.state.security.show_input);
        for ch in "001234".chars() { app.act(Action::Type(Cap::Char(ch)),1030); }
        let effects=app.password_enter(1040);
        assert_eq!(app.screen(),Screen::OperationPassword);
        assert!(app.state.security.saving);
        let Effect::SaveOperationPassword(record)=effects[0].clone() else {panic!("durable save required")};
        app.operation_password_saved(record,Ok(()),1050);
        assert_eq!(app.screen(),Screen::OperationSecurity);
        assert!(app.state.security.record.is_some());
        assert!(app.state.security.input.0.is_empty());
        assert!(!app.state.security.show_input);
    }

    #[test]
    fn forgot_password_is_offered_only_for_an_existing_credential_being_verified() {
        let mut app = locked();
        for flow in [PasswordFlow::New, PasswordFlow::Repeat, PasswordFlow::Change, PasswordFlow::Disable, PasswordFlow::Authorize] {
            app.state.security.flow = flow;
            assert_eq!(app.offers_forgot_operation_password(), matches!(flow, PasswordFlow::Change | PasswordFlow::Disable | PasswordFlow::Authorize));
        }
        app.load_operation_password(Ok(None));
        assert!(!app.offers_forgot_operation_password());
        let before = app.screen();
        app.act(Action::ForgotOperationPassword, 1000);
        assert_eq!(app.screen(), before);
    }

    #[test]
    fn forgot_password_opens_settings_and_cancels_the_pending_operation_without_resetting() {
        let mut app = locked();
        assert!(app.authorize_effect(Effect::FactoryReset, 1000).is_none());
        app.state.security.input = Secret("123".into());
        let effects = app.act(Action::ForgotOperationPassword, 1100);
        assert!(effects.is_empty());
        assert_eq!(app.screen(), Screen::Settings);
        assert!(app.state.security.record.is_some());
        assert!(app.state.security.pending.is_none());
        assert!(app.state.security.input.0.is_empty());
        assert!(app.state.security.grants.is_empty());
    }

    #[test]
    fn settings_reset_requires_confirmation_and_retains_the_lock_when_persistence_fails() {
        let mut app = locked();
        app.open(Screen::Settings);
        app.state.dark = true;
        assert!(app.act(Action::AskResetSettings, 1000).is_empty());
        assert!(app.state.popup.is_some());
        app.act(Action::ClosePopup, 1100);
        assert!(app.state.security.record.is_some() && app.state.dark);
        let effects = app.act(Action::ConfirmResetSettings, 1200);
        assert_eq!(effects, vec![Effect::ResetSettings]);
        assert!(app.state.security.record.is_some());
        app.settings_reset(Err("disk full".into()), 1300);
        assert!(app.state.security.record.is_some() && app.state.dark);
        assert!(!app.state.security.resetting);
    }

    #[test]
    fn successful_settings_reset_clears_credentials_and_restores_defaults_without_wiping_data() {
        let mut app = locked();
        app.open(Screen::Settings);
        app.state.data = Data::Open;
        app.state.dark = true;
        app.state.brightness = 0.8;
        app.state.screenshot_ball = false;
        app.state.mcp_enabled = true;
        app.state.mcp_key = Secret("fixture-connection-key".into());
        app.state.file_favorites.push("/storage/emulated/0".into());
        app.settings_reset(Ok(()), 1000);
        assert_eq!(app.state.data, Data::Open);
        assert_eq!(app.screen(), Screen::Settings);
        assert!(!app.state.dark && app.state.screenshot_ball);
        assert!((app.state.brightness - 0.1).abs() < 0.001);
        assert!(app.state.security.record.is_none());
        assert!(app.state.mcp_key.0.is_empty() && !app.state.mcp_enabled);
        assert!(app.state.file_favorites.is_empty());
    }

    #[test]
    fn clearing_operation_password_requires_confirmation_before_old_password_verification() {
        let mut app = locked();
        app.open(Screen::OperationSecurity);
        assert!(app.act(Action::DisableOperationPassword, 1000).is_empty());
        assert_eq!(app.screen(), Screen::OperationSecurity);
        assert!(app.state.popup.is_some() && app.state.security.record.is_some());
        app.act(Action::ClosePopup, 1100);
        assert!(app.act(Action::ConfirmDestructive, 1200).is_empty());
        assert_eq!(app.screen(), Screen::OperationSecurity);
        app.act(Action::DisableOperationPassword, 1300);
        app.act(Action::ConfirmDestructive, 1400);
        assert_eq!(app.screen(), Screen::OperationPassword);
        assert_eq!(app.state.security.flow, PasswordFlow::Disable);
        assert!(app.state.security.record.is_some());
        app.state.security.input = Secret("123456".into());
        assert_eq!(app.password_enter(1500), vec![Effect::SaveOperationPassword(None)]);
        assert!(app.state.security.record.is_some());
        app.operation_password_saved(None, Ok(()), 1600);
        assert!(app.state.security.record.is_none());
    }

    #[test]
    fn saved_unlock_password_is_not_cleared_when_the_confirmation_is_cancelled() {
        let mut app = App::new(Screen::Settings, 540, 1188, 1.5);
        app.state.keep_lock = true;
        app.state.kept_lock = true;
        assert!(app.act(Action::ForgetKept, 1000).is_empty());
        assert!(app.state.keep_lock && app.state.kept_lock && app.state.popup.is_some());
        app.act(Action::ClosePopup, 1100);
        assert!(app.state.keep_lock && app.state.kept_lock);
        app.act(Action::ForgetKept, 1200);
        assert_eq!(app.act(Action::ConfirmDestructive, 1300), vec![Effect::ForgetSecret]);
        assert!(!app.state.keep_lock);
    }

    #[test]
    fn destructive_swipe_still_waits_for_an_explicit_popup_confirmation() {
        let mut app = App::new(Screen::Wipe, 540, 1188, 1.5);
        app.state.wipe.fill(true);
        assert!(app.confirmed(Confirm::Wipe, 1000).is_empty());
        assert!(app.state.popup.is_some());
        app.act(Action::ClosePopup, 1100);
        assert!(app.act(Action::ConfirmDestructive, 1200).is_empty());
        assert!(app.confirmed(Confirm::Wipe, 1300).is_empty());
        assert!(matches!(app.act(Action::ConfirmDestructive, 1400).as_slice(), [Effect::Wipe(_)]));
    }

    #[test]
    fn mount_confirmation_keeps_the_same_partition_after_a_list_refresh() {
        let mut app = App::new(Screen::Mount, 540, 1188, 1.5);
        let row = |base: &str| MountRow { base: base.into(), point: format!("/{base}"), mounted: false, holders: Vec::new() };
        app.set_mounts(Ok(vec![row("system"), row("vendor")]));
        assert!(app.act(Action::MountToggle(0), 1000).is_empty());
        app.set_mounts(Ok(vec![row("vendor"), row("system")]));
        assert_eq!(app.act(Action::ConfirmDestructive, 1100), vec![Effect::Mount("system".into())]);
    }

    #[test]
    fn terminal_paste_with_newline_waits_for_confirmation_and_cancel_is_inert() {
        let mut app = App::new(Screen::Terminal, 540, 1188, 1.5);
        app.state.clipboard = Secret("echo preview\n".into());
        assert!(app.act(Action::PasteClipboard, 1000).is_empty());
        assert!(app.state.security.confirmation.is_some());
        app.act(Action::ClosePopup, 1100);
        assert!(app.act(Action::ConfirmDestructive, 1200).is_empty());
        app.act(Action::PasteClipboard, 1300);
        assert_eq!(app.act(Action::ConfirmDestructive, 1400), vec![Effect::TermInput(b"echo preview\n".to_vec())]);
    }
}

impl Effect {
    pub fn requires_operation_password(&self) -> bool {
        matches!(self,
            Effect::ConfigureMcp {..} | Effect::ShareBackup {..} | Effect::Reboot(_) | Effect::SetSlot(_) | Effect::SwitchSystem(_) | Effect::RemoveSystem |
            Effect::InstallSystem {..} | Effect::InstallModule {..} | Effect::DisableModules | Effect::UpdateSkyward(_) | Effect::Mount(_) | Effect::Unmount(_) | Effect::FactoryReset |
            Effect::Wipe(_) | Effect::Install | Effect::Sideload | Effect::InstallFile(..) |
            Effect::InstallPath(_) | Effect::Flash {..} | Effect::StartShell(_) |
            Effect::Paste {..} | Effect::Rename {..} | Effect::SetMode {..} | Effect::SaveText {..} |
            Effect::Delete(_) | Effect::Relabel | Effect::Filesystem {..} | Effect::Backup {..} |
            Effect::Restore {..} | Effect::DeleteBackup {..} | Effect::SetModuleServed {..} |
            Effect::SetModuleRemoved {..}) || matches!(self, Effect::TermInput(bytes) if bytes.iter().any(|b| *b < 32 && *b != 9 && *b != 8))
    }
}

impl App {
    pub(super) fn guard_confirmation(&mut self, operation: GuardedOperation, now: u64) -> bool {
        if self.state.security.dispatching || self.state.security.confirmation_dispatching { return false; }
        let l = self.state.lang;
        // Reversible operations can skip the extra dialog. Erasure, credential
        // removal and every action gated by the independent PIN keep their guards.
        if !self.state.confirm_operations && matches!(&operation,
            GuardedOperation::Action(Action::ModuleServed(_) | Action::MountToggle(_) | Action::RebootTo(_)) | GuardedOperation::Confirm(Confirm::Reboot)) {
            return false;
        }
        let (title, message) = match &operation {
            GuardedOperation::Action(Action::DisableOperationPassword) if self.state.security.record.is_some() =>
                (l.among("清除操作密码？", "清除操作密碼？", "Clear operation password?"), l.among("清除后将关闭操作前密码确认", "清除後將關閉操作前密碼確認", "This disables password confirmation")),
            GuardedOperation::Action(action @ (Action::ForgetKept | Action::Remember)) if self.state.kept_lock && (*action == Action::ForgetKept || self.state.keep_lock) =>
                (l.among("清除记住的解密密码？", "清除記住的解密密碼？", "Forget saved unlock password?"), l.among("下次解密需要重新输入密码", "下次解密需要重新輸入密碼", "The next unlock needs your password")),
            GuardedOperation::Action(Action::MountToggle(_)) =>
                (l.among("更改分区挂载？", "變更分區掛載？", "Change partition mount?"), l.among("将更改所选分区的挂载状态", "將變更所選分區的掛載狀態", "The selected mount state will change")),
            GuardedOperation::Action(Action::ModuleRemoved(i)) if self.state.modules.as_ref().and_then(|m|m.as_ref().ok()).and_then(|m|m.modules.get(*i)).is_some_and(|m|!m.removing) =>
                (l.among("移除所选模块？", "移除所選模組？", "Remove selected module?"), l.among("将标记该模块在下次启动时移除", "將標記此模組於下次啟動時移除", "Mark this module for removal")),
            GuardedOperation::Action(Action::ModuleServed(i)) if self.state.modules.as_ref().and_then(|m|m.as_ref().ok()).and_then(|m|m.modules.get(*i)).is_some_and(|m|!m.disabled) =>
                (l.among("禁用所选模块？", "停用所選模組？", "Disable selected module?"), l.among("该模块下次启动时将不再加载", "此模組下次啟動時將不再載入", "The module will not load at next boot")),
            GuardedOperation::Action(Action::SaveText | Action::ModeBit(_) | Action::Paste | Action::UpdateSkyward | Action::Sideload | Action::RebootTo(_)) =>
                (l.among("确认执行此操作？", "確認執行此操作？", "Confirm this operation?"), l.among("此操作会修改文件或系统状态", "此操作會變更檔案或系統狀態", "This changes files or system state")),
            GuardedOperation::Action(Action::Type(Cap::Enter)) if matches!(self.screen(), Screen::Terminal | Screen::Rename) =>
                (l.among("确认执行此操作？", "確認執行此操作？", "Confirm this operation?"), l.among("此操作可能修改文件或系统状态", "此操作可能變更檔案或系統狀態", "This may change files or system state")),
            GuardedOperation::Action(Action::PasteClipboard) if self.screen() == Screen::Terminal && self.state.clipboard.0.bytes().any(|b| b < 32 && b != 9 && b != 8) =>
                (l.among("确认粘贴终端命令？", "確認貼上終端指令？", "Paste terminal commands?"), l.among("内容包含控制字符，可能立即执行命令", "內容包含控制字元，可能立即執行指令", "Control characters may execute commands immediately")),
            GuardedOperation::Action(Action::Type(Cap::Char(_))) if self.screen() == Screen::Terminal && self.term.as_ref().is_some_and(|term| term.ctrl) =>
                (l.among("确认发送终端控制键？", "確認傳送終端控制鍵？", "Send terminal control key?"), l.among("控制键可能执行命令或中断当前任务", "控制鍵可能執行指令或中斷目前工作", "Control keys may execute commands or interrupt tasks")),
            GuardedOperation::Confirm(Confirm::Backup) => return false,
            GuardedOperation::Confirm(Confirm::Wipe | Confirm::FactoryReset) =>
                (l.among("确认清除？", "確認清除？", "Confirm erase?"), l.among("所选数据清除后无法恢复", "所選資料清除後無法復原", "Selected data cannot be recovered")),
            GuardedOperation::Confirm(Confirm::DeleteEntry | Confirm::DeleteBackup | Confirm::RemoveSystem) =>
                (l.among("确认删除？", "確認刪除？", "Confirm deletion?"), l.among("删除后无法恢复，请确认所选项目", "刪除後無法復原，請確認所選項目", "The selected item will be deleted")),
            GuardedOperation::Confirm(_) =>
                (l.among("确认执行此操作？", "確認執行此操作？", "Confirm this operation?"), l.among("将修改所选分区、文件或启动状态", "將變更所選分區、檔案或啟動狀態", "Selected files or boot state will change")),
            _ => return false,
        };
        // Freeze asynchronous list targets before opening the dialog.
        let operation = match operation {
            GuardedOperation::Action(Action::MountToggle(i)) => match self.state.mounts.as_ref().ok().and_then(|m| m.get(i)) {
                Some(row) => GuardedOperation::Effect(if row.mounted { Effect::Unmount(row.base.clone()) } else { Effect::Mount(row.base.clone()) }),
                None => return true,
            },
            GuardedOperation::Action(Action::ModuleServed(i)) => match self.state.modules.as_ref().and_then(|m| m.as_ref().ok()).and_then(|m| m.modules.get(i)) {
                Some(module) => GuardedOperation::Effect(Effect::SetModuleServed { id: module.id.clone(), served: module.disabled }),
                None => return true,
            },
            GuardedOperation::Action(Action::ModuleRemoved(i)) => match self.state.modules.as_ref().and_then(|m| m.as_ref().ok()).and_then(|m| m.modules.get(i)) {
                Some(module) => GuardedOperation::Effect(Effect::SetModuleRemoved { id: module.id.clone(), removed: !module.removing }),
                None => return true,
            },
            operation => operation,
        };
        let target = match &operation {
            GuardedOperation::Effect(Effect::SetModuleServed { id, .. } | Effect::SetModuleRemoved { id, .. }) => format!("{id}\n{message}"),
            _ => message.to_owned(),
        };
        self.state.security.confirmation = Some(Box::new(operation));
        self.show_popup(title, &target, vec![
            (l.among("取消", "取消", "Cancel").into(), Action::ClosePopup, false),
            (l.among("确认执行", "確認執行", "Confirm").into(), Action::ConfirmDestructive, true),
        ], now);
        true
    }

    pub(super) fn accept_confirmation(&mut self, now: u64) -> Vec<Effect> {
        let Some(operation) = self.state.security.confirmation.take() else { return Vec::new(); };
        self.state.popup = None;
        self.state.security.confirmation_dispatching = true;
        let effects = match *operation {
            GuardedOperation::Action(action) => self.act(action, now),
            GuardedOperation::Confirm(which) => self.confirmed(which, now),
            GuardedOperation::Effect(effect) => {
                let action = match &effect {
                    Effect::Mount(base) | Effect::Unmount(base) => self.state.mounts.as_ref().ok().and_then(|rows| rows.iter().position(|row| &row.base == base && row.mounted == matches!(&effect, Effect::Unmount(_)))).map(Action::MountToggle),
                    Effect::SetModuleServed { id, served } => self.state.modules.as_ref().and_then(|m| m.as_ref().ok()).and_then(|m| m.modules.iter().position(|module| &module.id == id && module.disabled == *served)).map(Action::ModuleServed),
                    Effect::SetModuleRemoved { id, removed } => self.state.modules.as_ref().and_then(|m| m.as_ref().ok()).and_then(|m| m.modules.iter().position(|module| &module.id == id && module.removing != *removed)).map(Action::ModuleRemoved),
                    _ => None,
                };
                action.map_or_else(Vec::new, |action| self.act(action, now))
            },
        };
        self.state.security.confirmation_dispatching = false;
        effects
    }

    pub fn offers_forgot_operation_password(&self) -> bool {
        self.state.security.record.is_some()
            && !self.state.security.saving
            && matches!(self.state.security.flow, PasswordFlow::Change | PasswordFlow::Disable | PasswordFlow::Authorize)
    }

    pub fn settings_reset(&mut self, result: Result<(), String>, now: u64) -> Vec<Effect> {
        self.state.security.resetting = false;
        if let Err(error) = result {
            self.say(&format!("{}: {error}", self.state.lang.among("重置未完成", "重設未完成", "Reset incomplete")), now);
            self.refresh();
            return Vec::new();
        }
        let l = self.state.lang;
        let stop_recording = self.state.gif_recording;
        Settings::default().apply(&mut self.state);
        self.state.language_chosen = false;
        self.state.security = OperationSecurity::default();
        self.state.kept_lock = false;
        self.state.keep_lock = false;
        self.state.mcp_enabled = false;
        self.state.mcp_address = None;
        self.state.mcp_key.0.clear();
        self.state.mcp_edit.0.clear();
        self.state.mcp_error = None;
        self.state.clipboard.0.clear();
        self.state.clipboard_revision = self.state.clipboard_revision.wrapping_add(1);
        self.state.wlan_pending = None;
        self.state.capture_menu = false;
        self.state.gif_recording = false;
        self.state.popup = None;
        self.top_mut().1 = 0.0;
        self.refresh();
        self.say(l.among("所有设置已重置", "所有設定已重設", "All settings reset"), now);
        let mut effects = vec![Effect::Mcp(false), Effect::FileTransfer(self.state.file_transfer)];
        if stop_recording { effects.push(Effect::RecordGif(false)); }
        effects
    }

    pub fn operation_password_is_pin(&self) -> bool {
        matches!(self.state.security.flow, PasswordFlow::New | PasswordFlow::Repeat)
            || self.state.security.record.as_ref().is_some_and(PasswordRecord::is_pin)
    }

    pub fn load_operation_password(&mut self, result: Result<Option<PasswordRecord>, String>) {
        match result {
            Ok(record) => { self.state.security.record = record; self.state.security.storage_error = None; }
            Err(error) => self.state.security.storage_error = Some(error),
        }
        self.refresh();
    }

    fn password_prompt(&mut self, pending: GuardedOperation) {
        let s = &mut self.state.security;
        s.pending = Some(Box::new(pending)); s.flow = PasswordFlow::Authorize;
        s.input.0.clear(); s.first.0.clear(); s.show_input = false; s.error = None;
        self.open(Screen::OperationPassword);
    }

    pub(super) fn guard_action(&mut self, action: Action, now: u64) -> bool {
        if self.state.security.dispatching { return false; }
        self.state.security.grants.clear();
        let risky = matches!(action, Action::MountToggle(_) | Action::ModuleServed(_) |
            Action::Toggle(Switch::OperationConfirm) | Action::ModuleRemoved(_) | Action::DeleteBackupConfirmed(_) | Action::ShareBackup(_) | Action::Sideload | Action::RebootTo(_) |
            Action::Paste | Action::SaveText | Action::ModeBit(_) | Action::UpdateSkyward |
            Action::InstallDownloaded | Action::TerminalHere | Action::Open(Screen::Terminal)) ||
            matches!(action, Action::Type(Cap::Enter) if matches!(self.screen(), Screen::Rename | Screen::Terminal)) ||
            matches!(action, Action::PasteClipboard | Action::TermKey(_) if self.screen() == Screen::Terminal);
        if !risky {return false;}
        let pending=match action {
            Action::MountToggle(i)=>self.state.mounts.as_ref().ok().and_then(|m|m.get(i)).map(|row|GuardedOperation::Effect(if row.mounted {Effect::Unmount(row.base.clone())} else {Effect::Mount(row.base.clone())})),
            Action::ModuleServed(i)=>self.state.modules.as_ref().and_then(|m|m.as_ref().ok()).and_then(|m|m.modules.get(i)).map(|m|GuardedOperation::Effect(Effect::SetModuleServed{id:m.id.clone(),served:m.disabled})),
            Action::ModuleRemoved(i)=>self.state.modules.as_ref().and_then(|m|m.as_ref().ok()).and_then(|m|m.modules.get(i)).map(|m|GuardedOperation::Effect(Effect::SetModuleRemoved{id:m.id.clone(),removed:!m.removing})),
            Action::DeleteBackupConfirmed(i)=>self.state.backups.get(i).map(|b|GuardedOperation::Effect(Effect::DeleteBackup{place:b.place,name:b.name.clone()})),
            Action::ShareBackup(i)=>self.state.backups.get(i).map(|b|GuardedOperation::Effect(Effect::ShareBackup{place:b.place,name:b.name.clone()})),
            _=>None,
        }.unwrap_or(GuardedOperation::Action(action));
        self.ask_for_operation(pending,now)
    }

    pub(super) fn ask_for_operation(&mut self, pending: GuardedOperation, now: u64) -> bool {
        if self.state.security.dispatching { return false; }
        if self.state.security.storage_error.is_some() {
            self.say(self.state.lang.among("操作密码存储不可读，已阻止操作", "操作密碼儲存無法讀取，已阻止操作", "Operation credential unavailable; operation blocked"), now);
            return true;
        }
        if self.state.security.record.is_none() { return false; }
        self.password_prompt(pending);
        true
    }

    /// A second boundary at both runtime backends, including non-touch requests.
    pub fn authorize_effect(&mut self, effect: Effect, now: u64) -> Option<Effect> {
        if !effect.requires_operation_password() { return Some(effect); }
        if self.state.security.storage_error.is_some() {
            self.ask_for_operation(GuardedOperation::Effect(effect), now);
            return None;
        }
        if self.state.security.record.is_none() { return Some(effect); }
        if let Some(at) = self.state.security.grants.iter().position(|e| e == &effect) {
            self.state.security.grants.remove(at);
            return Some(effect);
        }
        self.state.security.grants.clear();
        if self.state.security.pending.is_none() { self.password_prompt(GuardedOperation::Effect(effect)); }
        None
    }

    pub(super) fn configure_password(&mut self, disable: bool) {
        if self.state.security.storage_error.is_some() { return; }
        let s = &mut self.state.security;
        s.flow = if disable { PasswordFlow::Disable } else if s.record.is_some() { PasswordFlow::Change } else { PasswordFlow::New };
        s.input.0.clear(); s.first.0.clear(); s.show_input = false; s.pending = None; s.error = None;
        self.open(Screen::OperationPassword);
    }

    pub(super) fn password_enter(&mut self, now: u64) -> Vec<Effect> {
        let flow = self.state.security.flow;
        if self.state.security.saving { return Vec::new(); }
        if now < self.state.security.retry_at {
            self.state.security.error = Some("尝试过多，请稍后再试 / Try again shortly".into());
            self.refresh(); return Vec::new();
        }
        let entered = std::mem::take(&mut self.state.security.input.0);
        self.state.security.show_input = false;
        match flow {
            PasswordFlow::New => {
                if entered.len() != 6 || !entered.bytes().all(|b| b.is_ascii_digit()) {
                    self.state.security.error = Some("请设置 6 位数字密码 / Use exactly 6 digits".into());
                } else {
                    self.state.security.first = Secret(entered);
                    self.state.security.flow = PasswordFlow::Repeat; self.state.security.error = None;
                }
            }
            PasswordFlow::Repeat => {
                if entered != self.state.security.first.0 {
                    self.state.security.error = Some("两次密码不一致，请重新输入 / Passwords do not match".into());
                } else {
                    match PasswordRecord::create(&entered) {
                        Ok(record) => { self.state.security.saving = true; self.refresh(); return vec![Effect::SaveOperationPassword(Some(record))]; }
                        Err(error) => self.state.security.error = Some(error.to_string()),
                    }
                }
            }
            _ => {
                if !self.state.security.record.as_ref().is_some_and(|r| r.verify(&entered)) {
                    let s = &mut self.state.security;
                    s.attempts = s.attempts.saturating_add(1);
                    if s.attempts >= 5 { s.retry_at = now + 30_000; s.attempts = 0; }
                    s.error = Some("密码错误，操作未执行 / Incorrect password; nothing executed".into());
                } else {
                    self.state.security.attempts = 0;
                    self.state.security.error = None;
                    match flow {
                        PasswordFlow::Change => self.state.security.flow = PasswordFlow::New,
                        PasswordFlow::Disable => { self.state.security.saving = true; self.refresh(); return vec![Effect::SaveOperationPassword(None)]; }
                        PasswordFlow::Authorize => {
                            let pending = self.state.security.pending.take();
                            self.back(now);
                            self.state.security.dispatching = true;
                            let effects = match pending.map(|p| *p) {
                                Some(GuardedOperation::Action(action)) => self.act(action, now),
                                Some(GuardedOperation::Confirm(which)) => self.confirmed(which, now),
                                Some(GuardedOperation::Effect(effect)) => vec![effect],
                                None => Vec::new(),
                            };
                            self.state.security.dispatching = false;
                            self.state.security.grants = effects.iter().filter(|e| e.requires_operation_password()).cloned().collect();
                            return effects;
                        }
                        _ => {}
                    }
                }
            }
        }
        self.refresh(); Vec::new()
    }

    pub fn operation_password_saved(&mut self, record: Option<PasswordRecord>, result: Result<(), String>, now: u64) {
        self.state.security.saving = false;
        match result {
            Ok(()) => { self.state.security.record = record; self.state.security.storage_error = None; self.state.security.input.0.clear(); self.state.security.first.0.clear(); self.back(now); }
            Err(error) => { self.state.security.error = Some(format!("保存失败，原设置未更改 / Not saved: {error}")); self.refresh(); }
        }
    }

    pub(super) fn cancel_password(&mut self) {
        let s = &mut self.state.security;
        s.input.0.clear(); s.first.0.clear(); s.show_input = false; s.pending = None; s.grants.clear(); s.error = None;
    }
}
