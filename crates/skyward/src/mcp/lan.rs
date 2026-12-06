//! Stateless Streamable HTTP with bounded requests and Bearer authentication.

use super::*;
use anyhow::{Context, ensure};
use std::io::{BufReader, Read};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const PORT: u16 = 47655;
const MAX_BODY: usize = 65536;

pub struct Server {
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    pub fn start(
        address: Ipv4Addr,
        token: String,
        call: fn(&str) -> Result<Value>,
    ) -> Result<Self> {
        Self::start_at(address, PORT, token, call)
    }

    pub fn start_at(address: Ipv4Addr, port: u16, token: String, call: fn(&str) -> Result<Value>) -> Result<Self> {
        ensure!(
            address.is_private() || address.is_link_local() || address.is_loopback(),
            "MCP requires a local network address"
        );
        ensure!(skyward_ui::mcp_key::valid(&token), "Enter a nonempty single-line key");
        ensure!(port >= 1024, "Use an unprivileged MCP port");
        let listener =
            TcpListener::bind(SocketAddrV4::new(address, port)).context("listen for LAN MCP")?;
        listener.set_nonblocking(true)?;
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        let authority = format!("{address}:{port}");
        let thread = thread::Builder::new()
            .name("mcp LAN".into())
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                            let _ = connection(&mut stream, &token, &authority, call);
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(50))
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            stopped,
            thread: Some(thread),
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn response(output: &mut impl Write, status: &str, content_type: &str, body: &[u8]) -> Result<()> {
    write!(
        output,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    output.write_all(body)?;
    output.flush()?;
    Ok(())
}

fn connection(
    stream: &mut TcpStream,
    token: &str,
    authority: &str,
    call: fn(&str) -> Result<Value>,
) -> Result<()> {
    let mut reader = BufReader::new(stream);
    // Limit the header as well as the body, including an unterminated line.
    let mut header = Vec::new();
    while !header.ends_with(b"\r\n\r\n") && header.len() <= 8192 {
        let mut byte = [0];
        if reader.read(&mut byte)? == 0 {
            return Ok(());
        }
        header.push(byte[0]);
    }
    let output = reader.get_mut();
    if header.len() > 8192 {
        return response(
            output,
            "431 Request Header Fields Too Large",
            "text/plain",
            b"Header too large",
        );
    }
    let text = std::str::from_utf8(&header)?;
    let mut lines = text.split("\r\n");
    let start: Vec<_> = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    if start.len() != 3 {
        return response(output, "400 Bad Request", "text/plain", b"Invalid request");
    }
    let headers: Vec<_> = lines
        .filter(|line| !line.is_empty())
        .filter_map(|line| line.split_once(':'))
        .collect();
    let get = |name: &str| {
        headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim())
    };
    let unique = |name: &str| {
        headers
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case(name))
            .count()
            <= 1
    };
    if !["authorization", "content-length", "host", "origin"]
        .iter()
        .all(|name| unique(name))
        || get("transfer-encoding").is_some()
    {
        return response(
            output,
            "400 Bad Request",
            "text/plain",
            b"Ambiguous headers",
        );
    }
    if get("host") != Some(authority)
        || get("origin").is_some_and(|origin| origin != format!("http://{authority}"))
    {
        return response(
            output,
            "403 Forbidden",
            "text/plain",
            b"Origin or Host rejected",
        );
    }
    if start[0] == "GET" && start[1] == "/connect" {
        return response(
            output,
            "200 OK",
            "text/html; charset=utf-8",
            CONNECT.as_bytes(),
        );
    }
    let supplied = get("authorization")
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default();
    let token = skyward_ui::mcp_key::bearer(token);
    let matched = supplied.len() == token.len()
        && supplied
            .bytes()
            .zip(token.bytes())
            .fold(0u8, |different, (a, b)| different | (a ^ b))
            == 0;
    if !matched {
        return response(
            output,
            "401 Unauthorized",
            "text/plain",
            b"A Bearer access key is required",
        );
    }
    if start[0] == "GET" && start[1] == "/config" {
        let config = json!({"mcpServers": {"skyward": {
            "type": "http", "url": format!("http://{authority}/mcp"),
            "headers": {"Authorization": format!("Bearer {token}")}
        }}});
        return response(
            output,
            "200 OK",
            "application/json; charset=utf-8",
            &serde_json::to_vec_pretty(&config)?,
        );
    }
    if start[1] != "/mcp" {
        return response(output, "404 Not Found", "text/plain", b"Not found");
    }
    if start[0] != "POST" {
        return response(
            output,
            "405 Method Not Allowed",
            "text/plain",
            b"Use POST for stateless MCP requests",
        );
    }
    if get("content-type").is_none_or(|value| {
        value.split(';').next().unwrap_or_default().trim() != "application/json"
    }) {
        return response(
            output,
            "415 Unsupported Media Type",
            "text/plain",
            b"Use application/json",
        );
    }
    if get("mcp-protocol-version").is_some_and(|version| !SUPPORTED_PROTOCOLS.contains(&version)) {
        return response(
            output,
            "400 Bad Request",
            "text/plain",
            b"Unsupported MCP protocol version",
        );
    }
    let length = match get("content-length").and_then(|value| value.parse::<usize>().ok()) {
        Some(length) if length <= MAX_BODY => length,
        _ => {
            return response(
                output,
                "413 Content Too Large",
                "text/plain",
                b"Use a bounded Content-Length",
            );
        }
    };
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    let reply = match serde_json::from_slice::<Value>(&body) {
        Ok(request) if request.is_object() => handle_request(request, &mut |name| call(name)),
        Ok(_) => Some(error_response(
            Value::Null,
            -32600,
            "expected one JSON-RPC object",
        )),
        Err(_) => Some(error_response(Value::Null, -32700, "invalid JSON")),
    };
    match reply {
        Some(reply) => response(
            reader.get_mut(),
            "200 OK",
            "application/json",
            &serde_json::to_vec(&reply)?,
        ),
        None => response(reader.get_mut(), "202 Accepted", "text/plain", b""),
    }
}

