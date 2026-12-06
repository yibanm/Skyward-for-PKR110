//! Read-only checkpoints; never expose entered passwords, tokens or clipboard text.
use crate::app::{App, Screen};
use serde_json::{Value, json};

pub const TOOLS: &[(&str, &str)] = &[
    ("get_feature_inventory", "features"),
    ("get_ui_status", "ui"),
    ("get_settings_status", "settings"),
    ("get_navigation_status", "navigation"),
    ("get_wlan_status", "wlan"),
    ("get_module_status", "modules"),
    ("get_file_manager_status", "files"),
    ("get_backup_status", "backup"),
    ("get_decryption_status", "decryption"),
    ("get_log_status", "logs"),
    ("get_capture_status", "capture"),
    ("get_mcp_status", "mcp"),
    ("get_diagnostic_snapshot", "all"),
];

/// Secrets are passed only to the local exporter, never to an MCP response.
pub fn log_redactions(app: &App) -> Vec<String> {
    let s = &app.state;
    let mut values = vec![s.mcp_key.0.clone(), s.code.clone(), s.password.clone(), s.security.input.0.clone(), s.security.first.0.clone()];
    if s.mcp_edit_key { values.push(s.mcp_edit.0.clone()); }
    values.extend(s.wlan_saved.iter().map(|network| network.credential.0.clone()));
    values.retain(|value| value.chars().count() >= 4);
    for key in [&s.mcp_key.0, &s.mcp_edit.0] {
        if !key.is_empty() { values.push(key.clone()); values.push(crate::mcp_key::bearer(key)); }
    }
    values.sort_by_key(|value| std::cmp::Reverse(value.len()));
    values.dedup();
    values
}

pub fn redact_text(app: &App, text: &str) -> String {
    log_redactions(app).iter().fold(text.to_string(), |value, secret| value.replace(secret.as_str(), "[redacted]"))
}

