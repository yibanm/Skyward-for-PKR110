# Skyward Recovery 交互预览

APK 通过 JNI 直接运行本仓库的 `skyward-ui::App`，页面、MIUI 风格布局、MiSans 字体、图标、键盘、滚动、动效和手势均来自 Recovery 源码。Android 负责显示像素、转发触摸，以及系统剪贴板、分享、文件导出和 MCP 服务。

这不是截图图库。可打开各功能页、切换开关、拖动滑条、输入密码、滑动确认、管理示例模块。Recovery 专属任务由应用内示例后端推进进度；不访问真实分区、不执行 ZIP 脚本、不读取真实锁屏密码、不重启手机。Wi-Fi 页面使用示例网络，MCP 使用 Android 当前实际网络。

## preview.9 当前修复

SELinux 页面继续采用官方说明：按系统规则重设上下文，应用数据不变，不要求清除 data。
data 不可用时说明暂不能修复，不再以孤立的“data 已清除”误导用户。
模拟清除完成后恢复示例分区，方便继续体验修复；真实 Recovery 状态保护继续保留。
本轮成品与实际验收状态见仓库根目录 `dist-release/Skyward-0.5.1-preview.9-PKR110/验收状态.md`；本批构建与模拟器交互结果已写入该文件；另有1项长模块清单单测未通过，Recovery 真机启动仍未验证。

## 导航和数据

- 默认沿用 Recovery 的全面屏手势：从左右边缘向内滑动返回，短滑取消；顶端返回控件也可操作。
- 设置中的“导航方式”可切换虚拟返回/主页按键，再进入“虚拟按键布局”选择返回键位置。
- 设置和模块标记写入应用私有目录，重开后保留。文件管理映射到应用沙盒，示例文件可以编辑和重命名。
- 解密页需要密码时使用演示 PIN `1234`。屏幕超时为预览行为，触摸可重新唤醒。

## MCP 和传到电脑

1. 打开“设置 → 调试 → MCP”，开启局域网 MCP。前台通知表示服务仍在运行，切换应用后也可使用。
2. 点“复制客户端配置”可复制到 Android 系统剪贴板、调出系统分享菜单，或导出 `skyward-mcp.txt` 至手机 `/storage/emulated/0/Download/`。
3. 电脑和手机在同一局域网时，电脑打开手机显示的 `/connect` 地址，填写密钥。该页支持握手测试、复制完整配置和认证后的配置下载。
4. 没有局域网时，电脑运行 `adb forward tcp:47655 tcp:47655`，打开 `http://127.0.0.1:47655/connect`。

服务使用 Streamable HTTP、临时随机 Bearer 密钥和 18 个状态查询工具。`get_device_info` 读取当前 Android 的真实信息；新增的界面、WLAN、模块、文件、备份选择和录屏等检查点明确标为 `Android preview sandbox`，附采样时间，不把示例状态当成手机实际状态。Recovery 才能读取的槽位控制、分区或合并状态不可用时，会返回原因。完整目录见 [MCP 说明](../docs/zh-CN/mcp.md)。

开启服务后，长按地址或密钥可编辑，实际监听随之更新；失败会尝试恢复原服务。默认随机密钥不持久化，手动修改的端口和密钥会保存。点“复制客户端配置”弹出菜单，提供复制配置、系统分享、导出文本到手机 Download；默认保存为 `/storage/emulated/0/Download/skyward-mcp.txt`。重装或清除数据后，旧文件若仍在，Android 会为新文件加序号。以导出提示显示的文件名为准，本次安装后续导出持续更新这份文件。电脑连接页继续支持认证下载。Android 与 Recovery 的密钥各自独立，更改后需重新导出。

## preview.8 模块与操作保护（历史）

- 设置 → 安全 → 操作保护，分别设置普通操作的确认提示和独立六位密码。
- 模块清单标注总数及待生效状态。在 APK 内可以滑到最后一个示例模块，尝试标记移除并取消。
- MCP 允许自定义非空单行密钥。手机端点按密钥可复制，长按后可编辑和查看。电脑端输入原密钥或导入当前配置。
- [该版本构建与验收](../docs/zh-CN/preview.8-验收.md)