const CONNECT: &str = r#"<!doctype html><html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Skyward MCP</title>
<style>body{font:16px system-ui;background:#f3f5f8;color:#18202c;max-width:640px;margin:40px auto;padding:24px}h1{font-size:28px}input{display:block;box-sizing:border-box;width:100%;padding:14px;font:inherit;margin:8px 0}button{padding:12px 20px;margin:8px 8px 20px 0;border:0;border-radius:8px;background:#1467df;color:white;font:inherit}button:disabled{background:#aab5c6;color:#fff;cursor:not-allowed}pre{white-space:pre-wrap;overflow-wrap:anywhere}label{display:block;margin-top:20px}</style>
<h1>Skyward MCP</h1><p>电脑和手机连接同一局域网，在 Recovery 的 MCP 页面查看密钥。</p>
<label for="address">MCP 地址</label><input id="address" readonly><button onclick="copy('address')">复制地址</button>
<label for="key">访问密钥</label><input id="key" autocomplete="off" spellcheck="false"><button onclick="copy('key')">复制密钥</button><button onclick="check()">测试连接</button><p id="status" role="status"></p>
<p>传输方式选择 Streamable HTTP，请求头使用 Authorization: Bearer 加上访问密钥。</p><label for="config">MCP 客户端配置</label><pre id="config"></pre>
<button id="copy-config" onclick="copyConfig()" disabled>复制配置</button>
<button id="download-config" onclick="downloadConfig()" disabled>下载配置文件</button>
<script>
function wire(s){if(s.length && !s.startsWith('skw~') && /^[A-Za-z0-9._~+/=\-]+$/.test(s))return s;return 'skw~'+Array.from(new TextEncoder().encode(s),b=>b.toString(16).padStart(2,'0')).join('')}

address.value=location.origin+'/mcp';
function config(){document.getElementById('config').textContent=JSON.stringify({mcpServers:{skyward:{type:'http',url:address.value,headers:{Authorization:'Bearer '+wire(key.value)}}}},null,2);document.getElementById('copy-config').disabled=document.getElementById('download-config').disabled=!key.value.trim()}
key.addEventListener('input',config);config();
async function copyText(text){try{if(navigator.clipboard&&window.isSecureContext){await navigator.clipboard.writeText(text)}else{const temporary=document.createElement('textarea');temporary.value=text;temporary.style.position='fixed';temporary.style.left='-9999px';document.body.appendChild(temporary);temporary.focus();temporary.select();const copied=document.execCommand('copy');temporary.remove();if(!copied)throw Error('copy')}}catch(e){statusText('复制失败，请手动选择文本复制');return false}statusText('已复制');return true}
async function copy(id){return copyText(document.getElementById(id).value)}
async function copyConfig(){if(!key.value.trim()){statusText('请先填写 Recovery 页面显示的访问密钥');key.focus();return false}return copyText(document.getElementById('config').textContent)}
async function downloadConfig(){try{const r=await fetch('/config',{headers:{Authorization:'Bearer '+wire(key.value)}});if(!r.ok)throw Error('HTTP '+r.status);const blob=await r.blob(),url=URL.createObjectURL(blob),a=document.createElement('a');a.href=url;a.download='skyward-mcp.json';a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);statusText('配置文件已下载到电脑')}catch(e){statusText('下载失败 · '+e.message)}}
function statusText(text){document.getElementById('status').textContent=text}
async function check(){try{const r=await fetch('/mcp',{method:'POST',headers:{'Content-Type':'application/json','Authorization':'Bearer '+wire(key.value)},body:JSON.stringify({jsonrpc:'2.0',id:1,method:'initialize',params:{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'connection-check',version:'1'}}})});if(!r.ok)throw Error('HTTP '+r.status);const j=await r.json();if(j.error)throw Error(j.error.message);statusText('连接成功 · '+j.result.serverInfo.version)}catch(e){statusText('连接失败 · '+e.message)}}
</script></html>"#;