pub fn snapshot(app: &App) -> Value {
    let s = &app.state;
    let features: Vec<Value> = [
        ("首页", Screen::Home), ("设置", Screen::Settings), ("高级工具", Screen::Advanced),
        ("解密", Screen::Decrypt), ("安装", Screen::Install), ("文件选择", Screen::Choose(crate::app::Place::Storage)),
        ("USB 文件选择", Screen::Choose(crate::app::Place::UsbDrive)), ("虚拟 SD 文件选择", Screen::Choose(crate::app::Place::VirtualSd)),
        ("安装进度与取消", Screen::Installing),
        ("备份", Screen::Backup), ("恢复", Screen::Restore), ("模块管理", Screen::Modules),
        ("挂载", Screen::Mount), ("清除", Screen::Wipe), ("文件管理", Screen::Files),
        ("恢复内容选择", Screen::RestoreBackup), ("备份恢复进度", Screen::BackupJob), ("模块安装", Screen::ModuleInstall),
        ("文件工具菜单", Screen::FileTools), ("收藏夹", Screen::FileFavorites), ("文件排序菜单", Screen::FileSort), ("文件位置菜单", Screen::FileRoot),
        ("文件属性", Screen::FileInfo), ("文件权限", Screen::Permissions), ("文本编辑", Screen::Editor),
        ("文件重命名", Screen::Rename), ("文件冲突处理", Screen::Clash), ("复制移动删除进度", Screen::FileJob),
        ("终端", Screen::Terminal), ("SELinux", Screen::Relabel), ("文件系统", Screen::Filesystems),
        ("分区文件系统操作", Screen::Filesystem), ("分区任务进度", Screen::PartWork),
        ("WLAN", Screen::Wlan), ("WLAN 密码与保存开关", Screen::WlanPassword), ("WLAN 手动添加", Screen::WlanAdd), ("WLAN 详情", Screen::WlanNetwork),
        ("系统更新", Screen::Update), ("Recovery 更新", Screen::SkywardUpdate), ("多系统", Screen::Systems),
        ("日志", Screen::Logs), ("槽位", Screen::Slot), ("重启", Screen::Reboot), ("快速启动", Screen::Fastboot),
        ("操作密码设置", Screen::OperationSecurity), ("操作密码验证", Screen::OperationPassword), ("MCP 连接编辑", Screen::McpEdit), ("导航", Screen::Navigation), ("虚拟按键", Screen::VirtualNavigation), ("语言", Screen::Language),
        ("时区", Screen::TimeZone), ("地区时区列表", Screen::TimeZones(crate::app::Region::Asia)), ("熄屏", Screen::ScreenOff), ("MCP", Screen::Mcp),
        ("搜索", Screen::Search), ("关于", Screen::About), ("赞赏", Screen::Appreciation), ("设备参数", Screen::Specs),
        ("开源许可", Screen::License), ("字体许可", Screen::FontLicense), ("清除任务进度", Screen::Erase),
        ("系统无法启动提示", Screen::CantStart), ("不支持的恢复命令提示", Screen::Unhandled),
    ].into_iter().map(|(name, screen)| json!({"name":name,"screen":format!("{screen:?}"),"offered":s.offers(screen),"remoteExecution":false,"operationRisk":match screen { Screen::Wipe | Screen::Erase | Screen::RestoreBackup | Screen::Filesystem | Screen::PartWork => "destructive", Screen::Mount | Screen::Install | Screen::Installing | Screen::Modules | Screen::ModuleInstall | Screen::Slot | Screen::Systems | Screen::Fastboot | Screen::Reboot | Screen::Terminal | Screen::Relabel => "changes-device-state", _ => "inspect-or-configure" },"verification":"page inventory only; no remote action is available"})).collect();
    let modules = match &s.modules {
        Some(Ok(store)) => {
            json!({"available":true,"installed":store.modules.iter().map(|m| json!({"id":m.id,"name":m.name,"disabled":m.disabled,"removing":m.removing})).collect::<Vec<_>>() })
        }
        _ => json!({"available":false}),
    };
    let joined = s
        .wlan
        .as_ref()
        .and_then(|w| w.joined.as_ref())
        .map(|j| json!({"name":j.name,"stage":format!("{:?}",j.stage)}));
    json!({
        "schemaVersion":1,
        "features":{"checkpoints":features,"additional":["control-centre","theme","brightness","vibration","screenshot","gif","file-sort","favourites","wifi-save","wifi-auto-connect","mcp-config-copy"],"remoteExecution":false,"scope":"UI checkpoint inventory; operation safety is classified separately"},
        "ui":{"screen":format!("{:?}",app.screen()),"fileMenu":s.file_menu.map(|m|format!("{m:?}")),"controlCentre":app.shade_shown(),"scroll":app.scroll_offset(),"displayOn":app.display_on()},
        "settings":{"language":s.lang.tag(),"dark":s.dark,"brightness":s.brightness,"vibrate":s.vibrate,"vibration":s.vibration,"screenOffIndex":s.screen_off,"fileTransfer":s.file_transfer,"timeZoneIndex":s.time_zone,"followSystemZone":s.follow_system_zone,"operationConfirmation":s.confirm_operations,"operationPasswordConfigured":s.security.record.is_some(),"operationCredentialStoreAvailable":s.security.storage_error.is_none()},
        "navigation":{"buttons":s.navigation_buttons,"backRight":s.back_right,"edgeGestures":!s.navigation_buttons},
        "wlan":{"available":s.wlan.is_some(),"power":s.wlan.as_ref().map(|w|format!("{:?}",w.power)),"joined":joined,"remember":s.remember_wlan,"autoConnect":s.auto_wlan,"savedCount":s.wlan_saved.len(),"credentialsRedacted":true,"networkCount":s.wlan.as_ref().map(|w|w.networks.len())},
        "modules":modules,
        "files":{"path":s.files.path,"entryCount":s.files.entries.as_ref().ok().map(Vec::len),"sort":format!("{:?}",s.file_sort),"descending":s.file_sort_descending,"favoriteCount":s.file_favorites.len(),"pickerPath":s.storage.path,"usbDrive":s.usb_drive.is_some(),"virtualSd":s.virtual_sd,"editorOpen":s.editor.is_some(),"job":s.job.as_ref().map(|j|format!("{:?}",j.outcome))},
        "install":{"state":format!("{:?}",s.install),"signatureCheck":s.check_signature,"skipDeviceCheck":s.skip_device_check,"keepRecovery":s.keep_recovery,"source":format!("{:?}",s.source)},
        "backup":{"selected":s.backup,"compress":s.compress,"verify":s.verify,"target":format!("{:?}",s.backup_to),"job":s.backup_job.as_ref().map(|j|format!("{:?}",j.outcome))},
        "restore":{"backupCount":s.backups.len(),"selected":s.restore.is_some()},
        "mounts":{"available":s.mounts.is_ok(),"entries":s.mounts.as_ref().ok().map(|rows|rows.iter().map(|r|json!({"partition":r.base,"mounted":r.mounted})).collect::<Vec<_>>())},
        "decryption":{"state":format!("{:?}",s.data),"savedLock":s.kept_lock,"inputRedacted":true},
        "wipe":{"selected":s.wipe,"inProgress":s.erase.progress.is_some(),"outcome":s.erase.outcome.as_ref().map(|o|format!("{o:?}"))},
        "filesystems":{"available":s.filesystems.is_some(),"selectedIndex":s.fs_chosen,"work":s.part_work.is_some(),"relabel":s.relabel.is_some()},
        "terminal":{"open":app.screen()==Screen::Terminal,"outputRedacted":true},
        "logs":{"selected":s.logs,"targetIndex":s.logs_to,"downloadDirectory":"/storage/emulated/0/Download/","lastError":s.diagnostic_error},
        "capture":{"floatingButton":s.screenshot_ball,"menu":s.capture_menu,"gifRecording":s.gif_recording},
        "systems":{"available":s.dual_boot,"loaded":s.systems.is_some(),"working":s.systems_work.is_some()},
        "reboot":{"targetIndex":s.reboot,"slotSelection":s.next_slot.map(|slot|slot.letter())},
        "mcp":{"enabled":s.mcp_enabled,"keyPresent":!s.mcp_key.0.is_empty(),"systemClipboard":s.clipboard_system,"secretsRedacted":true}
    })
}

