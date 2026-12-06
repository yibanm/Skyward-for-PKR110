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

Configure USB stdio on the computer using the example above; the obsolete pre-copy control has been removed. An Android preview LAN address and temporary token cannot be reused after rebooting into Recovery.

## Edit and transfer the active configuration

Long-press the active address or key to edit it with the original UI keyboard. Endpoints must use the device IP or loopback, ports 1024–65535 and a 32–128 character visible ASCII key. Saving restarts the actual listener; failures attempt to restore the old service. Explicitly edited ports and keys persist. Default random tokens remain session scoped, and Android and Recovery keep separate credentials.

“Send to computer / Download” saves the active JSON on the phone (`Download/Skyward/` on Android, `Download/` in unlocked Recovery storage) and offers the computer connection-page address. Open `/connect` on the computer, enter the current key and download into the browser's configured download folder, normally Downloads. This requires the computer connection page rather than an automatic push to an arbitrary computer. On Android, if an earlier installation still owns the same filename, the export notification shows the new name. Subsequent exports update that file. Export again after edits; configuration files contain the access key.

## Available tools

All 18 status-query tools take no arguments. Five read build or device information and thirteen return redacted status. The complete page inventory classifies operation risk separately; mount, wipe, install, restore, terminal and reboot are never classified as read-only operations or exposed for remote execution. Recovery snapshots are sampled about every 750 ms and include their source and age. Android preview snapshots are explicitly marked as sandbox state. A checkpoint being available does not mean its operation has passed testing.

| Tool | Returns |
| --- | --- |
| `get_build_info` | Skyward version, configured device and target firmware |
| `get_device_info` | Device model, Android and system versions, slot, screen, battery and update snapshot |
| `get_boot_status` | Current and next slot, boot status for each slot and merge state |
| `list_partitions` | Partition names visible to recovery |
| `get_update_status` | Virtual A/B snapshot and system update status |
| `get_feature_inventory` | All page checkpoints, additional features and availability |
| `get_ui_status` | Current page, popup, control centre, scroll and display |
| `get_settings_status` | Language, theme, brightness, vibration, timeout and time zone |
| `get_navigation_status` | Gesture or virtual navigation and Back position |
| `get_wlan_status` | Connection stage, remembered count and auto-connect setting |
| `get_module_status` | Modules, disabled flags and pending removal |
| `get_file_manager_status` | Folder, picker, sorting, favourites and file work |
| `get_backup_status` | Selected partitions, compression, verification and progress |
| `get_decryption_status` | Decryption state without entered credentials |
| `get_log_status` | Selected logs and export target |
| `get_capture_status` | Floating button, capture menu and GIF state |
| `get_mcp_status` | Service state and secret presence without exposing secrets |
| `get_diagnostic_snapshot` | One redacted snapshot restricted to the safe query domains |

A tool reports an error if its device information cannot be read in the current recovery; other tools remain available.

## Safety and testing

The interface exposes read-only operations. It does not scan or read partition contents, change the boot slot, submit a system update or start a flashing job. Skyward recovery provides root ADB; while the phone is connected, anyone with access to the computer can already use a root shell on it. Connect it only to a trusted computer.

The MCP protocol handler, read-only tool list and edge-back gestures have desktop automated tests. The Recovery MCP handshake and all 18 query tools have not yet been tested on a physical PKR110. See [what is not implemented or verified](../../README.en.md#not-implemented-and-not-yet-verified).
