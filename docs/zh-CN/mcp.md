# MCP 诊断服务

Skyward 在 recovery 中提供一个只读 MCP 服务。它使用 stdio 传输，由电脑通过 USB ADB 启动，不监听网络端口，也不提供擦除、刷分区、安装、恢复备份或重启等操作。

手机界面入口在 **设置 → 调试 → MCP**，页面会显示连接命令和工具范围。MCP 客户端仍需在电脑上运行；Recovery 页面本身不会启动 MCP 客户端。

## 连接条件

- 手机正在运行 Skyward recovery，并通过 USB 连接到电脑。
- 电脑已安装 Android Platform Tools，命令行可以调用 `adb`，并且 `adb devices` 能看到设备。
- 使用 MCP 的客户端支持 stdio，并能启动本机命令。

## 配置 MCP 客户端

在 MCP 客户端配置文件中加入以下服务器：

```json
{
  "mcpServers": {
    "skyward-pkr110": {
      "command": "adb",
      "args": ["shell", "/system/bin/recovery", "mcp"]
    }
  }
}
```

如果客户端找不到 `adb`，请把 `command` 改为本机 `adb` 可执行文件的绝对路径。保存配置并重启 MCP 客户端后即可连接。手动运行 `adb shell /system/bin/recovery mcp` 时，进程会等待 MCP 客户端通过标准输入发送请求；它不是单次查询命令。

## 可用工具

所有工具都不需要参数，只读取 recovery 能访问的状态：

| 工具 | 返回内容 |
| --- | --- |
| `get_build_info` | Skyward 版本、配置机型和目标固件版本 |
| `get_device_info` | 设备机型、Android 与系统版本、槽位、屏幕信息、电池状态和更新快照 |
| `get_boot_status` | 当前槽位、下次启动槽位、槽位启动状态和合并状态 |
| `list_partitions` | recovery 可见的分区名称 |
| `get_update_status` | Virtual A/B 快照及系统更新状态 |

如果某项设备信息在当前 recovery 中不可读，工具会返回相应错误；其他工具仍可以继续使用。

## 安全与测试

该接口只提供只读操作，不会扫描或读取分区内容，不更改启动槽位，不提交系统更新，也不会在后台启动刷写任务。Skyward recovery 自带 root ADB；手机连接期间，电脑上能访问 ADB 的用户也能在 shell 中以 root 操作设备，请只连接可信电脑。

MCP 协议处理、只读工具列表和边缘返回手势设有电脑端自动化测试。目前尚未在 PKR110 真机上验证 MCP 握手或这五项工具；详见[未实现与未验证事项](../../README.md#未实现与未验证事项)。