pub fn select(snapshot: &Value, name: &str) -> Option<Value> {
    let (_, key) = TOOLS.iter().find(|(tool, _)| *tool == name)?;
    Some(if *key == "all" {
        json!({"schemaVersion":snapshot["schemaVersion"], "features":snapshot["features"],"ui":snapshot["ui"],"settings":snapshot["settings"],"navigation":snapshot["navigation"],"wlan":snapshot["wlan"],"modules":snapshot["modules"],"files":snapshot["files"],"backup":snapshot["backup"],"decryption":snapshot["decryption"],"logs":snapshot["logs"],"capture":snapshot["capture"],"mcp":snapshot["mcp"]})
    } else {
        snapshot
            .get(*key)
            .cloned()
            .unwrap_or_else(|| json!({"available":false}))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Secret;
    #[test]
    fn diagnostics_cover_all_domains_without_secrets() {
        let mut app = App::new(Screen::Home, 540, 1188, 1.5);
        app.state.password = "private-password".into();
        app.state.mcp_key = Secret("private-token".into());
        app.state.clipboard = Secret("private-clipboard".into());
        let value = snapshot(&app);
        for (name, _) in TOOLS {
            assert!(select(&value, name).is_some());
        }
        let text = value.to_string();
        for secret in ["private-password", "private-token", "private-clipboard"] {
            assert!(!text.contains(secret));
        }
        assert!(value["features"]["checkpoints"].as_array().unwrap().len() >= 55);
        for name in ["get_mount_status","get_wipe_status","get_terminal_status","get_reboot_status","mount","wipe","execute"] {
            assert!(select(&value,name).is_none(),"unsafe or removed MCP entry {name}");
        }
        let exported=select(&value,"get_diagnostic_snapshot").unwrap();
        for key in ["mount","wipe","terminal","reboot","install","restore","systems","filesystem"] {
            assert!(exported.get(key).is_none(),"bulk snapshot exposed {key}");
        }
    }
}