## preview.7 菜单与反馈

- 文件与排序菜单、MCP 配置和截屏菜单会在原位置立即显示。点开即可选，按返回收起。首次进入文件管理或安装文件选择器从 `/storage/emulated/0/` 开始。
- Android 使用系统的底部手势边距，日志页的导出按钮可以完整滚入视图。设置 → 日志可随时导出。部分操作失败时弹窗也提供“导出日志”。ZIP 直接写入手机主用户 `Download/`。
- 输入解密密码、操作密码、WLAN 凭据或 MCP 配置时，截屏悬浮球暂时隐藏。离开输入页会恢复原位置。文件管理显示示例目录的实际项目数和修改时间。
- Recovery 的 MCP 弹窗提供复制与导出。APK 支持 Android 系统分享。两者的导出位置都是手机主用户的 `Download/`。
- Recovery 的诊断目录为 `/storage/emulated/0/Download/Skyward-logs/`。内部存储未解密时写入 `/skyward/run/logs/`，重启前可通过 ADB 取出。APK 日志 ZIP 含 Android 实际机型、系统和应用日志。已知密钥、PIN 和 Wi-Fi 密码会在导出时脱敏。

[本版功能与来源对照](../CHANGELOG.md) · [23 款机型及底包](../docs/zh-CN/机型与底包.md)

## preview.7 产物与验收

`0.5.1-preview.7` 包含一个机型专用镜像和两个可安装的交互预览 APK。预览包使用 `com.richkobe.skywardpreview`，versionCode 为 `507`。

| 产物 | 适用范围 | 下载 |
| --- | --- | --- |
| Recovery IMG | 一加 Ace 5 Pro，`PKR110_16.0.5.701(CN01)` | [PKR110 镜像](../dist-release/Skyward-0.5.1-preview.7-PKR110/skyward-v0.5.1-hummer-PKR110_16.0.5.701%28CN01%29.img) |
| 64 位 APK | `arm64-v8a`，含一加 Ace 5 Pro | [64 位交互预览](../dist-release/Skyward-0.5.1-preview.7-PKR110/Skyward-0.5.1-preview.7-arm64-v8a.apk) |
| 32 位 APK | `armeabi-v7a` | [32 位交互预览](../dist-release/Skyward-0.5.1-preview.7-PKR110/Skyward-0.5.1-preview.7-armeabi-v7a.apk) |

三份产物共用一份 [SHA256SUMS](../dist-release/Skyward-0.5.1-preview.7-PKR110/SHA256SUMS)。[镜像静态检查](../dist-release/Skyward-0.5.1-preview.7-PKR110/recovery-verification.json)核对原厂内核、分区大小、AVB 摘要及内嵌文件。PKR110 的 Recovery 启动与硬件功能仍待真机验证。

## preview.6 交互改动

- 清除操作密码与记住的解密密码，以及挂载、模块禁用/移除、刷写、清除、恢复、删除、文件写入与重启，执行前弹出原界面确认框；取消、返回和点击外部不执行。已设置操作密码时，确认后仍须验证。
- 模块和挂载确认固定所选目标；终端提交及包含控制字符的粘贴也先确认。
- 弹窗在原页面上压暗背景，修复遮罩覆盖掉页面造成的灰色割裂。
- 关于页头像下方显示“酷安 @richkobe · 找我定制指定机型”，再显示赞赏按钮。
- MCP 恢复复制/分享/导出文本弹窗，移除“传到电脑 / Download”入口。

## preview.5 交互改动

- 默认亮度 10%，默认开启截屏悬浮球；已有设置不强制覆盖。亮度滑条控制 APK 自己的窗口亮度。
- 浮球移动超过 8dp 立即拖动，保留手指落点偏移；松手最终坐标也参与判定，避免快速拖动被当成点击。
- 新设置的独立操作密码只准六位数字，使用原有数字键盘。小眼睛显示当前输入；换步骤和返回时隐藏并清理输入。成功落盘后自动返回，失败留页重试；旧版密码仍可验证并改成六位。
- 只有已经设置操作密码、正在验证旧密码时才显示“忘记密码”；首次设置及重复新密码不显示。点击会取消当前待执行操作并进入设置，密码此时仍保留。选择“重置所有设置”并确认，才清除操作密码、保存的 Wi-Fi 与 MCP 配置等偏好，恢复 10% 亮度和默认悬浮球；手机文件、分区、模块和备份不清除。APK 的“不再提示”也恢复默认，下次冷启动重新显示预览声明。
- APK 与 Recovery 共用该设置和验证流程。Recovery 只重置 `/metadata/skyward/` 中明确列出的偏好与凭据文件，不格式化 data 或其他分区；操作密码是可通过重置设置清除的操作确认，并不替代 data 加密。

