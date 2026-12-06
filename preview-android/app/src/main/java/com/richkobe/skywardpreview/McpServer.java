package com.richkobe.skywardpreview;

import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.net.ConnectivityManager;
import android.net.LinkAddress;
import android.net.LinkProperties;
import android.os.BatteryManager;
import android.os.Build;
import android.os.StatFs;
import android.util.Base64;
import org.json.JSONArray;
import org.json.JSONObject;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.*;
import java.util.concurrent.*;

/** Stateless Streamable HTTP, with bounded requests and the Recovery tool names. */
final class McpServer implements AutoCloseable {
    static final int PORT = 47655;
    static final String PROTOCOL = "2025-11-25";
    static final String[] TOOLS = {"get_build_info", "get_device_info", "get_boot_status", "list_partitions", "get_update_status",
        "get_feature_inventory", "get_ui_status", "get_settings_status", "get_navigation_status", "get_wlan_status", "get_module_status",
        "get_file_manager_status", "get_backup_status", "get_decryption_status",
        "get_log_status", "get_capture_status", "get_mcp_status", "get_diagnostic_snapshot"};
    static final String[] SECTIONS = {"features", "ui", "settings", "navigation", "wlan", "modules", "files", "backup", "decryption", "logs", "capture", "mcp", "all"};
    private final Context context;
    private final int port;
    private final String advertisedHost;
    private final ServerSocket listener;
    private final Thread acceptor;
    private final ThreadPoolExecutor clients = new ThreadPoolExecutor(2, 4, 20, TimeUnit.SECONDS,
        new ArrayBlockingQueue<>(8), new ThreadPoolExecutor.AbortPolicy());
    private volatile String token = newToken();
    private volatile boolean closed;
    volatile int requests;

    McpServer(Context context) throws IOException {
        this(context, rememberedAddress(context), context.getSharedPreferences("mcp-connection",Context.MODE_PRIVATE).getString("key",""));
    }
    private static String rememberedAddress(Context context) {
        String saved=context.getSharedPreferences("mcp-connection",Context.MODE_PRIVATE).getString("address","");
        if(saved.isEmpty()) return "http://"+host(context)+":"+PORT+"/mcp";
        try { URL url=new URL(saved); String target=url.getHost().equals("127.0.0.1")?"127.0.0.1":host(context); return "http://"+target+":"+url.getPort()+"/mcp"; }
        catch(Exception ignored) { return "http://"+host(context)+":"+PORT+"/mcp"; }
    }
    static String wireKey(String raw) {
        if(!raw.startsWith("skw~") && raw.matches("[A-Za-z0-9._~+/=-]+")) return raw;
        char[] hex="0123456789abcdef".toCharArray(); StringBuilder out=new StringBuilder("skw~");
        for(byte b:raw.getBytes(StandardCharsets.UTF_8)) out.append(hex[(b & 255) >>> 4]).append(hex[b & 15]);
        return out.toString();
    }
    static void validateConfiguration(Context context,String address,String key) throws IOException {
        URL url=new URL(address);
        if(!"http".equals(url.getProtocol()) || !"/mcp".equals(url.getPath()) || url.getQuery()!=null || url.getRef()!=null || url.getUserInfo()!=null || url.getPort()<1024 || url.getPort()>65535) throw new IOException("Use http://<device-ip>:<port>/mcp");
        String wanted=url.getHost();
        if(!wanted.equals(host(context)) && !wanted.equals("127.0.0.1") && !wanted.equals("localhost")) throw new IOException("Address must be this device's IP or 127.0.0.1");
        if(key == null || key.trim().isEmpty() || key.getBytes(StandardCharsets.UTF_8).length>1024 || key.codePoints().anyMatch(Character::isISOControl)) throw new IOException("Enter a nonempty single-line key");
    }
    McpServer(Context context,String address,String chosenKey) throws IOException {
        this.context = context.getApplicationContext();
        if(chosenKey.isEmpty()) chosenKey=newToken();
        validateConfiguration(context,address,chosenKey);
        URL url=new URL(address); port=url.getPort(); advertisedHost=url.getHost(); token=chosenKey;
        listener = new ServerSocket();
        listener.setReuseAddress(true);
        listener.bind(new InetSocketAddress(advertisedHost.equals("127.0.0.1") || advertisedHost.equals("localhost") ? "127.0.0.1" : "0.0.0.0", port), 8);
        acceptor = new Thread(() -> {
            while (!closed) {
                try {
                    Socket socket = listener.accept();
                    try { clients.execute(() -> serve(socket)); }
                    catch (RejectedExecutionException busy) { socket.close(); }
                } catch (IOException error) { if (!closed) android.util.Log.w("SkywardMCP", "accept", error); }
            }
        }, "Skyward-MCP");
        acceptor.start();
    }