#[cfg(test)]
mod tests {
    use super::*;
    fn call(_: &str) -> Result<Value> {
        Ok(json!({"ok":true}))
    }

    #[test]
    fn starting_and_stopping_releases_the_listener_and_rejects_public_addresses() {
        let token = "test-access-key-with-32-characters".to_string();
        assert!(Server::start(Ipv4Addr::new(8, 8, 8, 8), token.clone(), call).is_err());
        let server = Server::start(Ipv4Addr::LOCALHOST, token, call).unwrap();
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).is_ok());
        drop(server);
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).is_err());
    }

    fn exchange(request: String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let thread = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            connection(
                &mut socket,
                "test-access-key-with-32-characters",
                "127.0.0.1",
                call,
            )
            .unwrap();
        });
        let mut socket = TcpStream::connect(address).unwrap();
        socket.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).unwrap();
        thread.join().unwrap();
        response
    }

    #[test]
    fn refuses_unauthorized_and_cross_origin_requests_and_serves_json_rpc() {
        assert!(
            exchange("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\n\r\n".into())
                .starts_with("HTTP/1.1 401")
        );
        assert!(
            exchange(
                "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://evil.example\r\n\r\n"
                    .into()
            )
            .starts_with("HTTP/1.1 403")
        );
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let response = exchange(format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer test-access-key-with-32-characters\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ));
        assert!(response.starts_with("HTTP/1.1 200"));
        let value: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            value["result"]["tools"].as_array().unwrap().len(),
            5 + skyward_ui::diagnostics::TOOLS.len()
        );
    }

    #[test]
    fn configuration_download_requires_authentication_and_contains_the_live_endpoint() {
        assert!(
            exchange("GET /config HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n".into())
                .starts_with("HTTP/1.1 401")
        );
        let response = exchange("GET /config HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer test-access-key-with-32-characters\r\n\r\n".into());
        assert!(response.starts_with("HTTP/1.1 200"));
        let value: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            value["mcpServers"]["skyward"]["url"],
            "http://127.0.0.1/mcp"
        );
        assert!(
            value["mcpServers"]["skyward"]["headers"]["Authorization"]
                .as_str()
                .unwrap()
                .starts_with("Bearer ")
        );
    }
}
