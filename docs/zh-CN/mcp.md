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

找不到 `adb` 时，把 `command` 换成本机可执行文件的完整路径。该命令会等待 MCP 客户端发送请求。

## 工具范围

| 工具 | 查询内容 |
| --- | --- |
| `get_build_info` | Recovery 版本、构建目标与原厂固件 |
| `get_device_info` | 机型、系统、屏幕、电池与当前槽位 |
| `get_boot_status` | 当前槽位、下次启动槽位与可启动状态 |
| `list_partitions` | 分区名称 |
| `get_update_status` | Virtual A/B 快照及合并状态 |

工具只执行诊断查询。HTTP 请求有大小和超时限制，校验 Host、Origin 和访问密钥。服务采用无会话 JSON 响应，接受 POST，请求通知返回 202，GET 事件流返回 405。

协议处理、认证、来源校验和只读工具设有自动化检查。PKR110 真机与各桌面客户端的兼容性仍需验证，结果见 README 与当前版本更新日志。