后续发布以 IMG、两个 ABI 的 APK 和统一 SHA256 清单为同一批产物，任一缺失不发布。`tools/verify_recovery.py` 核对原厂底包、内核、AVB、内嵌文件和静态 system-init；`tools/bundle_release.py` 只在镜像和两个 APK 都匹配验证记录后生成同批目录和 `SHA256SUMS`。这些脚本不会刷写、重启手机或发布 Release。

## preview.4 交互改动

- 首次预览声明增加“不再提示”复选框，不勾选时下次冷启动仍会显示。
- 设置 → 安全增加操作前密码确认，支持设置、修改、关闭；每次写入操作重新确认，不复用演示 data PIN。APK 凭据存于应用私有目录，Recovery 凭据位于 `/metadata/skyward/operation-lock.json`。从 preview.5 起新密码限定六位数字。
- 挂载、清除、安装、恢复、终端、重启等功能不作为只读操作，也不提供 MCP 执行入口。诊断目录覆盖页面，批量快照仅含安全查询白名单。
- Wi-Fi 清除、忘记、关闭保存均先确认。备份长按可分享示例 ZIP 或确认删除；示例 ZIP 不包含真实分区数据。Recovery 则通过 USB MTP 共享实际备份文件夹。
- 收藏入口使用黄色小星标，独立收藏页支持滚动并返回原文件管理或安装选择器。
- 悬浮球和菜单补上弹出、收起动画，菜单松手执行、拖出取消。导航栏降低至 52dp；时钟、电量和充电状态取自 Android，渲染按显示同步调度。
- 关于页提供“酷安 @richkobe，可以找我定制指定机型”；头像下方的“赞赏我”按钮打开赞赏页，显示提供的赞赏码原图。

## preview.3 交互改动

- 首次启动显示预览说明，区分 Recovery 示例操作与真实剪贴板、分享、文件导出、相册保存及 MCP。
- 文件管理和安装文件选择器共用当前页圆角弹出菜单，支持位置、排序、收藏和当前目录终端。松手才执行，拖出取消；返回先收起菜单。
- WLAN 密码页可选择保存；设置页可独立关闭启动自动连接或清除保存记录。APK 仅连接示例网络，不更改 Android 的真实 Wi-Fi 配置。
- 下拉控制中心支持 WLAN、文件传输、主题、亮度和振动强度。原生绘制在线程中串行执行，静止页面保留上一帧，仅在界面或时钟变化时重绘。
- 首页模块位于恢复下方；关于页加入提供的原始头像，并调整署名附近的文字位置。

Android 的 MCP 服务和 Recovery 的 MCP 服务各自运行、各自生成临时密钥。预览中的配置用于当前 Android 服务；不会承诺同一密钥在重启进入 Recovery 后继续有效。Recovery 的电脑连接页同样支持复制和下载配置。

## preview.6 历史产物与验收

| 类型 / 架构 | 本批产物 |
| --- | --- |
| PKR110 Recovery IMG | [skyward-v0.5.1-hummer-PKR110_16.0.5.701(CN01).img](../dist-release/Skyward-0.5.1-preview.6-PKR110/skyward-v0.5.1-hummer-PKR110_16.0.5.701(CN01).img) |
| arm64-v8a | [Skyward-0.5.1-preview.6-arm64-v8a.apk](../dist-release/Skyward-0.5.1-preview.6-PKR110/Skyward-0.5.1-preview.6-arm64-v8a.apk) |
| armeabi-v7a | [Skyward-0.5.1-preview.6-armeabi-v7a.apk](../dist-release/Skyward-0.5.1-preview.6-PKR110/Skyward-0.5.1-preview.6-armeabi-v7a.apk) |

