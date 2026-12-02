# 更新日志

## v0.5.1

### 目标适配机型及系统版本

- OnePlus Ace 5 Pro（PKR110）：`PKR110_16.0.5.701(CN01)`，ColorOS 16 / Android 16。

### 理论兼容参考机型及系统版本

以下机型及系统版本来自最上游 Skyward 项目列出的已适配机型，仅作为兼容参考；本仓库不为这些机型构建镜像，也不代表 PKR110 已完成真机验证。

| 机型 | 上游系统版本 | Android 版本 |
| --- | --- | --- |
| Xiaomi 17 Ultra | OS4.0.4.0.XPACNXM | Android 17 |
| Xiaomi 13 Ultra | OS3.0.308.0.WMACNXM | Android 16 |
| REDMI K60 Pro | OS4.0.0.24.XMKCNXM | Android 17 |

### 更新内容

- 新增 OnePlus Ace 5 Pro（PKR110）适配，目标固件为 `PKR110_16.0.5.701(CN01)`（ColorOS 16 / Android 16），以该版本的原厂 recovery 镜像为基础构建。
- 新增通过 USB ADB stdio 使用的只读 MCP 诊断服务，提供版本、设备、启动槽位、分区名称及系统更新状态查询。
- 在 Recovery 的“设置 → 调试 → MCP”加入连接说明；设置中可在全面屏手势和虚拟按键间切换，并调整返回键左右位置。
- 将“关于本机”页面的适配者署名改为 RichKobe，Recovery 名称仍为 Skyward。
- 修复左右边缘返回手势被斜向移动误判为纵向滚动的问题，同时保留边缘竖向滚动。
- GitHub Actions 原始镜像、Release 显示标签、下载校验清单及本地 `.img` 文件名均保留 `PKR110_16.0.5.701(CN01)` 中的括号；发布未压缩镜像，安装器与 recovery 内更新直接处理 `.img`。
- 将 fork 仓库改名为 `Skyward-for-PKR110`，并将 recovery 内更新检查和下载地址指向该仓库。

### 验证结果

- GitHub Actions 的 lint、自动化测试和 recovery 镜像构建均通过。
- 发布镜像为原始分区镜像，无压缩包；`SHA256SUMS` 随镜像一同发布。
- **PKR110 真机验证未完成。** CI 构建通过不代表镜像已经在手机上启动或验证可用。

### 尚未实现

- 暂无已确认的 PKR110 专属功能缺项。发现明确的未实现功能后，会在对应版本中列出。

### 尚未验证

- 首次启动、屏幕显示、触摸和振动。
- USB ADB stdio 上的 MCP 握手与五项只读工具，以及电脑端启动时 recovery 配置文件的读取。
- ColorOS 16 的 data 解密、记住密码和文件访问。
- WLAN、USB 文件传输及 recovery 中的 adb 行为。
- 分区识别、备份与恢复、root 模块管理、槽位切换和双系统。
- fastboot 首次刷入、recovery 内安装 `.img` 和 Skyward 在线更新。

MCP 的电脑端配置方法见 [`docs/zh-CN/mcp.md`](docs/zh-CN/mcp.md)。
