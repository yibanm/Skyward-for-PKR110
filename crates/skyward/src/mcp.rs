//! A small stdio MCP server for read-only recovery diagnostics.

use anyhow::{Result, bail};
use serde_json::{Value, json};
#[cfg(target_os = "android")]
use std::io::{self, BufReader, BufWriter};
use std::io::{BufRead, Write};
#[cfg(target_os = "android")]
use std::path::Path;

pub mod lan;

/// Publish only the redacted UI checkpoint; the separate USB process reads it.
#[cfg(target_os = "android")]
pub fn publish_snapshot(app: &skyward_ui::App, now: u64) {
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    if now.saturating_sub(LAST.load(Ordering::Relaxed)) < 750 {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    let mut snapshot = skyward_ui::diagnostics::snapshot(app);
    snapshot["sampledAtUptimeMs"] = json!(now);
    let write = || -> Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open("/tmp/skyward-diagnostics.tmp")?;
        serde_json::to_writer(&mut file, &snapshot)?;
        file.flush()?;
        std::fs::rename(
            "/tmp/skyward-diagnostics.tmp",
            "/tmp/skyward-diagnostics.json",
        )?;
        Ok(())
    };
    let _ = write();
}

const PROTOCOL: &str = "2025-11-25";
const SUPPORTED_PROTOCOLS: [&str; 3] = [PROTOCOL, "2025-06-18", "2025-03-26"];

#[cfg(target_os = "android")]
pub fn run() -> Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve(
        BufReader::new(stdin.lock()),
        BufWriter::new(stdout.lock()),
        read_only_tool,
    )
}

fn serve<R, W>(
    mut input: R,
    mut output: W,
    mut call_tool: impl FnMut(&str) -> Result<Value>,
) -> Result<()>
where
    R: BufRead,
    W: Write,
{
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(request) => handle_request(request, &mut call_tool),
            Err(error) => Some(error_response(
                Value::Null,
                -32700,
                &format!("invalid JSON: {error}"),
            )),
        };
        if let Some(response) = response {
            serde_json::to_writer(&mut output, &response)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}

fn handle_request(
    request: Value,
    call_tool: &mut impl FnMut(&str) -> Result<Value>,
) -> Option<Value> {
    let id = request.get("id")?.clone();
    if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(error_response(id, -32600, "request must use JSON-RPC 2.0"));
    }
    let method = request.get("method").and_then(Value::as_str);
    let Some(method) = method else {
        return Some(error_response(id, -32600, "request must have a method"));
    };
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));

    let result = match method {
        "initialize" => initialize(&params),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => call(&params, call_tool),
        "notifications/initialized" => return None,
        _ => return Some(error_response(id, -32601, "method not found")),
    };

    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error_response(id, code, &message),
    })
}

fn initialize(params: &Value) -> std::result::Result<Value, (i32, String)> {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !SUPPORTED_PROTOCOLS.contains(&requested) {
        return Err((
            -32602,
            format!(
                "unsupported protocol version {requested:?}; supported versions: {}",
                SUPPORTED_PROTOCOLS.join(", ")
            ),
        ));
    }
    Ok(json!({
        "protocolVersion": requested,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "skyward-recovery", "version": env!("CARGO_PKG_VERSION") }
    }))
}

