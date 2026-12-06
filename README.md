> 当前本地交付：**0.5.1-preview.9**。双 ABI APK、PKR110 IMG 与26张散截图/一张长图已生成；静态检查与93项模拟器触摸通过，另有1项长模块清单单测失败，整体验收未通过。Recovery 真机启动尚未验证。

[本版验收](docs/zh-CN/preview.9-验收.md) · [功能新增日志](CHANGELOG.md) · [理论机型](docs/zh-CN/机型与底包.md)

| 本版产物 | 本地入口 |
| --- | --- |
| Skyward-0.5.1-preview.9-PKR110.img | [打开](dist-release/Skyward-0.5.1-preview.9-PKR110/Skyward-0.5.1-preview.9-PKR110.img) |
| Skyward-0.5.1-preview.9-arm64-v8a.apk | [打开](dist-release/Skyward-0.5.1-preview.9-PKR110/Skyward-0.5.1-preview.9-arm64-v8a.apk) |
| Skyward-0.5.1-preview.9-armeabi-v7a.apk | [打开](dist-release/Skyward-0.5.1-preview.9-PKR110/Skyward-0.5.1-preview.9-armeabi-v7a.apk) |

下方 preview.8 为前一批历史记录。

![Skyward 恢复模式](assets/hero.jpg)

[preview.8 功能与验收](docs/zh-CN/preview.8-验收.md) · [更新日志](CHANGELOG.md)

# Skyward for PKR110

简体中文 | [English](README.en.md)

Skyward 是用 Rust 从头编写的 recovery。本仓库只为 OnePlus Ace 5 Pro（PKR110）的 `PKR110_16.0.5.701(CN01)` 固件构建镜像。