本批预览版本为 `0.5.1-preview.6`，versionCode `506`；两个 APK 使用同一 applicationId 和原调试证书的 APK v2 签名，已核对与 preview.5 的升级签名连续性。唯一 ABI、ELF 架构、字体、DEX 和本轮原生库均已检查；Gradle 去符号处理使用同一 NDK 重现并逐字节核对。

本版 440 项共用 UI、8 项 Android 后端、3 项 Recovery 隔离测试全部通过，共 451 项。四组 Android 真实触摸回归共 165 项断言通过，包含清密码确认与取消、固定操作目标、六位 PIN、浮球快速拖动、Wi-Fi 保存与清除、配置复制/分享/文本导出和重复覆盖、忘记密码及重置设置。

ARM64 APK 已通过 ADB 后台更新至 PKR110（506 / preview.6），未切换前台；安装验证不代替实际运行验收。

上述测试使用 Windows 原生工具链构建，在本任务独立 `emulator-5576` 的内部 x86_64 包或隔离测试程序上执行。Recovery 的三个测试仅使用临时目录和纯输入数据，不启动生产 Recovery。ARM64/ARM32 APK 已完成静态和签名核验；本版尚未验证 ARM 真机运行。

IMG 基于 `PKR110_16.0.5.701(CN01)` 原厂镜像，已核对分区大小、原厂内核与启动参数、AVB 摘要、嵌入文件和静态 ARM64 system-init。未刷写、未重启进入 Recovery，尚未完成 Recovery 真机启动与硬件验收。

同批 [SHA256SUMS](../dist-release/Skyward-0.5.1-preview.6-PKR110/SHA256SUMS)、[实际验收报告](../dist-release/Skyward-0.5.1-preview.6-PKR110/verification.json) 与 [源码快照](../dist-release/Skyward-0.5.1-preview.6-PKR110/source-inputs.json) 随产物保存。四组触摸原始记录位于 `dist-release/interactive-validation-preview.6/`。

交互脚本为 `tools/validate_device.py --serial <设备序列号>`；可加 `--section wifi`、`--section mcp`、`--section feedback`、`--section connection` 或 `--section reset` 定向回归。脚本只更改预览示例数据与设置，不对真实分区执行任务。

## 构建

需要 Rust、Android Rust targets、Android NDK r28、JDK 21、Android SDK 36 和 Gradle 9.4.1。Windows 构建应在 ASCII 路径副本进行；源码保留在仓库。

默认使用 Windows 原生工具链，两个 ABI 串行构建；未经明确允许不使用 WSL 编译（包括测试编译）。Gradle 已限制为单工作线程、768MB 堆，构建后退出守护进程；不与其他重型构建同时运行。

原生库成员为 `preview-android/native`。使用 NDK 的 API 28 clang 作为对应 target 的 linker，分别构建：

```text
cargo build --release -p skyward-android-preview --target aarch64-linux-android
cargo build --release -p skyward-android-preview --target armv7-linux-androideabi
```

将各 target 的 `libskyward_android_preview.so` 放入 `app/src/main/jniLibs/arm64-v8a/`、`app/src/main/jniLibs/armeabi-v7a/`。将仓库 `resources/fonts/` 中的 `MiSansVF.ttf` 与 `KirkMono-Regular.ttf` 放到 `app/src/main/assets/fonts/`。然后运行：

```text
gradle :app:assembleArm64Debug :app:assembleArm32Debug
```

导出前运行 `tools/export_apks.py --build-dir <实际构建目录>`；Gradle 处理过原生库时，额外传入同一 NDK 的 `--llvm-strip <llvm-strip.exe 路径>`，逐字节核对重现结果。`--previous-apk <旧版 APK 路径>` 用于检查升级签名连续性。

applicationId 沿用 `com.richkobe.skywardpreview`，版本为 `0.5.1-preview.7`。对外提供两个单架构 APK，文件名包含完整 ABI。内部 `x86_64` 包用于模拟器。APK 使用同一调试证书，可覆盖安装之前同签名的预览版本。