fn tools() -> Vec<Value> {
    [
        (
            "get_build_info",
            "Read the recovery version and target device. This tool does not modify the phone.",
        ),
        (
            "get_device_info",
            "Read device model, Android version, slot, display, and battery information.",
        ),
        (
            "get_boot_status",
            "Read the current and next boot slots and the bootloader's slot status.",
        ),
        (
            "list_partitions",
            "List partition names exposed by the recovery. No partition contents are read or changed.",
        ),
        (
            "get_update_status",
            "Read virtual A/B snapshot and merge status without starting or changing an update.",
        ),
    ]
    .into_iter()
    .chain(skyward_ui::diagnostics::TOOLS.iter().map(|(name, _)| (*name, "Read a live, read-only feature checkpoint. Passwords, keys and clipboard contents are redacted.")))
    .map(|(name, description)| {
        json!({
            "name": name,
            "description": description,
            "inputSchema": { "type": "object", "properties": {}, "required": [], "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false }
        })
    })
    .collect()
}

fn call(
    params: &Value,
    call_tool: &mut impl FnMut(&str) -> Result<Value>,
) -> std::result::Result<Value, (i32, String)> {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return Err((-32602, "tools/call requires a tool name".into()));
    };
    if !tools().iter().any(|tool| tool["name"] == name) {
        return Err((-32602, format!("unknown read-only tool {name:?}")));
    }
    if params.get("arguments").is_some_and(|args| {
        !args.is_object() || !args.as_object().is_some_and(serde_json::Map::is_empty)
    }) {
        return Err((-32602, "this read-only tool accepts no arguments".into()));
    }
    Ok(match call_tool(name) {
        Ok(value) => {
            json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).expect("JSON values serialize") }] })
        }
        Err(error) => {
            json!({ "content": [{ "type": "text", "text": format!("{error:#}") }], "isError": true })
        }
    })
}

