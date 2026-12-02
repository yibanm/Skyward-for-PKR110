# 更新日志

## v0.5.2

### 更新内容

- 新增一加 Ace 5 Pro（代号 `hummer`）适配，目标固件为 `PKR110_16.0.5.701(CN01)`（ColorOS 16 / Android 16），以该版本的原厂 recovery 镜像为基础构建。
- 发布未压缩的 `.img` 和 SHA-256 校验文件；刷机包安装器与 recovery 内更新直接下载、校验和刷写 `.img`。
- 将 fork 仓库改名为 `Skyward-for-PKR110`，并将 recovery 内更新检查和下载地址指向该仓库。

### 验证结果

- GitHub Actions 的 lint、自动化测试和 recovery 镜像构建均通过。
- 发布镜像为原始分区镜像，无压缩包；`SHA256SUMS` 随镜像一同发布。
- **PKR110 真机验证未完成。** CI 构建通过不代表镜像已经在手机上启动或验证可用。

### 尚未实现

- 暂无已确认的 PKR110 专属功能缺项。发现明确的未实现功能后，会在对应版本中列出。

### 尚未验证

- 首次启动、屏幕显示、触摸和振动。
- ColorOS 16 的 data 解密、记住密码和文件访问。
- WLAN、USB 文件传输及 recovery 中的 adb 行为。
- 分区识别、备份与恢复、root 模块管理、槽位切换和双系统。
- fastboot 首次刷入、recovery 内安装 `.img` 和 Skyward 在线更新。
