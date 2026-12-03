# MCP diagnostics

Skyward provides read-only recovery diagnostics over LAN Streamable HTTP and USB ADB stdio. The build targets OnePlus Ace 5 Pro on PKR110_16.0.5.701(CN01), ColorOS 16 / Android 16.

## LAN connection

1. Connect the recovery and the computer to the same trusted Wi-Fi network.
2. Open Settings > Debugging > MCP and enable LAN MCP. The page shows the real endpoint and a new temporary access key.
3. Open the displayed /connect URL on the computer. Enter the key, test the connection, and copy the endpoint, key, or complete client configuration.
4. Choose Streamable HTTP in the MCP client and set the Authorization header to Bearer followed by the key.

The server uses port 47655 and the /mcp endpoint. It binds only to the current Wi-Fi address. Turning it off or changing the Wi-Fi address stops it and clears the key. HTTP is unencrypted, so use a trusted LAN. Router client isolation can prevent the connection.

The computer connection page's Copy configuration button copies the complete `mcpServers.skyward` JSON. Phone copies use the Recovery clipboard and can be pasted in Terminal. Computer copies use the browser clipboard, falling back to legacy copy when needed; the two clipboards are separate.

The transport returns JSON without a session ID. POST notifications return 202, and GET event streams return 405. Requests have size and timeout limits and validate Host, Origin and Bearer authentication. Physical-device and desktop-client compatibility remains unverified.

## USB ADB stdio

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
