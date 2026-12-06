//! Android host for the *same* Recovery App, pages, fonts, icons and gesture machine.
//! Hardware work is handled here against fixture state, never against real partitions.
use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::{jfloat, jint, jlong, jobject, jstring},
};
use serde_json::{Value, json};
use skyward_info::{Battery, Boot, Charge, Cpu, DeviceInfo, Storage};
use skyward_net::supplicant::Security;
use skyward_net::wlan::{Joined, Link, Network, Power, Stage as Joining, Wlan};
use skyward_root::{Installed, Module, Solution, Store};
use skyward_ui::app::*;
use skyward_ui::{App, Canvas, Fonts, Lang};
use skyward_vab::{Slot, SnapshotState, Standing};
use std::path::{Path, PathBuf};
// Reuse Recovery's bounded, streaming encoder as well as its UI renderer.
#[path = "../../../crates/skyward/src/recording.rs"]
mod recording;

struct Engine {
    app: App,
    fonts: Fonts,
    info: DeviceInfo,
    canvas: Canvas,
    events: Vec<Value>,
    root: PathBuf,
    mounts: Vec<MountRow>,
    backups: Vec<BackupEntry>,
    work: Option<(u64, String)>,
    clipboard: String,
    clipboard_revision: u64,
    saved: String,
    saved_modules: String,
    saved_backups: String,
    terminal: String,
    capture: Canvas,
    pending_shot: bool,
    recording: Option<(recording::Recording, PathBuf)>,
    last_gif: u64,
    last_clock: String,
    last_brightness: Option<f32>,
    host_unix: Option<i64>,
    last_frame_now:u64,
    last_persist: Option<u64>,
}

fn modules() -> Store {
    let mut store = Store {
        installed: Some(Installed {
            solution: Solution::Magisk,
            version: Some("29.0".into()),
            version_code: Some(29000),
        }),
        modules: vec![
            Module {
                id: "zygisk-next".into(),
                name: "Zygisk Next".into(),
                version: Some("1.2.7".into()),
                description: Some("示例模块 · 可切换状态并保存".into()),
                ..Module::default()
            },
            Module {
                id: "systemless-hosts".into(),
                name: "Systemless hosts".into(),
                version: Some("1.0".into()),
                ..Module::default()
            },
            Module {
                id: "preview-module".into(),
                name: "Skyward 示例模块".into(),
                disabled: true,
                ..Module::default()
            },
        ],
    };
    let names = ["字体预览", "触控反馈", "色彩配置", "媒体音量", "振动样式", "状态栏布局", "字体回退", "屏幕色温", "显示校准", "通知声音", "长名称示例模块 · 屏幕显示与触控参数配置"];
    for (index, name) in names.iter().enumerate() {
        store.modules.push(Module {
            id: format!("demo-{:02}", index + 1), name: (*name).into(), version: Some("1.0".into()),
            description: Some("仅用于体验模块管理，变更保存在此预览内。".into()),
            disabled: index == 3, removing: index == 6, merging: index == 8, ..Module::default()
        });
    }
    store
}
fn nearby() -> Vec<Network> {
    ["Skyward Lab", "OnePlus 5G", "Guest"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Network {
            ssid: name.as_bytes().to_vec(),
            name: name.into(),
            security: if i == 2 {
                Security::Open
            } else {
                Security::Psk
            },
            signal: -40 - i as i32 * 15,
            frequency: 5180,
            bands: skyward_net::wlan::Bands::of(5180),
        })
        .collect()
}
impl Engine {
    fn new(w: u32, h: u32, dp: f32, root: PathBuf) -> Result<Self, String> {
        let fonts = Fonts::load(
            root.join("MiSansVF.ttf"),
            0,
            root.join("KirkMono-Regular.ttf"),
        )
        .map_err(|e| e.to_string())?;
        let mut app = App::new(Screen::Home, w, h, dp);
        // Scale the existing hummer.toml corner geometry to Android's render size.
        app.set_screen_corners(w as f32 * 115.0 / 1264.0);
        app.state.lang = Lang::Hans;
        app.state.data = if root.join("data-open").exists() {
            Data::Open
        } else {
            Data::Locked {
                user: 0,
                keys: Keys::Digits,
                checking: false,
            }
        };
        app.state.navigation_buttons = false;
        app.state.clipboard_system = true;
        app.state.recovery_partitions = true;
        app.set_modules(Ok(modules()));
        app.set_wlan(Wlan {
            power: Power::On,
            networks: nearby(),
            joined: None,
        });
        if let Ok(data) = std::fs::read(root.join("settings.json")) {
            if let Ok(settings) = serde_json::from_slice(&data) {
                app.take_settings(Some(&settings), None);
            }
        }
        if let Ok(data) = std::fs::read(root.join("modules.json")) {
            if let Ok(values) = serde_json::from_slice::<Vec<Value>>(&data) {
                let mut store = modules();
                for module in &mut store.modules {
                    if let Some(value) = values.iter().find(|v| v["id"] == module.id) {
                        module.disabled = value["disabled"].as_bool().unwrap_or(false);
                        module.removing = value["removing"].as_bool().unwrap_or(false);
                    }
                }
                for value in &values {
                    if let Some(id) = value["id"].as_str() {
                        if !store.modules.iter().any(|m| m.id == id) {
                            store.modules.push(Module {
                                id: id.into(),
                                name: value["name"].as_str().unwrap_or("本地示例模块").into(),
                                disabled: value["disabled"].as_bool().unwrap_or(false),
                                removing: value["removing"].as_bool().unwrap_or(false),
                                ..Module::default()
                            });
                        }
                    }
                }
                app.set_modules(Ok(store));
            }
        }
        let info = DeviceInfo { model: "OnePlus Ace 5 Pro".into(), codename: "hummer".into(), names: vec!["hummer".into(), "PKR110".into(), "OP60EBL1".into()], soc: Some(serde_json::from_value(json!({"hans":"骁龙 8 至尊版","hant":"Snapdragon 8 Elite","en":"Snapdragon 8 Elite"})).unwrap()),
            cpu: Cpu { cores: 8, max_khz: Some(4_320_000) }, ram_kib: 15_472_464, panel: Some((w,h)), screen: Some(6.78),
            os_version: Some("PKR110_16.0.5.701(CN01)".into()), android: Some("16".into()), locale: Some("zh-CN".into()), time_zone: Some("Asia/Shanghai".into()),
            security_patch: None, kernel: "Android 交互预览".into(), storage: Storage { total: 1_039_535_157_248, free: Some(620_652_802_048) },
            battery: Some(Battery { level: 80, charge: Charge::Discharging, temp: Some(330), health: None, cycles: None, design: None, full: None, voltage: None, quick: false, plugged: false }),
            slot: Some(Slot::B), snapshot: SnapshotState::None, boot: Boot { unlocked: Some(true), verified: Some("orange".into()) } };
        let mounts = ["data", "metadata", "system", "vendor", "rannkiSD"]
            .into_iter()
            .map(|name| MountRow {
                base: name.into(),
                point: format!("/{name}"),
                mounted: name == "data" || name == "metadata",
                holders: Vec::new(),
            })
            .collect();
        let mut engine = Self {
            app,
            fonts,
            info,
            canvas: Canvas::new(w, h),
            events: Vec::new(),
            root,
            mounts,
            backups: Vec::new(),
            work: None,
            clipboard: String::new(),
            clipboard_revision: 0,
            saved: String::new(),
            saved_modules: String::new(),
            saved_backups: String::new(),
            terminal: String::new(),
            capture: Canvas::new(w, h),
            pending_shot: false,
            recording: None,
            last_gif: 0,
            last_clock: String::new(),
            last_brightness: None,
            host_unix: None,
            last_frame_now:0,
            last_persist: None,
        };
        let lock_path = engine.root.join("operation-lock.json");
        let record = match std::fs::read(&lock_path) {
            Ok(raw) => serde_json::from_slice::<skyward_ui::operation_lock::PasswordRecord>(&raw).map_err(|e|e.to_string()).and_then(|r|r.validate().map(|_|Some(r)).map_err(|e|e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        };
        engine.app.load_operation_password(record);
        if let Ok(slot) = std::fs::read_to_string(engine.root.join("slot")) {
            engine.info.slot = Some(if slot == "a" { Slot::A } else { Slot::B });
        }
        if let Ok(data) = std::fs::read(engine.root.join("backups.json")) {
            if let Ok(values) = serde_json::from_slice::<Vec<Value>>(&data) {
                engine.backups = values
                    .into_iter()
                    .filter_map(|v| {
                        Some(BackupEntry {
                            place: Place::Storage,
                            name: v["name"].as_str()?.into(),
                            held: Ok(Held {
                                made: v["made"].as_i64()?,
                                size: v["size"].as_u64()?,
                                parts: serde_json::from_value(v["parts"].clone()).ok()?,
                                device: "hummer".into(),
                                system: Some("ColorOS 16".into()),
                                slot: engine.info.slot,
                            }),
                        })
                    })
                    .collect();
            }
        }
        engine.seed();
        if engine.app.state.remember_wlan && engine.app.state.auto_wlan {
            if let Some(saved) = engine
                .app
                .state
                .wlan_saved
                .iter()
                .find(|saved| nearby().iter().any(|network| network.ssid == saved.ssid))
                .cloned()
            {
                if let Some(security) = saved.security() {
                    engine.effects(
                        vec![Effect::JoinWlan {
                            ssid: saved.ssid,
                            name: saved.name,
                            security,
                            password: saved.credential,
                        }],
                        0,
                    );
                }
            }
        }
        engine.app.frame(&engine.fonts, &engine.info);
        Ok(engine)
    }
    fn seed(&self) {
        let root = self.root.join("sandbox");
        let _ = std::fs::create_dir_all(root.join("Download"));
        let _ = std::fs::create_dir_all(root.join("DCIM"));
        for (name, text) in [
            (
                "README.txt",
                "Skyward 文件管理示例\n可编辑与重命名；文件在应用沙盒内。",
            ),
            ("Download/demo-module.zip", "Preview fixture"),
            ("Download/Skyward-PKR110.zip", "Preview fixture"),
            ("Download/boot.img", "Preview fixture"),
        ] {
            let path = root.join(name);
            if !path.exists() {
                let _ = std::fs::write(path, text);
            }
        }
    }
    fn path(&self, path: &str) -> Option<PathBuf> {
        let stripped = path
            .strip_prefix("/storage/emulated/0")
            .or_else(|| path.strip_prefix("/sdcard"))
            .unwrap_or(path)
            .trim_start_matches('/');
        if Path::new(stripped).components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        }) {
            return None;
        }
        Some(self.root.join("sandbox").join(stripped))
    }
    fn listing_time(&self) -> i64 {
        self.host_unix.unwrap_or_else(|| unix_seconds(std::time::SystemTime::now()))
    }