> **适配状态：尚未完成 PKR110 真机验证。** GitHub Actions 已完成编译、自动化测试和镜像打包，但这不代表镜像已在手机上启动或通过功能测试。请先阅读下方的[未实现与未验证事项](#未实现与未验证事项)。

<p align="center">
  <img src="assets/home.png" width="30%" alt="首页">
  <img src="assets/settings-dark.png" width="30%" alt="深色模式下的设置">
  <img src="assets/time-zone.png" width="30%" alt="时区">
</p>

## Android 界面预览

[功能更新日志与上游对照](CHANGELOG.md) · [本轮构建与验收](docs/zh-CN/preview.8-验收.md)

`preview-android/` 提供可安装的 `Skyward Recovery 预览` APK（`0.5.1-preview.8`）。通过 JNI 直接运行本项目的 Rust `skyward-ui::App`，复用 Recovery 的 MIUI 风格页面、MiSans 字体、图标、键盘、动效和触摸状态机。支持页面跳转、边缘返回、虚拟按键布局、滑条、输入、滑动确认和模块状态保存。

| 本轮本地产物 | 状态 |
| --- | --- |
| [64 位 Android 预览 APK](dist-release/Skyward-0.5.1-preview.8-arm64-v8a.apk) | 已构建，签名、升级证书、ABI 及内嵌原生库校验通过；交互验收进行中 |
| 32 位 Android 预览 APK | 构建队列中 |
| PKR110 Recovery IMG | 构建中，真机启动尚未验证 |

本次补齐模块长列表、总数与待生效标记；MCP 可以使用非空单行短密钥或短语；设置 → 安全 → 操作保护提供普通确认开关，删除、清除、重置仍需确认，六位操作密码继续独立验证。完整功能来源见更新日志。

Recovery 专属操作使用应用内示例后端；文件管理只操作应用沙盒。Android 中的 MCP 是真实运行的只读 HTTP 服务，配置可复制到系统剪贴板、分享或导出为文本，也可在电脑连接页复制和下载。无需 root，关闭服务或更新密钥会使旧连接失效。按 `arm64-v8a`、`armeabi-v7a` 分别提供 APK；构建和使用说明见 [预览工程说明](preview-android/README.md)。

清除密码和破坏性操作执行前先弹确认框，已设置操作密码时继续验证。定制联系方式移到关于页头像下方。MCP 配置弹窗提供复制、导出到手机主用户 Download，Android 还支持系统分享。

本轮加入独立操作密码、Wi-Fi 删除确认、备份长按分享与删除、黄色星标和独立收藏页、首次声明“不再提示”，截屏菜单点开即显示。关于本机头像下方新增“赞赏我”按钮，打开提供的赞赏码原图。新增页面沿用原 Recovery 界面；时间、电量与充电状态读取 Android 实际数据。

默认亮度为 10%，默认开启截屏悬浮球，快速拖动无需先长按。新操作密码限定六位数字，可点小眼睛查看，保存成功自动返回。仅在已设密码、验证旧密码时显示“忘记密码”，点击进入设置；“重置所有设置”需再次确认，清除密码及偏好，保留文件、分区、模块与备份。APK 和 Recovery 共用这套流程。

MCP 仅提供 18 项状态查询；页面目录按风险分类，挂载、清除等操作不能远程执行，也不标为只读。长按编辑地址或密钥会实际更改服务，用户手动配置会保存。可将当前配置导出至手机 Download，并通过电脑连接页下载到电脑的下载目录；Android 与 Recovery 的配置各自独立。

本轮验收结果见[预览工程说明](preview-android/README.md#本次产物与验收)。APK 沙盒验证不等同于 ARM 真机或 Recovery 启动验收。

## 功能

### 双系统

![一台手机可以安装两个系统](slides/zh-CN/out/01-dual-boot.png)

![切换系统只改写两个分区](slides/zh-CN/out/02-dual-boot-partitions.png)

第二系统的安装包格式和启动过程见下文的[双系统的工作方式](#双系统的工作方式)。

### 解密

![用锁屏图案或密码解密 data 分区](slides/zh-CN/out/03-decrypt.png)

恢复模式启动时在后台尝试解密，只有需要手动输入时才显示解密页，解开后回到上一页。密码输入页上可以勾选「记住密码」，密码会保存在 `/metadata/skyward/unlock`（仅 root 可读，和设置同一个位置），下次开机自动解密；哪次不对就自动删掉，回到输入页。设置的安全分组可删除已保存的锁屏密码。

### 安装

![从三个来源安装四种安装包](slides/zh-CN/out/04-install.png)

刷机包的安装脚本可以使用 `7za` 和 `zstd`，支持刷入 super 镜像使用 zstd 压缩的第三方 ROM；`unzip -p` 边解压边输出镜像。安装脚本还可以使用 `avbctl` 关闭验证启动的校验，使用 `resetprop` 读取和设置属性。

分区镜像按内容识别：boot、init_boot、vendor_boot、recovery、dtbo、vbmeta 和整个 super 的镜像各自刷入对应的分区；包含 erofs、ext4 或 f2fs 文件系统的镜像可以刷入当前槽位在 super 中的任何一个逻辑分区，刷入前这个逻辑分区会调整为镜像的大小，和 fastbootd 的做法相同。内容无法识别的镜像按文件名刷入同名的分区，例如 `modem.img` 刷入 modem，这个分区必须在两个槽位各有一份，或者是 super 中的逻辑分区。sparse 格式的镜像在刷入时展开。系统更新尚未合并的时候，暂不刷入 super 和其中的逻辑分区。

### 在线更新

![系统和 Skyward 都能在线更新](slides/zh-CN/out/05-updates.png)

### 备份和恢复

![系统、应用、照片和 IMEI 都可以备份](slides/zh-CN/out/06-backup.png)

### 文件管理

![在 Skyward 中管理手机里的文件](slides/zh-CN/out/07-files.png)

默认打开 `/storage/emulated/0/`。点右上角的选项按钮，可切换到 `/`、收藏当前文件夹，或按名称、大小、修改时间、文件类型排序，每种排序支持升序和降序，文件夹始终在前。菜单中的黄色星标用于收藏当前目录，独立收藏页按名称与路径显示已保存目录，设置随 Recovery 保存。

### 终端

![手机上就能运行 root shell](slides/zh-CN/out/08-terminal.png)

### root 模块

解密 data 分区后，就能管理已装系统中 root 方案（Magisk、KernelSU 或 APatch；SukiSU 这类衍生版同样按 KernelSU 认）的模块：启用、停用、标记移除，从 zip 安装，或者在模块导致系统开不了机时一键全部停用。

安装按 ksud 的流程走：解压（跳过 `META-INF`，脚本声明 `SKIPUNZIP=1` 时只解出脚本）→ 按安装器的规矩给权限和 SELinux 标签（`u:object_r:system_file:s0`，`system/bin`、`system/xbin` 归 shell 组，`system/vendor` 用 `vendor_file`）→ 用方案自带的 busybox（`/data/adb/ksu/bin/busybox`，或 Magisk 的）运行模块的脚本，环境里有 `MODPATH`、`ZIPFILE`、`ARCH`/`API`、`KSU`/`MAGISK_VER` 等，函数层是 `ui_print`、`abort`、`set_perm`、`set_perm_recursive` 那一套 → 按方案处理 `REPLACE`（Magisk 放 `.replace` 文件，APatch 设 overlay 的 opaque 目录属性，KernelSU 系不标记）、`REMOVE`（都用设备节点）、vendor 等分区（KernelSU 系含 `odm`，APatch 只到 `product`）→ 并入 `modules/`。装不好的模块不会留下半成品，也照样能跑老的 `install.sh` 模块。

### 连接电脑

![用数据线连接电脑，传文件和刷写分区](slides/zh-CN/out/09-computer.png)

Recovery 提供局域网 Streamable HTTP 和 USB ADB stdio 两种 MCP 连接方式。手机与电脑接入同一 Wi-Fi 后，进入 **设置 → 调试 → MCP** 开启服务，页面显示实际地址和本次访问密钥。手机端“复制客户端配置”复制完整 `mcpServers.skyward` JSON 到 Recovery 剪贴板；电脑连接页的“复制配置”将当前地址和输入的密钥一并复制到系统剪贴板，并保留地址、密钥的独立复制和连接测试。可查询版本、机型、槽位、分区名称和系统更新状态。完整配置见 [MCP 诊断说明](docs/zh-CN/mcp.md)。

### 清除数据

![每一项都写明会清除哪些内容](slides/zh-CN/out/10-wipe.png)

### 替换原厂 recovery

![系统发来的请求，Skyward 照常处理](slides/zh-CN/out/11-requests.png)

### 搜索

![输入拼音首字母，就能找到功能](slides/zh-CN/out/12-search.png)

### 高级

![系统出了问题，可以先在这里修复](slides/zh-CN/out/13-tools.png)

### 关于本机

![电池剩余容量和充电循环都能查看](slides/zh-CN/out/14-specs.png)

### 其他功能

- 重启到系统、recovery、fastboot、bootloader 和 EDL，切换启动槽位
- 浅色和深色模式
- 可选择全面屏手势或虚拟返回/主页键；虚拟按键支持左右换位
- **设置 → 导航方式 → 虚拟按键布局** 调整返回键位置，键盘与底部操作栏会避开导航栏。
- **设置 → 快捷操作 → 截屏悬浮球** 开启蓝色悬浮球。点按选择截屏或 GIF 录制，长按拖动，拖到底部红色删除区松手关闭。
- GIF 按 10 帧/秒采集，宽度最高 720 像素，保持屏幕比例，采用 256 色调色板。再点一次“结束 GIF 录制”保存，关闭屏幕或移除悬浮球也会结束录制。GIF 和 PNG 都保存在 `DCIM/Screenshots`，存储未解锁时暂存于内存，解锁后转存。录制中的 `.part` 文件在完成后改为 `.gif`。
- **设置 → Wi-Fi → 保存已连接的网络** 控制是否保存凭据，默认关闭。开启后仅保存成功连接的网络，下次打开 Wi-Fi 自动连接已保存且在范围内的网络。关闭会清除已保存记录，当前连接继续使用至断开。配置位于 `/metadata/skyward/settings.json`，仅 root 可读写，凭据按明文保存。
- 15 种语言：简体中文、繁體中文、English、Türkçe、Русский、Українська、Español、Português (Brasil)、Bahasa Indonesia、Tiếng Việt、Deutsch、Français、Italiano、Polski 和日本語。系统语言在这些语言之中时，Skyward 启动后使用系统语言，其他情况使用英文

### 没有系统时

![super 中没有系统，也能装回一个系统](slides/zh-CN/out/15-no-system.png)

## 本仓库的构建目标

| 机型 | 构建所用固件 | 状态 |
| --- | --- | --- |
| OnePlus Ace 5 Pro | PKR110_16.0.5.701(CN01)（ColorOS 16 / Android 16） | 镜像已构建，尚未在真机验证 |

### 理论兼容参考机型及系统版本

[完整 23 款机型与底包版本](docs/zh-CN/机型与底包.md)（本批目标 1 款、上游已适配 3 款、仍在适配 19 款）。

以下是最上游 Skyward 项目列出的已适配机型，作为理论兼容参考；本仓库不为这些机型构建镜像，这些参考也不能证明 PKR110 已经验证可用。

| 机型 | 上游系统版本 | Android 版本 |
| --- | --- | --- |
| Xiaomi 17 Ultra | OS4.0.4.0.XPACNXM | Android 17 |
| Xiaomi 13 Ultra | OS3.0.308.0.WMACNXM | Android 16 |
| REDMI K60 Pro | OS4.0.0.24.XMKCNXM | Android 17 |

## 安装 Skyward for PKR110

Skyward 需要已解锁的 bootloader。从 [Releases](https://github.com/yibanm/Skyward-for-PKR110/releases) 下载 `.img` 和 `SHA256SUMS`。GitHub 会把括号替换成实际下载文件名中的点号，Release 页面显示标签仍保留括号；如果下载到以 `.CN01.img` 结尾的文件，先将它重命名为下面的括号版本，再校验。校验后，在手机处于 fastboot 模式时，将镜像刷入当前运行槽位的 recovery 分区：

```sh
sha256sum -c SHA256SUMS
fastboot flash recovery "skyward-v0.5.1-hummer-PKR110_16.0.5.701(CN01).img"
fastboot reboot recovery
```

之后连接 WLAN，就可以在“设置”的“Skyward 更新”页面更新到最新版本，也可以在 Skyward 自己的“安装”页面直接安装新版 `.img` 镜像。打开 **自动重新刷入 Skyward** 之后，系统更新或者刷机包覆盖 recovery 分区的时候，Skyward 会重新刷回这些分区。

Skyward 中的 adb 是 root shell，手机上无需授权：手机处于 recovery 的时候，任何人拿到手机和数据线都能访问其中的存储。

## 未实现与未验证事项

### 尚未实现

目前没有已确认的 PKR110 专属功能缺项。发现明确缺失的功能后，会在对应版本的更新日志中列出；这不代表当前已有功能都已适配或验证。

### 尚未在真机验证

- 镜像能否在 PKR110 上启动，以及屏幕、触摸和振动是否正常。
- ColorOS 16 的 data 解密、记住密码和文件访问。
- WLAN 连接、USB 文件传输和连接电脑后的 adb 行为。
- 局域网 MCP、电脑连接页的复制与握手、Wi-Fi 凭据保存和重连。
- 截屏悬浮球、10 帧/秒 GIF 的真机速度与清晰度，以及截屏目录转存。
- 虚拟按键布局、底部避让、目录切换、收藏与排序的真机触控体验。
- 分区识别、备份与恢复、root 模块管理、槽位切换和双系统操作。
- fastboot 首次刷入、在 recovery 中安装 `.img`，以及 Skyward 在线更新。

以上项目都需要在 PKR110 真机上逐项验证；当前仅确认 CI 自动化检查和镜像构建通过。

## 最新更新

### v0.5.1

**更新内容**

- 新增基于 `PKR110_16.0.5.701(CN01)` 原厂 recovery 镜像的 OnePlus Ace 5 Pro 构建。
- 新增可通过 USB ADB stdio 使用的只读 MCP 诊断服务。
- 修复左右边缘返回手势被斜向滑动误判为纵向滚动的问题，并保留从屏幕边缘开始的竖向滚动。
- 在 Recovery 的“设置 → 调试 → MCP”加入连接说明；设置中可在全面屏手势和虚拟按键间切换，并调整返回键左右位置。
- 将“关于本机”页面的适配者署名改为 RichKobe，Recovery 名称仍为 Skyward。
- 镜像文件名保留 `PKR110_16.0.5.701(CN01)` 中的括号；发布未压缩 `.img` 和 SHA-256 校验文件，安装器与 recovery 内更新直接处理 `.img`。
- 将仓库、更新检查和下载地址切换到 `Skyward-for-PKR110`。

**验证结果：** GitHub Actions 的 lint、自动化测试和镜像构建通过；未做 PKR110 真机验证。

**尚未实现：** 目前没有已确认的 PKR110 专属功能缺项；发现后会在对应版本列出。

**尚未验证：** 本机型的启动、屏幕、触摸、振动、MCP 真机连接与五项只读工具、虚拟按键真机触控、解密、联网、刷写、备份恢复、槽位切换及双系统功能。

电脑连接和 MCP 工具说明见 [MCP 诊断说明](docs/zh-CN/mcp.md)。

## 双系统的工作方式

双系统会在 data 分区中保存第二系统及其启动镜像。安装包格式、切换流程和异常恢复机制见[双系统说明](docs/zh-CN/dual-boot.md)。这些操作尚未在 PKR110 真机验证。

## 构建

Rust 工具链、原厂 recovery 准备、镜像打包、自动化测试和翻译预览命令见[从源码构建说明](docs/zh-CN/build.md)。

## 许可证

[GPL-3.0-or-later](LICENSE)
