# MCP 诊断服务

Skyward 提供只读诊断 MCP，支持局域网 Streamable HTTP 和 USB ADB stdio。目标机型为 OnePlus Ace 5 Pro，目标系统为 `PKR110_16.0.5.701(CN01)`，ColorOS 16 / Android 16。

## 局域网连接

1. 手机在 Recovery 中连接 Wi-Fi，电脑接入同一局域网。
2. 打开 **设置 → 调试 → MCP**，开启“局域网 MCP”。页面显示手机当前的地址和随机生成的访问密钥。
3. 电脑浏览器打开页面给出的 `/connect` 地址。输入手机显示的密钥，可测试连接，分别复制 MCP 地址、密钥或完整客户端配置。
4. 在客户端选择 **Streamable HTTP**，填入页面的 `/mcp` 地址，请求头设置为 `Authorization: Bearer 访问密钥`。

例如手机地址为 `192.168.1.50` 时，MCP 地址为 `http://192.168.1.50:47655/mcp`，电脑连接页为 `http://192.168.1.50:47655/connect`。实际地址以手机页面为准。

```json
{
  "mcpServers": {
    "skyward": {
      "type": "http",
      "url": "http://192.168.1.50:47655/mcp",
      "headers": {
        "Authorization": "Bearer 填入手机页面显示的密钥"
      }
    }
  }
}
```

局域网 HTTP 连接页在浏览器不提供 Clipboard API 时会尝试传统复制，失败后提示手动选择文本复制。电脑连接页的“复制配置”会复制完整的 `mcpServers.skyward` JSON。手机 MCP 页面也能把完整配置复制到 Recovery 内部剪贴板，并在终端右上角粘贴。手机内部剪贴板与电脑系统剪贴板各自独立。

服务绑定当前 Wi-Fi 地址。关闭服务、断开 Wi-Fi、地址变化或离开 Recovery 后停止访问，下次开启会生成新密钥。HTTP 使用明文传输，适合可信局域网。路由器的设备隔离或访客网络可能阻止电脑访问手机。

## USB ADB stdio

客户端支持 stdio 时，也可以通过数据线配置。电脑需要安装 ADB，`adb devices` 能看到处于 Skyward 中的手机。

```json
{
  "mcpServers": {
    "skyward-usb": {
      "command": "adb",
      "args": ["shell", "/system/bin/recovery", "mcp"]
    }
  }
}
```

找不到 `adb` 时，把 `command` 换成本机可执行文件的完整路径。该命令会等待 MCP 客户端发送请求。USB stdio 配置按上例在电脑设置，不再提供提前复制临时配置的入口。Android 预览的局域网地址及临时密钥不能跨重启用于 Recovery；USB 配置在进入本项目 Recovery 后使用。

## 编辑与传输当前配置

在服务开启时，长按地址或密钥可用原界面键盘修改。地址仅允许本机 IP 或回环地址，端口为 1024–65535，密钥为 32–128 位可见 ASCII。保存会实际重启监听；配置失败会尝试恢复原服务。用户手动设置的端口和密钥会保存，默认随机密钥仍按会话生成，Android 与 Recovery 分开保存。

在当前会话点“复制客户端配置”，可以再次复制或选择“导出文本到 Download”。在 Android 还可以调用系统分享。配置文本默认位于手机主用户 `/storage/emulated/0/Download/skyward-mcp.txt`。若重装后的旧文件仍占用该名字，Android 会给新文件加序号并提示实际文件名，后续导出更新同一份。Recovery 需要先解密内部存储。电脑也可以打开 `/connect`，输入当前密钥并下载配置。更改地址或密钥后请重新导出，文件内含访问密钥。

## 工具范围

共 18 项状态查询工具，无需传参。前五项查询构建或设备信息，其余 13 项读取脱敏状态。页面检查点目录覆盖全部功能并单独标明操作风险；挂载、清除、安装、恢复、终端和重启均不标为只读操作，也不提供远程执行入口。Recovery 界面约每 750 毫秒发布快照，返回来源和快照年龄；没有运行界面时如实返回不可用。Android 预览明确标注沙盒来源与采样时间。检查点存在只说明可观测，不代表对应操作已经实测通过。

| 工具 | 查询内容 |
| --- | --- |
| `get_build_info` | Recovery 版本、构建目标与原厂固件 |
| `get_device_info` | 机型、系统、屏幕、电池与当前槽位 |
| `get_boot_status` | 当前槽位、下次启动槽位与可启动状态 |
| `list_partitions` | 分区名称 |
| `get_update_status` | Virtual A/B 快照及合并状态 |
| `get_feature_inventory` | 全部页面及附加功能检查点目录、当前可用性 |
| `get_ui_status` | 当前页、滚动、弹出菜单、控制中心及显示状态 |
| `get_settings_status` | 语言、主题、亮度、振动、熄屏与时区 |
| `get_navigation_status` | 手势或虚拟按键、返回键位置 |
| `get_wlan_status` | 无线状态、连接阶段、保存数量与自动连接开关 |
| `get_module_status` | 模块列表、禁用和待移除状态 |
| `get_file_manager_status` | 当前目录、选择器路径、排序、收藏及文件任务 |
| `get_backup_status` | 备份分区选择、压缩校验、目标与任务结果 |
| `get_decryption_status` | 解密状态及是否保存锁屏凭据，不返回输入内容 |
| `get_log_status` | 日志选择及导出目标 |
| `get_capture_status` | 悬浮按钮、截屏菜单和 GIF 录制状态 |
| `get_mcp_status` | 服务、密钥是否存在及剪贴板能力，不返回密钥 |
| `get_diagnostic_snapshot` | 安全白名单状态的同一份脱敏快照 |

工具不返回输入密码、保存的 Wi-Fi 密码、MCP 密钥或剪贴板正文，也不提供安装、擦除、挂载或终端执行入口。Android 的剪贴板复制、分享、导出和图片保存仍是真实操作。

工具只执行诊断查询。HTTP 请求有大小和超时限制，校验 Host、Origin 和访问密钥。服务采用无会话 JSON 响应，接受 POST，请求通知返回 202，GET 事件流返回 405。

协议处理、认证、来源校验和只读工具设有自动化检查。PKR110 真机与各桌面客户端的兼容性仍需验证，结果见 README 与当前版本更新日志。