    fn listing(&self, path: &str) -> Vec<FileRow> {
        let Some(directory) = self.path(path) else {
            return Vec::new();
        };
        std::fs::read_dir(directory)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                Some(FileRow {
                    name: entry.file_name().to_string_lossy().into(),
                    kind: if meta.is_dir() {
                        let items = std::fs::read_dir(entry.path()).ok().and_then(|mut rows| {
                            rows.try_fold(0usize, |count, row| row.map(|_| count + 1)).ok()
                        });
                        FileKind::Folder { items }
                    } else {
                        FileKind::File
                    },
                    size: meta.len(),
                    modified: meta.modified().map(unix_seconds).unwrap_or_default(),
                    mode: if meta.is_dir() { 0o40755 } else { 0o100644 },
                    uid: 0,
                    gid: 0,
                })
            })
            .collect()
    }
    fn file_work(&mut self, task: FileTask, now: u64) {
        self.app.file_job_started(task.clone());
        let root = self.root.join("sandbox");
        let result: Result<(), String> = (|| {
            let check = |path: &str| {
                self.path(path)
                    .filter(|p| p != &root)
                    .ok_or_else(|| "只能修改沙盒内的示例文件".to_string())
            };
            match &task {
                FileTask::Delete { path } => {
                    let p = check(path)?;
                    if p.is_dir() {
                        std::fs::remove_dir_all(p)
                    } else {
                        std::fs::remove_file(p)
                    }
                    .map_err(|e| e.to_string())
                }
                FileTask::Copy { path, into } | FileTask::Move { path, into } => {
                    let source = check(path)?;
                    let directory = self
                        .path(into)
                        .ok_or_else(|| "示例路径不可用".to_string())?;
                    if source.is_dir() && directory.starts_with(&source) {
                        return Err("不能复制或移动到文件夹自身内部".into());
                    }
                    let name = source.file_name().ok_or_else(|| "名称不可用".to_string())?;
                    let destination = directory.join(name);
                    if destination.exists() {
                        return Err("目标名称已存在".into());
                    }
                    if matches!(task, FileTask::Move { .. }) {
                        std::fs::rename(source, destination).map_err(|e| e.to_string())
                    } else {
                        copy_fixture(&source, &destination).map_err(|e| e.to_string())
                    }
                }
            }
        })();
        self.app.file_job_ended(
            match result {
                Ok(()) => JobEnd::Done,
                Err(why) => JobEnd::Failed(why),
            },
            now,
        );
        let folder = self.app.state.files.path.clone();
        self.app
            .set_files(folder.clone(), Ok(self.listing(&folder)), self.listing_time());
    }
    fn effects(&mut self, effects: Vec<Effect>, now: u64) {
        for effect in effects {
            let Some(effect) = self.app.authorize_effect(effect, now) else { continue; };
            match effect {
                Effect::ResetSettings => self.events.push(json!({"type":"reset_settings"})),
                Effect::ConfigureMcp {address,key} => self.events.push(json!({"type":"mcp_config","address":address,"key":key.0})),
                Effect::ExportMcpConfiguration(configuration) => {
                    self.events.push(json!({"type":"config_export","text":configuration}));
                }
                Effect::ShareMcpConfiguration(configuration) => self.events.push(json!({"type":"share","text":configuration})),
                Effect::ShareBackup {place:_,name} => {
                    if let Some(entry)=self.backups.iter().find(|b|b.name==name) {
                        let held=entry.held.as_ref().ok();
                        self.events.push(json!({"type":"backup_share","name":name,"manifest":{"preview":true,"partitionData":false,"name":name,"made":held.map(|h|h.made),"parts":held.map(|h|h.parts)}}));
                    }
                }
                Effect::SaveOperationPassword(record) => {
                    let path = self.root.join("operation-lock.json");
                    let result = (|| -> Result<(), String> {
                        if let Some(value) = &record {
                            let writing = self.root.join("operation-lock.json.new");
                            {
                                use std::io::Write;
                                let mut file=std::fs::File::create(&writing).map_err(|e|e.to_string())?;
                                #[cfg(unix)] {use std::os::unix::fs::PermissionsExt; file.set_permissions(std::fs::Permissions::from_mode(0o600)).map_err(|e|e.to_string())?;}
                                file.write_all(&serde_json::to_vec(value).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
                                file.sync_all().map_err(|e|e.to_string())?;
                            }
                            std::fs::rename(writing, &path).map_err(|e|e.to_string())?;
                            std::fs::File::open(&self.root).and_then(|f|f.sync_all()).map_err(|e|e.to_string())?;
                        } else if path.exists() { std::fs::remove_file(path).map_err(|e|e.to_string())?; }
                        Ok(())
                    })();
                    self.app.operation_password_saved(record, result, now);
                }
                Effect::Haptic | Effect::Ticks => self.events.push(json!({"type":"haptic"})),
                Effect::Mcp(on) => self.events.push(json!({"type":"mcp","enabled":on})),
                Effect::Screenshot { .. } => self.pending_shot = true,
                Effect::RecordGif(on) => {
                    if on && self.recording.is_none() {
                        let path = self.root.join(format!("Skyward-{now}.gif"));
                        let width = self.canvas.w.min(recording::MAX_WIDTH) as u16;
                        let height = (u64::from(self.canvas.h) * u64::from(width)
                            / u64::from(self.canvas.w)) as u16;
                        let result = std::fs::File::create(&path)
                            .map_err(anyhow::Error::from)
                            .and_then(|file| recording::Recording::start(file, width, height));
                        match result {
                            Ok(record) => {
                                self.recording = Some((record, path));
                                self.last_gif = 0;
                                self.app.gif_recording(true);
                            }
                            Err(error) => self.app.report(&format!("GIF: {error}"), now),
                        }
                    } else if !on {
                        if let Some((record, path)) = self.recording.take() {
                            match record.finish() {
                                Ok(()) => self
                                    .events
                                    .push(json!({"type":"media","path":path,"mime":"image/gif"})),
                                Err(error) => self.app.report(&format!("GIF: {error}"), now),
                            }
                        }
                        self.app.gif_recording(false);
                    }
                }
                Effect::ReadModules => {
                    if self.app.state.modules.is_none() {
                        self.app.set_modules(Ok(modules()));
                    }
                }
                Effect::SetModuleServed { id,served } => { if let Some(Ok(store))=&mut self.app.state.modules {if let Some(module)=store.modules.iter_mut().find(|m|m.id==id) {module.disabled=!served;}} self.app.refresh(); }
                Effect::SetModuleRemoved { id,removed } => { if let Some(Ok(store))=&mut self.app.state.modules {if let Some(module)=store.modules.iter_mut().find(|m|m.id==id) {module.removing=removed;}} self.app.refresh(); }
                Effect::ReadMounts => self.app.set_mounts(Ok(self.mounts.clone())),
                Effect::Mount(name) | Effect::Unmount(name) => {
                    if let Some(m) = self.mounts.iter_mut().find(|m| m.base == name) {
                        m.mounted = !m.mounted;
                    }
                    self.app.set_mounts(Ok(self.mounts.clone()));
                }
                Effect::ReadDir(path) => {
                    self.app
                        .set_files(path.clone(), Ok(self.listing(&path)), self.listing_time())
                }
                Effect::ReadPlace(place, path) => {
                    self.app
                        .set_place(place, path.clone(), Ok(self.listing(&path)), self.listing_time())
                }
                Effect::OpenData => self.app.data_waiting(Some((0, Keys::Digits))),
                Effect::Unlock { code, keep, .. } => {
                    if code == "1234" {
                        self.app.data_waiting(None);
                        self.app.set_kept(keep);
                        let _ = std::fs::write(self.root.join("data-open"), b"preview");
                    } else {
                        self.app.unlock_failed("演示密码为 1234".into(), now);
                    }
                }
                Effect::ReadSlots => self.app.set_boot_slots(Ok(skyward_vab::BootSlots {
                    active: self.info.slot.unwrap_or(Slot::B),
                    bootable: [true, true],
                    successful: [true, true],
                })),
                Effect::SetSlot(slot) => {
                    self.info.slot = Some(slot);
                    let _ = std::fs::write(
                        self.root.join("slot"),
                        if slot == Slot::A { "a" } else { "b" },
                    );
                    self.app.slot_switched(
                        Ok(skyward_vab::BootSlots {
                            active: slot,
                            bootable: [true, true],
                            successful: [true, true],
                        }),
                        now,
                    );
                }
                Effect::ReadSystems => {
                    self.app.set_systems(Ok(skyward_systems::Overview {
                        installed: skyward_systems::Named {
                            name: "ColorOS 16".into(),
                            version: Some("PKR110_16.0.5.701(CN01)".into()),
                        },
                        other: None,
                        other_starts: false,
                        changed: false,
                        held: skyward_systems::Held::Recorded,
                    }));
                }
                Effect::Wlan(on) => self.app.set_wlan(Wlan {
                    power: if on { Power::On } else { Power::Off },
                    networks: if on { nearby() } else { Vec::new() },
                    joined: None,
                }),
                Effect::ScanWlan => self.app.set_wlan(Wlan {
                    power: Power::On,
                    networks: nearby(),
                    joined: self.app.state.wlan.as_ref().and_then(|w| w.joined.clone()),
                }),
                Effect::JoinWlan {
                    ssid,
                    name,
                    security,
                    password,
                } => {
                    self.app.remember_join(&ssid, &name, security, &password);
                    self.app.set_wlan(Wlan {
                        power: Power::On,
                        networks: nearby(),
                        joined: Some(Joined {
                            ssid,
                            name,
                            security,
                            stage: Joining::Connected(Link {
                                address: "192.168.1.108".parse().unwrap(),
                                mask: "255.255.255.0".parse().unwrap(),
                                router: None,
                                dns: Vec::new(),
                                signal: -45,
                                frequency: 5180,
                                speed: Some(866),
                                generation: Some(6),
                                mac: "02:00:00:00:00:01".into(),
                                reach: None,
                            }),
                        }),
                    });
                }
                Effect::LeaveWlan => self.app.set_wlan(Wlan {
                    power: Power::On,
                    networks: nearby(),
                    joined: None,
                }),
                Effect::StartShell(_) => {
                    let (rows, cols) = self.app.term_size(&self.fonts);
                    self.app.term_started(rows, cols);
                    self.app
                        .term_output(b"Skyward sandbox terminal. Type help.\r\npreview:/ # ");
                }
                Effect::TermInput(bytes) => {
                    for byte in bytes {
                        if byte == b'\r' || byte == b'\n' {
                            let command = std::mem::take(&mut self.terminal);
                            let result = match command.trim() {
                                "help" => "help  ls  pwd  date  clear".into(),
                                "ls" => "DCIM  Download  README.txt".into(),
                                "pwd" => "/storage/emulated/0".into(),
                                "date" => format!("{}", now / 1000),
                                "clear" => "\x1b[2J\x1b[H".into(),
                                other => format!("preview: {other}"),
                            };
                            self.app
                                .term_output(format!("\r\n{result}\r\npreview:/ # ").as_bytes());
                        } else {
                            self.terminal.push(byte as char);
                            self.app.term_output(&[byte]);
                        }
                    }
                }
                Effect::OpenText(path) => {
                    let text = self
                        .path(&path)
                        .and_then(|p| std::fs::read(p).ok())
                        .unwrap_or_default();
                    self.app.text_opened(&self.fonts, path, Ok(Some(text)), now);
                }
                Effect::SaveText { path, text } => {
                    let result = self
                        .path(&path)
                        .ok_or_else(|| "Invalid path".into())
                        .and_then(|p| std::fs::write(p, text).map_err(|e| e.to_string()));
                    self.app.text_saved(result, now);
                }
                Effect::Rename { path, name } => {
                    let outcome = self
                        .path(&path)
                        .ok_or_else(|| RenameRefused::Failed("示例路径不可用".into()))
                        .and_then(|p| {
                            if name.contains('/') || name.contains('\\') || name == ".." {
                                return Err(RenameRefused::Failed("名称不可用".into()));
                            }
                            let next = p.with_file_name(name);
                            if next.exists() {
                                return Err(RenameRefused::Taken);
                            }
                            std::fs::rename(p, next)
                                .map_err(|e| RenameRefused::Failed(e.to_string()))
                        });
                    self.app.renamed(outcome, now);
                    let folder = self.app.state.files.path.clone();
                    self.app
                        .set_files(folder.clone(), Ok(self.listing(&folder)), self.listing_time());
                }
                Effect::SetMode { mode, .. } => self.app.mode_set(mode, Ok(mode), now),
                Effect::Delete(path) => self.file_work(FileTask::Delete { path }, now),
                Effect::Paste { op, path, into, .. } => self.file_work(
                    if matches!(op, FileOp::Copy) {
                        FileTask::Copy { path, into }
                    } else {
                        FileTask::Move { path, into }
                    },
                    now,
                ),
                Effect::StopJob => self.app.file_job_ended(JobEnd::Stopped, now),
                Effect::FindBackups { .. } => self.app.set_backups(self.backups.clone()),
                Effect::DeleteBackup { name, .. } => {
                    self.backups.retain(|b| b.name != name);
                    let fx = self.app.backup_deleted(Ok(()), now);
                    self.effects(fx, now);
                }
                Effect::ReadFilesystems => self.app.set_filesystems(Ok(vec![FsRow {
                    name: "data".into(),
                    mount_point: "/data".into(),
                    filesystem: Some("f2fs".into()),
                    size: 1 << 38,
                    others: Vec::new(),
                }])),
                Effect::ReadUpdate => self.app.set_update(skyward_vab::Standing::None),
                Effect::CheckUpdate => self.app.update_checked(Ok(None), Have::Nothing),
                Effect::CheckSkyward => self.app.skyward_checked(Ok(skyward_net::github::Newest {
                    version: "0.5.1".into(),
                    newer: false,
                    build: None,
                })),
                Effect::FileTransfer(_) => self.app.report("预览 MTP 状态已更新", now),
                Effect::ExportLogs { recovery, kernel, .. } => {
                    self.events.push(json!({"type":"logs_export","recovery":recovery,"kernel":kernel,
                        "snapshot":skyward_ui::diagnostics::snapshot(&self.app),
                        "redactions":skyward_ui::diagnostics::log_redactions(&self.app)}));
                    self.app.report("正在导出诊断日志…", now);
                }
                Effect::Reboot(_) => {
                    self.app.state.data = if self.root.join("data-open").exists() {
                        Data::Open
                    } else {
                        Data::Locked { user: 0, keys: Keys::Digits, checking: false }
                    };
                    self.app.state.relabel = None;
                    self.app.report("模拟重启完成，演示分区已恢复；手机未重启", now);
                }
                Effect::Wipe(parts) => {
                    let parts: Vec<Part> = parts
                        .into_iter()
                        .map(|w| match w {
                            Wipe::All => Part::Data,
                            Wipe::AllKeepingMedia => Part::DataKeepingMedia,
                            Wipe::AppData => Part::AppData,
                            Wipe::Media => Part::Media,
                            Wipe::Cache => Part::Cache,
                            Wipe::Art => Part::Art,
                            Wipe::Logs => Part::Logs,
                            Wipe::Updates => Part::Updates,
                            Wipe::AppCaches => Part::AppCaches,
                            Wipe::SystemCaches => Part::SystemCaches,
                        })
                        .collect();
                    self.app.erase_started(false, false, parts);
                    self.work = Some((now, "wipe".into()));
                }
                Effect::FactoryReset => {
                    self.app.erase_started(true, false, vec![Part::Data]);
                    self.work = Some((now, "wipe".into()));
                }
                Effect::Backup { place, .. } => {
                    self.app.backup_started(false, place, false);
                    self.app.backup_plan(vec![("boot".into(), 100)]);
                    self.work = Some((now, "backup".into()));
                }
                Effect::Restore { place, .. } => {
                    self.app.backup_started(true, place, false);
                    self.app.backup_plan(vec![("boot".into(), 100)]);
                    self.work = Some((now, "restore".into()));
                }
                Effect::InstallFile(..) | Effect::InstallPath(_) | Effect::Sideload => {
                    self.app.install(skyward_install::Event::Script, now);
                }
                Effect::Install | Effect::Flash { .. } | Effect::InstallSystem { .. } => {
                    self.app.install(skyward_install::Event::Running, now);
                    self.app.install(
                        skyward_install::Event::Print("[preview] 安装任务只作用于示例数据".into()),
                        now,
                    );
                    self.work = Some((now, "install".into()));
                }
                Effect::InstallModule { .. } => {
                    self.app
                        .module_said("[preview] 模拟解包与安装，不运行 ZIP 脚本".into());
                    self.work = Some((now, "module".into()));
                }
                Effect::StopModuleInstall => {
                    self.work = None;
                    self.app.module_install_ended(JobEnd::Stopped, now);
                }
                Effect::DisableModules => {
                    if let Some(Ok(store)) = &mut self.app.state.modules {
                        for module in store.modules.iter_mut().filter(|m| m.manageable()) {
                            module.disabled = true;
                        }
                    }
                    self.app.refresh();
                }
                Effect::ForgetSecret => self.app.set_kept(false),
                Effect::Filesystem { name, action } => {
                    self.app.part_work_started(
                        match action {
                            FsAction::Repair => PartKind::Repair,
                            FsAction::Remake(fs) => PartKind::Remake(fs),
                        },
                        false,
                    );
                    self.app.part_listed(vec![name]);
                    self.app.part_at(0);
                    self.work = Some((now, "filesystem".into()));
                }
                Effect::Relabel => {
                    self.app.relabel_started();
                    self.work = Some((now, "relabel".into()));
                }
                Effect::StopBackup => {
                    self.work = None;
                    self.app.backup_ended(BackupEnd::Stopped, now);
                }
                Effect::StopRelabel => {
                    self.work = None;
                    self.app.relabel_ended(JobEnd::Stopped, now);
                }
                Effect::Cancel => {
                    self.work = None;
                    self.app.install(
                        skyward_install::Event::Finished(skyward_install::Outcome::Cancelled),
                        now,
                    );
                }
                Effect::EnterRecovery => self.app.enter_recovery(),
                Effect::Dismiss => {}
                Effect::ShellTo(path) => {
                    self.app
                        .term_output(format!("\r\npreview:{path} # ").as_bytes());
                }
                Effect::SwitchSystem(_) | Effect::RemoveSystem => self
                    .app
                    .systems_work_failed("预览中没有第二系统，未修改手机", now),
                Effect::Merge => {
                    self.app.set_update(Standing::Merging(0.0));
                    self.work = Some((now, "merge".into()));
                }
                Effect::Download(_) => {
                    self.work = Some((now, "download".into()));
                }
                Effect::StopDownload => {
                    self.work = None;
                    self.app
                        .download_ended(DownloadEnd::Stopped, Have::Part(0), now);
                }
                Effect::UpdateSkyward(_) => {
                    self.work = Some((now, "skyward".into()));
                }
                Effect::StopSkywardUpdate => {
                    self.work = None;
                    self.app.skyward_ended(SkywardEnd::Stopped, now);
                }
            }
        }
    }
    fn tick(&mut self, now: u64) {
        let fx = self.app.tick(now);
        self.effects(fx, now);
        if let Some((start, kind)) = self.work.clone() {
            let done = (now.saturating_sub(start) / 20).min(100);
            match kind.as_str() {
                "wipe" => {
                    self.app.erase_progress(done, 100);
                    if done == 100 {
                        self.app.erase_ended(Ok(()), now);
                        // The real Recovery keeps Data::Erased as a safety guard.
                        // This host never erases a partition, so keep its fixture
                        // usable instead of claiming the phone's data was erased.
                        if self.app.state.data == Data::Erased {
                            self.app.state.data = Data::Open;
                        }
                        self.app.report("模拟清除完成：未清除手机数据，可继续体验修复等功能", now);
                        self.work = None;
                    }
                }
                "backup" | "restore" => {
                    self.app.backup_at(BackupAt {
                        item: 0,
                        done,
                        of: 100,
                        checking: false,
                    });
                    if done == 100 {
                        if kind == "restore" {
                            self.app
                                .backup_ended(BackupEnd::Restored { unmade: Vec::new() }, now);
                        } else {
                            let name = format!("Skyward-preview-{}-{now}", self.app.state.now);
                            self.backups.push(BackupEntry {
                                place: Place::Storage,
                                name: name.clone(),
                                held: Ok(Held {
                                    made: self.app.state.now,
                                    size: 100,
                                    parts: [true, false, false, false, false],
                                    device: "hummer".into(),
                                    system: Some("ColorOS 16".into()),
                                    slot: Some(Slot::B),
                                }),
                            });
                            self.app.backup_ended(
                                BackupEnd::Saved(name),
                                now,
                            );
                        }
                        self.work = None;
                    }
                }
                "install" => {
                    self.app.install(
                        skyward_install::Event::Progress(skyward_install::Stage::Script {
                            thousandths: (done * 10) as u16,
                        }),
                        now,
                    );
                    if done == 100 {
                        self.app.install(
                            skyward_install::Event::Finished(skyward_install::Outcome::Ran {
                                wipe_cache: false,
                            }),
                            now,
                        );
                        self.work = None;
                    }
                }
                "module" => {
                    self.app.module_unpacked(done, 100);
                    if done == 100 {
                        if let Some(Ok(store)) = &mut self.app.state.modules {
                            store.modules.push(Module {
                                id: format!("preview-{now}"),
                                name: "本地示例模块".into(),
                                ..Module::default()
                            });
                        }
                        self.app.module_install_ended(JobEnd::Done, now);
                        self.work = None;
                    }
                }
                "filesystem" => {
                    if done == 100 {
                        self.app.part_ended(0, ItemEnd::Clean, "[preview] 检查完成");
                        self.app.part_work_ended(Ok(()), now);
                        self.work = None;
                    }
                }
                "relabel" => {
                    self.app.relabel_progress(done, 100, done);
                    if done == 100 {
                        self.app.relabel_ended(JobEnd::Done, now);
                        self.work = None;
                    }
                }
                "merge" => {
                    self.app.set_update(if done == 100 {
                        Standing::None
                    } else {
                        Standing::Merging(done as f64 / 100.0)
                    });
                    if done == 100 {
                        self.work = None;
                    }
                }
                "download" => {
                    if done == 100 {
                        self.app
                            .download_ended(DownloadEnd::Downloaded, Have::Whole(100), now);
                        self.work = None;
                    }
                }
                "skyward" => {
                    self.app
                        .skyward_progress(SkywardStage::Write { done, total: 100 }, 0);
                    if done == 100 {
                        self.app.skyward_ended(
                            SkywardEnd::Updated(vec![self.info.slot.unwrap_or(Slot::B)]),
                            now,
                        );
                        self.work = None;
                    }
                }
                _ => {}
            }
        }
        if self.app.state.clipboard_revision != self.clipboard_revision {
            self.clipboard_revision = self.app.state.clipboard_revision;
            self.clipboard = self.app.state.clipboard.0.clone();
            self.events
                .push(json!({"type":"clipboard","text":self.clipboard}));
        }
        if self.last_persist.is_none_or(|at| now.saturating_sub(at) >= 250) {
            self.persist();
            self.last_persist = Some(now);
        }
    }

    fn reset_settings(&mut self, platform_ready: bool, now: u64) {
        let result = (|| -> Result<(), String> {
            if !platform_ready { return Err("Android 偏好清除失败，请重试".into()); }
            let writing = self.root.join("settings.json.new");
            {
                use std::io::Write;
                let mut file = std::fs::File::create(&writing).map_err(|e| e.to_string())?;
                #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; file.set_permissions(std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?; }
                file.write_all(skyward_ui::settings::Settings::default().text().as_bytes()).map_err(|e| e.to_string())?;
                file.sync_all().map_err(|e| e.to_string())?;
            }
            std::fs::rename(writing, self.root.join("settings.json")).map_err(|e| e.to_string())?;
            // Remove the operation credential last; never erase the sandbox,
            // its files, module state, backups, or the user's exported files.
            for name in ["skyward-mcp.json", "operation-lock.json.new", "operation-lock.json"] {
                match std::fs::remove_file(self.root.join(name)) {
                    Ok(()) => {},
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                    Err(error) => return Err(error.to_string()),
                }
            }
            std::fs::File::open(&self.root).and_then(|f| f.sync_all()).map_err(|e| e.to_string())?;
            Ok(())
        })();
        let effects = self.app.settings_reset(result, now);
        self.effects(effects, now);
    }

    fn persist(&mut self) {
        if let Ok(saved) = serde_json::to_string(&self.app.settings()) {
            if saved != self.saved {
                if std::fs::write(self.root.join("settings.json"), &saved).is_ok() {
                    self.saved = saved;
                }
            }
        }
        if let Some(Ok(store)) = &self.app.state.modules {
            let data:Vec<Value>=store.modules.iter().map(|m|json!({"id":m.id,"name":m.name,"disabled":m.disabled,"removing":m.removing})).collect();
            let text = serde_json::to_string(&data).unwrap();
            if text != self.saved_modules {
                if std::fs::write(self.root.join("modules.json"), &text).is_ok() {
                    self.saved_modules = text;
                }
            }
        }
        let backups:Vec<Value>=self.backups.iter().filter_map(|entry|entry.held.as_ref().ok().map(|held|json!({"name":entry.name,"made":held.made,"size":held.size,"parts":held.parts}))).collect();
        let saved = serde_json::to_string(&backups).unwrap();
        if saved != self.saved_backups {
            if std::fs::write(self.root.join("backups.json"), &saved).is_ok() {
                self.saved_backups = saved;
            }
        }
    }
    fn draw_frame(&mut self, now: u64, clock: &str) -> bool {
        self.last_frame_now=now;
        let actual_clock = self.host_unix.map(|unix| skyward_ui::fmt::clock(unix, self.app.state.zone()));
        let clock = actual_clock.as_deref().unwrap_or(clock);
        self.tick(now);
        let brightness = self.app.state.brightness;
        if self.last_brightness != Some(brightness) {
            self.last_brightness = Some(brightness);
            self.events.push(json!({"type":"brightness","value":brightness}));
        }
        self.capture_frame(now, clock);
        let changed = self.app.take_dirty();
        if !changed && self.last_clock == clock {
            return false;
        }
        self.app.compose(&mut self.canvas, &self.fonts, &self.info, clock, now);
        self.last_clock.clear();
        self.last_clock.push_str(clock);
        true
    }

    fn capture_frame(&mut self, now: u64, clock: &str) {
        if !self.pending_shot
            && (self.recording.is_none()
                || now.saturating_sub(self.last_gif) < recording::INTERVAL_MS)
        {
            return;
        }
        self.app
            .compose_capture(&mut self.capture, &self.fonts, &self.info, clock, now);
        if self.pending_shot {
            self.pending_shot = false;
            let path = self.root.join(format!("Skyward-{now}.png"));
            let result = std::fs::File::create(&path)
                .map_err(anyhow::Error::from)
                .and_then(|file| self.capture.write_png(file));
            match result {
                Ok(()) => self
                    .events
                    .push(json!({"type":"media","path":path,"mime":"image/png"})),
                Err(error) => self.app.screenshot_saved(Err(error.to_string()), now),
            }
        }
        if let Some((record, _)) = &self.recording {
            self.last_gif = now;
            let (_, _, pixels) =
                recording::indexed_rgba(&self.capture.data, self.capture.w, self.capture.h);
            if let Err(error) = record.frame(recording::Frame { pixels, at: now }) {
                self.app.report(&format!("GIF: {error}"), now);
            }
        }
    }
}

