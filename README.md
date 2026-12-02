![Skyward 恢复模式](assets/hero.jpg)

# Skyward for PKR110

简体中文 | [English](README.en.md)

Skyward 是用 Rust 从头编写的 recovery。本仓库只为 OnePlus Ace 5 Pro（PKR110）的 `PKR110_16.0.5.701(CN01)` 固件构建镜像。

> **适配状态：尚未完成 PKR110 真机验证。** GitHub Actions 已完成编译、自动化测试和镜像打包，但这不代表镜像已在手机上启动或通过功能测试。请先阅读下方的[未实现与未验证事项](#未实现与未验证事项)。

<p align="center">
  <img src="assets/home.png" width="30%" alt="首页">
  <img src="assets/settings-dark.png" width="30%" alt="深色模式下的设置">
  <img src="assets/time-zone.png" width="30%" alt="时区">
</p>

## 功能

### 双系统

![一台手机可以安装两个系统](slides/zh-CN/out/01-dual-boot.png)

![切换系统只改写两个分区](slides/zh-CN/out/02-dual-boot-partitions.png)

第二系统的安装包格式和启动过程见下文的[双系统的工作方式](#双系统的工作方式)。

### 解密

![用锁屏图案或密码解密 data 分区](slides/zh-CN/out/03-decrypt.png)

恢复模式一启动就停在解密页，解开后直接回到上一页。密码输入页上可以勾选「记住密码」，密码会保存在 `/metadata/skyward/unlock`（仅 root 可读，和设置同一个位置），下次开机自动解密；哪次不对就自动删掉，回到输入页。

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

### 终端

![手机上就能运行 root shell](slides/zh-CN/out/08-terminal.png)

### root 模块

解密 data 分区后，就能管理已装系统中 root 方案（Magisk、KernelSU 或 APatch；SukiSU 这类衍生版同样按 KernelSU 认）的模块：启用、停用、标记移除，从 zip 安装，或者在模块导致系统开不了机时一键全部停用。

安装按 ksud 的流程走：解压（跳过 `META-INF`，脚本声明 `SKIPUNZIP=1` 时只解出脚本）→ 按安装器的规矩给权限和 SELinux 标签（`u:object_r:system_file:s0`，`system/bin`、`system/xbin` 归 shell 组，`system/vendor` 用 `vendor_file`）→ 用方案自带的 busybox（`/data/adb/ksu/bin/busybox`，或 Magisk 的）运行模块的脚本，环境里有 `MODPATH`、`ZIPFILE`、`ARCH`/`API`、`KSU`/`MAGISK_VER` 等，函数层是 `ui_print`、`abort`、`set_perm`、`set_perm_recursive` 那一套 → 按方案处理 `REPLACE`（Magisk 放 `.replace` 文件，APatch 设 overlay 的 opaque 目录属性，KernelSU 系不标记）、`REMOVE`（都用设备节点）、vendor 等分区（KernelSU 系含 `odm`，APatch 只到 `product`）→ 并入 `modules/`。装不好的模块不会留下半成品，也照样能跑老的 `install.sh` 模块。

### 连接电脑

![用数据线连接电脑，传文件和刷写分区](slides/zh-CN/out/09-computer.png)

Recovery 还提供只读 MCP 诊断工具。手机界面入口在 **设置 → 调试 → MCP**；电脑通过 USB ADB stdio 查询版本、机型、槽位、分区名称和系统更新状态，不开放网络端口，也没有擦除或刷写工具。连接方式和可用工具见 [MCP 诊断说明](docs/zh-CN/mcp.md)。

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
- 15 种语言：简体中文、繁體中文、English、Türkçe、Русский、Українська、Español、Português (Brasil)、Bahasa Indonesia、Tiếng Việt、Deutsch、Français、Italiano、Polski 和日本語。系统语言在这些语言之中时，Skyward 启动后使用系统语言，其他情况使用英文

### 没有系统时

![super 中没有系统，也能装回一个系统](slides/zh-CN/out/15-no-system.png)

## 本仓库的构建目标

| 机型 | 构建所用固件 | 状态 |
| --- | --- | --- |
| OnePlus Ace 5 Pro | PKR110_16.0.5.701(CN01)（ColorOS 16 / Android 16） | 镜像已构建，尚未在真机验证 |

### 理论兼容参考机型及系统版本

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
