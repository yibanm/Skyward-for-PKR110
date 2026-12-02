# MCP diagnostics

Skyward provides a read-only MCP service in recovery. It uses stdio, started by a computer over USB ADB. It opens no network port and has no erase, partition-flash, install, backup-restore or reboot operation.

On the phone, open **Settings → Debugging → MCP** to see the connection command and tool scope. The MCP client still runs on the computer; the recovery page does not start a client.

## Requirements

- The phone is running Skyward recovery and connected to the computer over USB.
- Android Platform Tools are installed and `adb devices` lists the phone.
- The MCP client supports stdio servers and can start a local command.

## Configure an MCP client

Add this server to the client's MCP configuration:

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

If the client cannot find `adb`, set `command` to the absolute path of the local executable. Save the configuration and restart the MCP client. Running `adb shell /system/bin/recovery mcp` by itself is not a one-shot command: it waits for MCP requests on standard input.

## Available tools

Every tool takes no arguments and reads only state available in recovery:

| Tool | Returns |
| --- | --- |
| `get_build_info` | Skyward version, configured device and target firmware |
| `get_device_info` | Device model, Android and system versions, slot, screen, battery and update snapshot |
| `get_boot_status` | Current and next slot, boot status for each slot and merge state |
| `list_partitions` | Partition names visible to recovery |
| `get_update_status` | Virtual A/B snapshot and system update status |

A tool reports an error if its device information cannot be read in the current recovery; other tools remain available.

## Safety and testing

The interface exposes read-only operations. It does not scan or read partition contents, change the boot slot, submit a system update or start a flashing job. Skyward recovery provides root ADB; while the phone is connected, anyone with access to the computer can already use a root shell on it. Connect it only to a trusted computer.

The MCP protocol handler, read-only tool list and edge-back gestures have desktop automated tests. The MCP handshake and all five tools have not yet been tested on a physical PKR110. See [what is not implemented or verified](../../README.en.md#not-implemented-and-not-yet-verified).