fn unix_seconds(time: std::time::SystemTime) -> i64 {
    time.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

fn copy_fixture(source: &Path, destination: &Path) -> std::io::Result<()> {
    if source.is_dir() {
        std::fs::create_dir(destination)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            copy_fixture(&entry.path(), &destination.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(source, destination).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simulated_factory_reset_does_not_leave_a_real_data_erased_warning() {
        let root = fixture();
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        std::fs::write(root.path().join("sandbox/retained.txt"), b"untouched").unwrap();
        engine.effects(vec![Effect::FactoryReset], 1000);
        engine.tick(3100);
        assert_eq!(engine.app.state.data, Data::Open);
        assert_eq!(engine.app.state.erase.outcome, Some(Ok(())));
        assert_eq!(std::fs::read(root.path().join("sandbox/retained.txt")).unwrap(), b"untouched");
        engine.effects(vec![Effect::Relabel], 4000);
        engine.tick(6100);
        assert_eq!(engine.app.state.relabel.as_ref().unwrap().outcome, Some(JobEnd::Done));
    }

    #[test]
    fn simulated_full_wipe_and_reboot_restore_only_fixture_state() {
        let root = fixture();
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        engine.effects(vec![Effect::Wipe(vec![Wipe::All])], 1000);
        engine.tick(3100);
        assert_eq!(engine.app.state.data, Data::Open);
        engine.app.state.data = Data::Erased;
        engine.effects(vec![Effect::Reboot(TARGETS[0])], 4000);
        assert!(matches!(engine.app.state.data, Data::Locked { .. }));
        std::fs::write(root.path().join("data-open"), b"preview").unwrap();
        engine.effects(vec![Effect::Reboot(TARGETS[0])], 5000);
        assert_eq!(engine.app.state.data, Data::Open);
    }

    fn fixture() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (name, data) in [
            ("MiSansVF.ttf", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/MiSansVF.ttf")).as_slice()),
            ("KirkMono-Regular.ttf", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/KirkMono-Regular.ttf")).as_slice()),
        ] {
            std::fs::write(root.path().join(name), data).unwrap();
        }
        root
    }
    #[test]
    fn resetting_preferences_removes_the_lock_but_preserves_files_modules_and_backups() {
        let root = fixture();
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        engine.app.state.dark = true;
        engine.persist();
        let modules = std::fs::read(root.path().join("modules.json")).unwrap();
        let backups = std::fs::read(root.path().join("backups.json")).unwrap();
        std::fs::write(root.path().join("sandbox/retained.txt"), b"keep my file").unwrap();
        let record = skyward_ui::operation_lock::PasswordRecord::create("001234").unwrap();
        std::fs::write(root.path().join("operation-lock.json"), serde_json::to_vec(&record).unwrap()).unwrap();
        engine.app.load_operation_password(Ok(Some(record)));
        engine.reset_settings(false, 1000);
        assert!(engine.app.state.security.record.is_some() && engine.app.state.dark);
        engine.reset_settings(true, 1100);
        assert!(engine.app.state.security.record.is_none());
        assert!(!root.path().join("operation-lock.json").exists());
        assert_eq!(std::fs::read(root.path().join("sandbox/retained.txt")).unwrap(), b"keep my file");
        assert_eq!(std::fs::read(root.path().join("modules.json")).unwrap(), modules);
        assert_eq!(std::fs::read(root.path().join("backups.json")).unwrap(), backups);
        assert!(!engine.app.state.dark && engine.app.state.screenshot_ball);
    }
    #[test]
    fn installed_fixture_modules_and_preferences_survive_restart() {
        let root = fixture();
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        let mut store = modules();
        store.modules.push(Module {
            id: "installed-fixture".into(),
            name: "Installed fixture".into(),
            disabled: true,
            ..Module::default()
        });
        engine.app.set_modules(Ok(store));
        engine.app.state.dark = true;
        engine.tick(1000);
        drop(engine);
        let engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        assert!(engine.app.state.dark);
        let store = engine.app.state.modules.as_ref().unwrap().as_ref().unwrap();
        assert!(
            store
                .modules
                .iter()
                .any(|m| m.id == "installed-fixture" && m.disabled)
        );
    }

    #[test]
    fn idle_frames_keep_the_previous_bitmap_and_changes_redraw() {
        let root = fixture();
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        assert!(engine.draw_frame(1000, "12:00"));
        // Let the initial title animation finish before checking the idle path.
        engine.draw_frame(3000, "12:00");
        assert!(!engine.draw_frame(3024, "12:00"));
        engine.app.state.dark = true;
        engine.app.refresh();
        assert!(engine.draw_frame(3124, "12:00"));
        assert!(engine.draw_frame(4000, "12:01"));
    }

    #[test]
    fn returning_from_android_does_not_immediately_black_out_the_preview() {
        let root = fixture();
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        engine.draw_frame(1000, "12:00");
        engine.app.host_resumed(200_000);
        engine.draw_frame(200_024, "12:03");
        assert!(engine.app.display_on());
        engine.tick(400_000);
        assert!(!engine.app.display_on());
        engine.app.host_resumed(400_024);
        engine.draw_frame(400_500, "12:06");
        assert!(engine.app.display_on());
    }
    #[test]
    fn fixture_paths_and_recursive_copy_stay_inside_sandbox() {
        let root = fixture();
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        assert!(engine.path("/sdcard/../../outside").is_none());
        let folder = root.path().join("sandbox/listing-test");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a.txt"), b"a").unwrap();
        let row = engine.listing("/storage/emulated/0").into_iter().find(|row|row.name == "listing-test").unwrap();
        assert_eq!(row.kind, FileKind::Folder { items: Some(1) });
        assert_eq!(row.modified, unix_seconds(folder.metadata().unwrap().modified().unwrap()));
        assert_eq!(
            engine.path("/sdcard/README.txt").unwrap(),
            root.path().join("sandbox/README.txt")
        );
        engine.file_work(
            FileTask::Copy {
                path: "/sdcard/DCIM".into(),
                into: "/sdcard/DCIM".into(),
            },
            1000,
        );
        assert!(!root.path().join("sandbox/DCIM/DCIM").exists());
        assert!(format!("{:?}", engine.app.state.job).contains("Failed"));
    }

    #[test]
    fn remembered_network_rejoins_only_when_startup_connection_is_enabled() {
        let root = fixture();
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        engine.app.state.remember_wlan = true;
        engine.effects(vec![Effect::JoinWlan { ssid: b"Skyward Lab".to_vec(), name: "Skyward Lab".into(), security: Security::Psk, password: Secret("fixture-network-password".into()) }], 900);
        assert_eq!(engine.app.state.wlan_saved.len(), 1, "a successful connection keeps the password");
        engine.tick(1000);
        drop(engine);
        let mut engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        assert!(engine.app.state.wlan.as_ref().unwrap().joined.is_some());
        engine.app.state.auto_wlan = false;
        engine.tick(2000);
        drop(engine);
        let engine = Engine::new(540, 1188, 1.5, root.path().to_owned()).unwrap();
        assert!(engine.app.state.wlan.as_ref().unwrap().joined.is_none());
        assert_eq!(engine.app.state.wlan_saved.len(), 1);
    }
}

unsafe fn engine<'a>(handle: jlong) -> &'a mut Engine {
    unsafe { &mut *(handle as *mut Engine) }
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_telemetry(
    mut env: JNIEnv, _: JClass, handle: jlong, value: JString,
) {
    let e = unsafe { engine(handle) };
    let raw: String = env.get_string(&value).map(|s|s.into()).unwrap_or_default();
    let Ok(v) = serde_json::from_str::<Value>(&raw) else { return; };
    if let Some(bottom) = v["bottomInset"].as_u64() { e.app.set_host_bottom_inset(bottom as u32); }
    if let Some(unix) = v["unixSeconds"].as_i64() { e.host_unix=Some(unix); e.app.state.now=unix; }
    if let Some(zone) = v["timeZone"].as_str() {
        if e.app.state.system_zone.as_ref().is_none_or(|old|old.name!=zone) {
            if let Ok(zone) = SystemZone::named(zone) { e.app.state.system_zone=Some(zone); e.app.refresh(); }
        }
    }
    let battery = v["level"].as_i64().filter(|n|(0..=100).contains(n)).map(|level| Battery {
        level:level as u8,
        charge:match v["status"].as_i64() { Some(2)=>Charge::Charging,Some(3)=>Charge::Discharging,Some(4)=>Charge::NotCharging,Some(5)=>Charge::Full,_=>Charge::Unknown },
        temp:v["temperature"].as_i64().map(|v|v as i32), health:None,cycles:None,design:None,full:None,
        voltage:v["voltage"].as_u64().map(|v|v*1000), quick:false,plugged:v["plugged"].as_bool().unwrap_or(false),
    });
    if e.info.battery!=battery { e.info.battery=battery; e.app.refresh(); }
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_resume(
    _: JNIEnv, _: JClass, handle: jlong, now: jlong,
) {
    unsafe { engine(handle) }.app.host_resumed(now as u64);
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_create(
    mut env: JNIEnv,
    _: JClass,
    w: jint,
    h: jint,
    dp: jfloat,
    path: JString,
) -> jlong {
    let root: String = match env.get_string(&path) {
        Ok(s) => s.into(),
        Err(_) => return 0,
    };
    match Engine::new(w as u32, h as u32, dp, PathBuf::from(root)) {
        Ok(e) => Box::into_raw(Box::new(e)) as jlong,
        Err(e) => {
            let _ = env.throw_new("java/lang/IllegalStateException", e);
            0
        }
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_frame(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    now: jlong,
    clock: JString,
) -> jobject {
    let e = unsafe { engine(handle) };
    let clock: String = env
        .get_string(&clock)
        .map(|s| s.into())
        .unwrap_or_else(|_| "00:00".into());
    if !e.draw_frame(now as u64, &clock) {
        return std::ptr::null_mut();
    }
    unsafe { env.new_direct_byte_buffer(e.canvas.data.as_mut_ptr(), e.canvas.data.len()) }
        .map(|buffer| buffer.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_touch(
    _: JNIEnv,
    _: JClass,
    handle: jlong,
    kind: jint,
    x: jfloat,
    y: jfloat,
    now: jlong,
) {
    let e = unsafe { engine(handle) };
    if kind == 3 {
        e.app.cancel_touch();
        return;
    }
    if !e.app.display_on() {
        if kind == 0 {
            let fx = e.app.key(Key::Power, now as u64);
            e.effects(fx, now as u64);
            let fx = e.app.key_up(Key::Power, now as u64 + 1);
            e.effects(fx, now as u64 + 1);
        }
        return;
    }
    // Android can batch a quick gesture into DOWN/UP with no MOVE event.
    // Feed its final position through the shared gesture classifier first.
    if kind == 2 {
        let fx = e.app.touch(Touch::Move(x, y), &e.fonts, now as u64);
        e.effects(fx, now as u64);
    }
    let touch = match kind {
        0 => Touch::Down(x, y),
        1 => Touch::Move(x, y),
        _ => Touch::Up,
    };
    let fx = e.app.touch(touch, &e.fonts, now as u64);
    e.effects(fx, now as u64);
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_events(
    env: JNIEnv,
    _: JClass,
    handle: jlong,
) -> jstring {
    let e = unsafe { engine(handle) };
    env.new_string(serde_json::to_string(&std::mem::take(&mut e.events)).unwrap())
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_status(
    mut env: JNIEnv,
    _: JClass,
    handle: jlong,
    value: JString,
) {
    let e = unsafe { engine(handle) };
    let text: String = env.get_string(&value).map(|s| s.into()).unwrap_or_default();
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        let on = v["enabled"].as_bool().unwrap_or(false);
        let address = v["address"].as_str().map(str::to_string);
        let key = v["key"].as_str().unwrap_or_default().to_string();
        if e.app.state.mcp_enabled != on
            || e.app.state.mcp_address != address
            || e.app.state.mcp_key.0 != key
            || e.app.state.mcp_error != v["error"].as_str().map(str::to_string)
        {
            e.app.state.mcp_enabled = on;
            e.app.state.mcp_address = address;
            e.app.state.mcp_key = Secret(key);
            e.app.state.mcp_error = v["error"].as_str().map(str::to_string);
            if let Some(error) = v["error"].as_str() { e.app.report_error(error, e.last_frame_now); }
            e.app.refresh();
        }
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_flush(_: JNIEnv, _: JClass, handle: jlong) {
    unsafe { engine(handle) }.persist();
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_resetSettings(
    _: JNIEnv, _: JClass, handle: jlong, platform_ready: jint, now: jlong,
) {
    unsafe { engine(handle) }.reset_settings(platform_ready != 0, now as u64);
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_destroy(
    _: JNIEnv,
    _: JClass,
    handle: jlong,
) {
    if handle != 0 {
        unsafe {
            drop(Box::from_raw(handle as *mut Engine));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_back(
    _: JNIEnv,
    _: JClass,
    handle: jlong,
    now: jlong,
) {
    let e = unsafe { engine(handle) };
    let fx = e.app.key(Key::Back, now as u64);
    e.effects(fx, now as u64);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_richkobe_skywardpreview_NativeEngine_inspect(
    env: JNIEnv,
    _: JClass,
    handle: jlong,
) -> jstring {
    let e = unsafe { engine(handle) };
    let offset = e.app.scroll_offset();
    let theme = e.app.theme();
    let full_h = e.canvas.h as f32;
    let frame = e.app.frame(&e.fonts, &e.info);
    let hit = |action: Action, r: skyward_ui::geom::Rect, dy: f32| json!({"action":format!("{action:?}"),"x":r.x,"y":r.y+dy,"w":r.w,"h":r.h});
    let mut hits: Vec<Value> = frame
        .hits
        .iter()
        .map(|h| hit(h.action, h.rect, -offset))
        .collect();
    if let Some(rows) = &frame.rows {
        if let Some(action) = rows.action {
            for i in 0..rows.count() {
                hits.push(hit(action(i), rows.rect(i, theme.m.w as f32), -offset));
            }
        }
    }
    if let Some(p) = &frame.pinned {
        let top = (p.top - offset).max(skyward_ui::widgets::bar_bottom(&theme));
        for h in &p.hits {
            hits.push(hit(h.action, h.rect, top));
        }
    }
    if let Some(d) = &frame.dock {
        for h in &d.hits {
            hits.push(hit(h.action, h.rect, theme.m.h as f32 - d.canvas.h as f32));
        }
    }
    if frame.back {
        hits.push(hit(
            Action::Back,
            skyward_ui::widgets::back_rect(&theme),
            0.0,
        ));
    }
    if let Some((_, action)) = frame.button {
        hits.push(hit(action, skyward_ui::widgets::button_rect(&theme), 0.0));
    }
    let title = frame.title;
    if e.app.state.navigation_buttons {
        let (back, home) = skyward_ui::widgets::navigation_buttons(&theme, e.app.state.back_right);
        let y = full_h - skyward_ui::widgets::navigation_height(&theme);
        hits.push(hit(Action::Back, back, y));
        hits.push(hit(Action::Home, home, y));
    }
    let mut menu_hits = e.app.file_menu_hits();
    if e.app.shade_shown() { menu_hits = e.app.shade_hits(); }
    if !e.app.popup_hits().is_empty() { menu_hits=e.app.popup_hits(); }
    if !menu_hits.is_empty() {
        hits = menu_hits
            .iter()
            .map(|h| hit(h.action, h.rect, 0.0))
            .collect();
    }
    let capture_hits = e.app.capture_hits();
    if e.app.state.capture_menu {
        hits = capture_hits.iter().map(|h| hit(h.action, h.rect, 0.0)).collect();
    } else {
        hits.extend(capture_hits.iter().map(|h| hit(h.action, h.rect, 0.0)));
    }
    let data = json!({"host":{"clock":e.last_clock,"unixSeconds":e.host_unix,"batteryLevel":e.info.battery.as_ref().map(|b|b.level),"charging":e.info.battery.as_ref().map(|b|b.charging()),"plugged":e.info.battery.as_ref().map(|b|b.plugged)},"security":{"configured":e.app.state.security.record.is_some(),"storageError":e.app.state.security.storage_error,"flow":format!("{:?}",e.app.state.security.flow),"inputLength":e.app.state.security.input.0.chars().count(),"inputVisible":e.app.state.security.show_input,"saving":e.app.state.security.saving},"popup":e.app.state.popup.as_ref().map(|p|&p.title),"captureProgress":e.app.capture_progress(e.last_frame_now),"screen":format!("{:?}",e.app.screen()),"title":title,"hits":hits,"scroll":offset,"dark":e.app.state.dark,"navigationButtons":e.app.state.navigation_buttons,"backRight":e.app.state.back_right,"brightness":e.app.state.brightness,"data":format!("{:?}",e.app.state.data),"confirm":e.app.state.confirm,"clipboard":e.app.state.clipboard.0,"mcpEnabled":e.app.state.mcp_enabled,"mcpAddress":e.app.state.mcp_address,"modules":e.saved_modules,"width":e.canvas.w,"height":e.canvas.h,"install":format!("{:?}",e.app.state.install),"erase":format!("{:?}",e.app.state.erase),"backup":format!("{:?}",e.app.state.backup_job),"ball":e.app.state.screenshot_ball,"ballX":e.app.state.screenshot_ball_x,"ballY":e.app.state.screenshot_ball_y,"captureMenu":e.app.state.capture_menu,"gifRecording":e.app.state.gif_recording,"work":e.work,"diagnostics":skyward_ui::diagnostics::snapshot(&e.app)});
    env.new_string(data.to_string())
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