    String token() { return token; }
    void rotateKey() { token = newToken(); }
    private static String newToken() {
        byte[] random = new byte[32];
        new SecureRandom().nextBytes(random);
        return Base64.encodeToString(random, Base64.NO_WRAP | Base64.URL_SAFE | Base64.NO_PADDING);
    }
    static String host(Context context) {
        ConnectivityManager cm = context.getSystemService(ConnectivityManager.class);
        LinkProperties properties = cm.getLinkProperties(cm.getActiveNetwork());
        if (properties != null) for (LinkAddress link : properties.getLinkAddresses()) {
            InetAddress address = link.getAddress();
            if (address instanceof Inet4Address && address.isSiteLocalAddress()) return address.getHostAddress();
        }
        try {
            for (NetworkInterface network : Collections.list(NetworkInterface.getNetworkInterfaces())) {
                if (!network.isUp() || network.isLoopback() || !network.getName().startsWith("wlan")) continue;
                for (InetAddress address : Collections.list(network.getInetAddresses()))
                    if (address instanceof Inet4Address && address.isSiteLocalAddress()) return address.getHostAddress();
            }
        } catch (Exception ignored) { }
        return "127.0.0.1";
    }
    String address() { return "http://" + advertisedHost + ":" + port + "/mcp"; }
    static JSONObject config(String address, String key) {
        return PreviewState.json("mcpServers", PreviewState.json("skyward", PreviewState.json(
            "type", "http", "url", address, "headers", PreviewState.json("Authorization", "Bearer " + wireKey(key)))));
    }
    String configuration() { try { return config(address(), token).toString(2); } catch (Exception e) { throw new IllegalStateException(e); } }

    private void serve(Socket socket) {
        try (socket) {
            socket.setSoTimeout(4000);
            InputStream input = new BufferedInputStream(socket.getInputStream());
            OutputStream output = socket.getOutputStream();
            ByteArrayOutputStream head = new ByteArrayOutputStream();
            int matched = 0;
            byte[] end = {'\r', '\n', '\r', '\n'};
            while (matched < 4) {
                int next = input.read();
                if (next < 0) return;
                head.write(next);
                if (head.size() > 8192) { respond(output, 431, "text/plain", "Header too large"); return; }
                matched = next == end[matched] ? matched + 1 : (next == '\r' ? 1 : 0);
            }
            String[] lines = head.toString(StandardCharsets.US_ASCII.name()).split("\r\n");
            String[] start = lines[0].split(" ");
            if (start.length != 3) { respond(output, 400, "text/plain", "Bad request"); return; }
            Map<String, String> headers = new HashMap<>();
            for (int i = 1; i < lines.length; i++) {
                int colon = lines[i].indexOf(':');
                if (colon < 1) { respond(output, 400, "text/plain", "Bad header"); return; }
                String key = lines[i].substring(0, colon).toLowerCase(Locale.ROOT);
                if (headers.put(key, lines[i].substring(colon + 1).trim()) != null) {
                    respond(output, 400, "text/plain", "Duplicate header"); return;
                }
            }
            String localHost = socket.getLocalAddress().getHostAddress();
            Set<String> authorities = new HashSet<>(Arrays.asList(localHost + ":" + port, advertisedHost + ":" + port,
                host(context) + ":" + port, "127.0.0.1:" + port, "localhost:" + port));
            String authority = headers.getOrDefault("host", "");
            if (!authorities.contains(authority)) { respond(output, 403, "text/plain", "Invalid host"); return; }
            String origin = headers.get("origin");
            if (origin != null && !origin.equals("http://" + authority)) {
                respond(output, 403, "text/plain", "Invalid origin"); return;
            }
            String path = start[1];
            if ("GET".equals(start[0]) && ("/connect".equals(path) || "/".equals(path))) {
                String html;
                try (InputStream asset = context.getAssets().open("connect.html")) {
                    html = new String(readBounded(asset, 65536), StandardCharsets.UTF_8);
                }
                respond(output, 200, "text/html; charset=utf-8", html); return;
            }
            String expected = "Bearer " + wireKey(token);
            if (!MessageDigest.isEqual(expected.getBytes(StandardCharsets.UTF_8),
                headers.getOrDefault("authorization", "").getBytes(StandardCharsets.UTF_8))) {
                respond(output, 401, "application/json", "{\"error\":\"Access key required\"}"); return;
            }
            if ("GET".equals(start[0]) && "/config".equals(path)) {
                respond(output, 200, "application/json; charset=utf-8", config("http://" + authority + "/mcp", token).toString(2)); return;
            }
            if (!"/mcp".equals(path)) { respond(output, 404, "text/plain", "Not found"); return; }
            if (!"POST".equals(start[0])) { respond(output, 405, "text/plain", "Use POST for stateless MCP"); return; }
            if (!headers.getOrDefault("content-type", "").split(";")[0].trim().equalsIgnoreCase("application/json")) {
                respond(output, 415, "text/plain", "Use application/json"); return;
            }
            String protocol = headers.get("mcp-protocol-version");
            if (protocol != null && !supported(protocol)) { respond(output, 400, "text/plain", "Unsupported MCP protocol"); return; }
            if (headers.containsKey("transfer-encoding")) { respond(output, 400, "text/plain", "Content-Length required"); return; }
            int length;
            try { length = Integer.parseInt(headers.getOrDefault("content-length", "-1")); }
            catch (NumberFormatException e) { length = -1; }
            if (length < 0) { respond(output, 411, "text/plain", "Content-Length required"); return; }
            if (length > 65536) { respond(output, 413, "text/plain", "Body too large"); return; }
            byte[] body = new byte[length];
            int read = 0;
            while (read < length) { int count = input.read(body, read, length - read); if (count < 0) return; read += count; }
            JSONObject request;
            try { request = new JSONObject(new String(body, StandardCharsets.UTF_8)); }
            catch (Exception e) { respond(output, 200, "application/json", error(JSONObject.NULL, -32700, "Invalid JSON").toString()); return; }
            requests++;
            JSONObject response = handle(request);
            respond(output, response == null ? 202 : 200, "application/json", response == null ? "" : response.toString());
        } catch (Exception error) {
            // Never log headers, tokens, or request bodies.
            if (!closed) android.util.Log.d("SkywardMCP", error.getClass().getSimpleName());
        }
    }