fn error_response(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

#[cfg(target_os = "android")]
fn device_config() -> Result<skyward_config::DeviceConfig> {
    skyward_config::DeviceConfig::load(Path::new("/").join(skyward_config::ramdisk::CONFIG))
}

#[cfg(target_os = "android")]
pub fn read_only_tool(name: &str) -> Result<Value> {
    match name {
        "get_build_info" => {
            let config = device_config()?;
            Ok(json!({
                "version": skyward_info::VERSION,
                "device": config.device.model,
                "codename": config.device.codename,
                "stockBuild": config.stock.map(|stock| stock.version)
            }))
        }
        "get_device_info" => {
            let config = device_config()?;
            let info = skyward_info::collect(&config)?;
            Ok(json!({
                "model": info.model,
                "codename": info.codename,
                "android": info.android,
                "osVersion": info.os_version,
                "slot": info.slot.map(|slot| slot.suffix()),
                "display": info.panel,
                "battery": info.battery.map(|battery| json!({ "level": battery.level, "charging": battery.charging() })),
                "snapshot": format!("{:?}", info.snapshot)
            }))
        }
        "get_boot_status" => {
            let binder = skyward_binder::driver::Binder::open()?;
            let hardware = skyward_binder::driver::Binder::hardware()?;
            let control = skyward_vab::boot::BootControl::open(&binder, &hardware)?;
            let slots = control.slots()?;
            Ok(json!({
                "currentSlot": skyward_vab::current_slot()?.map(|slot| slot.suffix()),
                "nextSlot": slots.active.suffix(),
                "slots": {
                    "_a": { "bootable": slots.bootable[0], "successful": slots.successful[0] },
                    "_b": { "bootable": slots.bootable[1], "successful": slots.successful[1] }
                },
                "mergeStatus": format!("{:?}", control.merge_status()?)
            }))
        }
        "list_partitions" => {
            let parts = skyward_block::list_by_name(skyward_block::BY_NAME)?;
            Ok(json!({ "partitions": parts.into_iter().map(|part| part.name).collect::<Vec<_>>() }))
        }
        "get_update_status" => {
            let snapshot = skyward_vab::snapshot_state()?;
            let standing = match skyward_vab::current_slot()? {
                Some(slot) => format!("{:?}", skyward_vab::standing(slot)?),
                None => "not-ab".into(),
            };
            Ok(json!({ "snapshot": format!("{snapshot:?}"), "standing": standing }))
        }
        other => {
            let snapshot: Value = match std::fs::read("/tmp/skyward-diagnostics.json") {
                Ok(bytes) => serde_json::from_slice(&bytes)?,
                Err(_) => {
                    return Ok(
                        json!({"available":false,"source":"Recovery UI","reason":"No live UI checkpoint available; keep the Recovery interface running"}),
                    );
                }
            };
            let value = skyward_ui::diagnostics::select(&snapshot, other)
                .ok_or_else(|| anyhow::anyhow!("unknown read-only tool {other:?}"))?;
            let age = std::fs::metadata("/tmp/skyward-diagnostics.json")
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.elapsed().ok())
                .map(|age| age.as_millis() as u64);
            Ok(json!({"available":true,"source":"Recovery UI","snapshotAgeMs":age,"value":value}))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn exchange(requests: &str, mut tool: impl FnMut(&str) -> Result<Value>) -> Vec<Value> {
        let mut output = Vec::new();
        serve(Cursor::new(requests), &mut output, &mut tool).unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn negotiates_supported_protocol_and_lists_only_read_only_tools() {
        let responses = exchange(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-11-25\"}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
            |_| Ok(Value::Null),
        );
        assert_eq!(responses[0]["result"]["protocolVersion"], PROTOCOL);
        let tools = responses[1]["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 5 + skyward_ui::diagnostics::TOOLS.len());
        assert!(
            tools
                .iter()
                .all(|tool| tool["inputSchema"]["additionalProperties"] == false)
        );
        assert!(tools.iter().all(|tool| {
            tool["inputSchema"]["properties"]
                .as_object()
                .unwrap()
                .is_empty()
        }));
        assert!(
            tools
                .iter()
                .all(|tool| tool["annotations"]["readOnlyHint"] == true)
        );
        assert!(
            tools
                .iter()
                .all(|tool| tool["annotations"]["destructiveHint"] == false)
        );
    }

    #[test]
    fn calls_each_advertised_read_only_tool() {
        let requests = tools()
            .iter()
            .enumerate()
            .map(|(index, tool)| {
                json!({
                    "jsonrpc": "2.0",
                    "id": index,
                    "method": "tools/call",
                    "params": { "name": tool["name"], "arguments": {} }
                })
                .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut called = Vec::new();
        let responses = exchange(&requests, |name| {
            called.push(name.to_owned());
            Ok(json!({ "tool": name }))
        });
        assert_eq!(called.len(), 5 + skyward_ui::diagnostics::TOOLS.len());
        assert!(
            responses
                .iter()
                .all(|response| response["result"]["content"][0]["type"] == "text")
        );
    }

    #[test]
    fn rejects_protocol_versions_the_legacy_server_does_not_support() {
        let responses = exchange(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2026-07-28\"}}\n",
            |_| Ok(Value::Null),
        );
        assert_eq!(responses[0]["error"]["code"], -32602);
    }

    #[test]
    fn calls_a_read_only_tool_and_returns_tool_failures_as_is_error() {
        let responses = exchange(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"get_build_info\",\"arguments\":{}}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"get_device_info\",\"arguments\":{}}}\n",
            |name| {
                if name == "get_build_info" {
                    Ok(json!({ "version": "0.5.1" }))
                } else {
                    bail!("device information is unavailable")
                }
            },
        );
        assert_eq!(
            responses[0]["result"]["content"][0]["text"],
            "{\n  \"version\": \"0.5.1\"\n}"
        );
        assert_eq!(responses[1]["result"]["isError"], true);
    }

    #[test]
    fn rejects_mutating_or_unknown_tool_requests_and_ignores_notifications() {
        let responses = exchange(
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"wipe\",\"arguments\":{}}}\n{\"jsonrpc\":\"2.0\",\"id\":\"x\",\"method\":\"tools/call\",\"params\":{\"name\":\"list_partitions\",\"arguments\":{\"path\":\"/data\"}}}\n",
            |_| Ok(Value::Null),
        );
        assert_eq!(responses.len(), 2);
        assert_eq!(responses[0]["error"]["code"], -32602);
        assert_eq!(responses[1]["error"]["code"], -32602);
    }

    #[test]
    fn rejects_requests_that_do_not_use_json_rpc_2() {
        let responses = exchange("{\"id\":1,\"method\":\"ping\"}\n", |_| Ok(Value::Null));
        assert_eq!(responses[0]["error"]["code"], -32600);
    }

    #[test]
    fn malformed_json_gets_a_parse_error() {
        let responses = exchange("not JSON\n", |_| Ok(Value::Null));
        assert_eq!(responses[0]["error"]["code"], -32700);
    }
}