    private static byte[] readBounded(InputStream in, int limit) throws IOException {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[4096];
        for (int count; (count = in.read(buffer)) != -1;) {
            if (output.size() + count > limit) throw new IOException("Asset too large");
            output.write(buffer, 0, count);
        }
        return output.toByteArray();
    }
    private static void respond(OutputStream output, int code, String type, String value) throws IOException {
        byte[] bytes = value.getBytes(StandardCharsets.UTF_8);
        String reason = switch (code) { case 200 -> "OK"; case 202 -> "Accepted"; case 401 -> "Unauthorized";
            case 403 -> "Forbidden"; case 404 -> "Not Found"; case 405 -> "Method Not Allowed";
            case 413 -> "Payload Too Large"; default -> "Request Error"; };
        output.write(("HTTP/1.1 " + code + " " + reason + "\r\nContent-Type: " + type +
            "\r\nContent-Length: " + bytes.length + "\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff" +
            "\r\nContent-Security-Policy: default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-ancestors 'none'" +
            "\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
        output.write(bytes); output.flush();
    }
    private static JSONObject safeSnapshot(JSONObject snapshot) {
        JSONObject safe=new JSONObject();
        for(String section:SECTIONS) if(!"all".equals(section) && snapshot.has(section)) try {safe.put(section,snapshot.get(section));} catch(Exception ignored) {}
        for(String field:new String[]{"schemaVersion","source","sampledAtUptimeMs"}) if(snapshot.has(field)) try {safe.put(field,snapshot.get(field));} catch(Exception ignored) {}
        return safe;
    }
    private static boolean supported(String protocol) {
        return PROTOCOL.equals(protocol) || "2025-06-18".equals(protocol) || "2025-03-26".equals(protocol);
    }
    private static JSONObject error(Object id, int code, String message) {
        return PreviewState.json("jsonrpc", "2.0", "id", id, "error", PreviewState.json("code", code, "message", message));
    }
    JSONObject handle(JSONObject request) {
        Object id = request.opt("id");
        if (id == null) return null;
        if (!"2.0".equals(request.optString("jsonrpc"))) return error(id, -32600, "Use JSON-RPC 2.0");
        JSONObject params = request.optJSONObject("params");
        if (params == null) params = new JSONObject();
        Object result;
        switch (request.optString("method")) {
            case "initialize":
                String protocol = params.optString("protocolVersion");
                if (!supported(protocol)) return error(id, -32602, "Unsupported protocol version");
                result = PreviewState.json("protocolVersion", protocol, "capabilities", PreviewState.json("tools", PreviewState.json("listChanged", false)),
                    "serverInfo", PreviewState.json("name", "skyward-android-preview", "version", "0.5.1-preview.4"),
                    "instructions", "Android 交互预览。设备信息来自当前 Android；Recovery 专属状态不可读取时明确返回 unavailable。");
                break;
            case "ping": result = new JSONObject(); break;
            case "tools/list":
                JSONArray tools = new JSONArray();
                String[] descriptions = {"Read this APK's build and target information.", "Read the actual Android device and battery information.",
                    "Read the Android boot slot property. Recovery boot-control status is unavailable.", "List readable partition names without root or content access.",
                    "Report availability of Recovery snapshot status in this Android preview."};
                for (int i = 0; i < TOOLS.length; i++) tools.put(PreviewState.json("name", TOOLS[i], "description", i < descriptions.length ? descriptions[i] : "Read-only checkpoint for " + SECTIONS[i-5] + ". Android values are preview sandbox state; secrets are redacted.",
                    "inputSchema", PreviewState.json("type", "object", "properties", new JSONObject(), "required", new JSONArray(), "additionalProperties", false),
                    "annotations", PreviewState.json("readOnlyHint", true, "destructiveHint", false, "idempotentHint", true, "openWorldHint", false)));
                result = PreviewState.json("tools", tools); break;
            case "tools/call":
                String name = params.optString("name");
                if (!Arrays.asList(TOOLS).contains(name)) return error(id, -32602, "Unknown read-only tool");
                Object arguments = params.opt("arguments");
                if (arguments != null && (!(arguments instanceof JSONObject) || ((JSONObject) arguments).length() != 0))
                    return error(id, -32602, "This tool accepts no arguments");
                String text;
                try { text = diagnostic(name).toString(2); }
                catch (Exception e) { text = "Diagnostic unavailable: " + e.getClass().getSimpleName(); }
                result = PreviewState.json("content", new JSONArray().put(PreviewState.json("type", "text", "text", text))); break;
            default: return error(id, -32601, "Method not found");
        }
        return PreviewState.json("jsonrpc", "2.0", "id", id, "result", result);
    }

    JSONObject diagnostic(String name) {
        int index = Arrays.asList(TOOLS).indexOf(name);
        if (index >= 5) {
            JSONObject snapshot = RecoveryActivity.diagnosticSnapshot;
            if (snapshot == null) return PreviewState.json("available", false, "source", "Android preview sandbox", "reason", "Open the preview Activity to sample current UI state");
            String section = SECTIONS[index-5];
            return PreviewState.json("available", true, "source", "Android preview sandbox", "sampledAtUptimeMs", snapshot.optLong("sampledAtUptimeMs"), "value", "all".equals(section) ? safeSnapshot(snapshot) : snapshot.optJSONObject(section));
        }
        switch (name) {
            case "get_build_info": return PreviewState.json("version", "0.5.1-preview.4", "runtime", "android-preview",
                "targetDevice", "OnePlus Ace 5 Pro (PKR110)", "targetFirmware", "PKR110_16.0.5.701(CN01)", "recoveryOperations", "simulated in app only");
            case "get_device_info":
                Intent battery = context.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
                StatFs disk = new StatFs(context.getFilesDir().getAbsolutePath());
                return PreviewState.json("source", "Android APIs", "model", Build.MODEL, "manufacturer", Build.MANUFACTURER,
                    "device", Build.DEVICE, "android", Build.VERSION.RELEASE, "sdk", Build.VERSION.SDK_INT,
                    "abis", new JSONArray(Arrays.asList(Build.SUPPORTED_ABIS)), "batteryLevel", battery == null ? -1 : battery.getIntExtra(BatteryManager.EXTRA_LEVEL, -1),
                    "batteryScale", battery == null ? -1 : battery.getIntExtra(BatteryManager.EXTRA_SCALE, -1),
                    "availableBytes", disk.getAvailableBytes(), "totalBytes", disk.getTotalBytes());
            case "get_boot_status":
                String slot = "";
                try {
                    Process property = new ProcessBuilder("/system/bin/getprop", "ro.boot.slot_suffix").start();
                    if (property.waitFor(1, TimeUnit.SECONDS)) slot = new String(readBounded(property.getInputStream(), 1024), StandardCharsets.UTF_8).trim();
                    else property.destroy();
                } catch (Exception ignored) { }
                return PreviewState.json("source", "ro.boot.slot_suffix", "currentSlot", slot.isEmpty() ? JSONObject.NULL : slot,
                    "bootControlAvailable", false, "reason", "Android sandbox cannot query Recovery boot control");
            case "list_partitions":
                String[] names = new File("/dev/block/by-name").list();
                if (names != null) Arrays.sort(names);
                return PreviewState.json("available", names != null, "partitions", new JSONArray(names == null ? Collections.emptyList() : Arrays.asList(names)),
                    "reason", names == null ? "Partition directory is not readable in Android sandbox" : "Names only; no partition contents read");
            default: return PreviewState.json("available", false, "runtime", "android-preview", "reason", "Recovery snapshot/merge status requires Recovery runtime");
        }
    }
    @Override public void close() {
        closed = true;
        try { listener.close(); } catch (IOException ignored) { }
        clients.shutdownNow();
        token = newToken();
    }
}
