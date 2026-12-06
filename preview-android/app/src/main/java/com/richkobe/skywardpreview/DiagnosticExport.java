package com.richkobe.skywardpreview;

import android.content.*;
import android.net.Uri;
import android.os.*;
import android.provider.MediaStore;
import org.json.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.*;
import java.util.concurrent.TimeUnit;
import java.util.zip.*;

/** Real, bounded app diagnostics. Public exports always belong to Android user 0. */
final class DiagnosticExport {
    private static boolean crashHandlerInstalled;

    static synchronized void installCrashHandler(Context context) {
        if (crashHandlerInstalled) return;
        crashHandlerInstalled = true;
        Context app = context.getApplicationContext();
        Thread.UncaughtExceptionHandler previous = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            rememberError(app, error);
            if (previous != null) previous.uncaughtException(thread, error);
        });
    }

    static void rememberError(Context context, Throwable error) {
        try (Writer out = new OutputStreamWriter(new FileOutputStream(new File(context.getFilesDir(), "last-app-error.txt")), StandardCharsets.UTF_8)) {
            StringWriter text = new StringWriter();
            error.printStackTrace(new PrintWriter(text));
            String value = text.toString();
            out.write(value.substring(0, Math.min(value.length(), 65536)));
        } catch (Exception ignored) { }
    }

    static String redact(String text, Collection<String> secrets) {
        String value = text;
        for (String secret : secrets) if (secret != null && !secret.isEmpty()) value = value.replace(secret, "[redacted]");
        return value.replaceAll("(?i)(bearer\\s+)[A-Za-z0-9._~+/-]+", "$1[redacted]")
            .replaceAll("(?im)((?:password|passwd|token|secret|密钥|密码)\\s*[=:]\\s*)[^\\r\\n,}]+", "$1[redacted]");
    }

    static byte[] collect(Context context, JSONObject snapshot, JSONArray redactions, boolean appLog, boolean kernel, String currentError) throws Exception {
        ArrayList<String> secrets = new ArrayList<>();
        if (redactions != null) for (int i = 0; i < redactions.length(); i++) secrets.add(redactions.optString(i));
        McpServer server = McpService.server;
        if (server != null) { secrets.add(server.token()); secrets.add(McpServer.wireKey(server.token())); }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ZipOutputStream zip = new ZipOutputStream(bytes)) {
            JSONObject actual = new JSONObject();
            actual.put("appVersion", context.getPackageManager().getPackageInfo(context.getPackageName(), 0).versionName);
            actual.put("packageName", context.getPackageName());
            actual.put("exportedAt", new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.ROOT).format(new Date()));
            actual.put("brand", Build.BRAND); actual.put("model", Build.MODEL); actual.put("device", Build.DEVICE);
            actual.put("androidVersion", Build.VERSION.RELEASE); actual.put("sdk", Build.VERSION.SDK_INT);
            actual.put("systemBuild", Build.DISPLAY); actual.put("supportedAbis", new JSONArray(Arrays.asList(Build.SUPPORTED_ABIS)));
            actual.put("runtime", "Android APK preview; Recovery operations use example data");
            actual.put("destination", "/storage/emulated/0/Download/");
            entryJson(zip, "device.json", actual, secrets);
            entryJson(zip, "ui-status.json", snapshot == null ? new JSONObject().put("available", false) : snapshot, secrets);
            if (currentError != null && !currentError.isEmpty()) entry(zip, "current-error.txt", currentError, secrets);
            File previous = new File(context.getFilesDir(), "last-app-error.txt");
            if (previous.isFile()) try (InputStream in = new FileInputStream(previous)) {
                entry(zip, "last-app-error.txt", new String(readLimited(in, 65536), StandardCharsets.UTF_8), secrets);
            }
            if (appLog) {
                try {
                    java.lang.Process process = new ProcessBuilder("logcat", "-d", "-b", "main", "-b", "crash", "-t", "200", "--uid=" + android.os.Process.myUid()).redirectErrorStream(true).start();
                    boolean finished = process.waitFor(3, TimeUnit.SECONDS);
                    if (!finished) process.destroyForcibly();
                    try (InputStream in = process.getInputStream()) {
                        entry(zip, "android-app.log", new String(readLimited(in, 131072), StandardCharsets.UTF_8)
                            + (finished ? "" : "\n[Log collection timed out; output may be incomplete]\n"), secrets);
                    }
                } catch (Exception error) { entry(zip, "android-log-unavailable.txt", error.toString(), secrets); }
            }
            if (kernel) entry(zip, "kernel-status.txt", "Kernel version: " + System.getProperty("os.version")
                + "\nThe unprivileged preview APK cannot read the Recovery kernel ring buffer. No kernel log or partition data was simulated.\n", secrets);
            entry(zip, "README.txt", "Skyward diagnostic report\n"
                + "device.json describes the actual Android host; ui-status.json describes the preview UI and its example Recovery state.\n"
                + "Only this application's Android logs are requested. Known passwords and MCP keys are redacted.\n"
                + "No partition was modified and no Recovery boot or hardware test is implied.\n", secrets);
        }
        return bytes.toByteArray();
    }

    private static void entry(ZipOutputStream zip, String name, String text, Collection<String> secrets) throws IOException {
        writeEntry(zip, name, redact(text, secrets));
    }

    private static void entryJson(ZipOutputStream zip, String name, JSONObject json, Collection<String> secrets) throws JSONException, IOException {
        writeEntry(zip, name, ((JSONObject) redactValue(json, secrets)).toString(2));
    }

    private static Object redactValue(Object value, Collection<String> secrets) throws JSONException {
        if (value instanceof JSONObject) {
            JSONObject source = (JSONObject) value, result = new JSONObject();
            for (Iterator<String> it = source.keys(); it.hasNext();) {
                String key = it.next();
                result.put(key, redactValue(source.get(key), secrets));
            }
            return result;
        }
        if (value instanceof JSONArray) {
            JSONArray source = (JSONArray) value, result = new JSONArray();
            for (int i = 0; i < source.length(); i++) result.put(redactValue(source.get(i), secrets));
            return result;
        }
        return value instanceof String ? redact((String) value, secrets) : value;
    }

    private static void writeEntry(ZipOutputStream zip, String name, String text) throws IOException {
        zip.putNextEntry(new ZipEntry(name));
        zip.write(text.getBytes(StandardCharsets.UTF_8));
        zip.closeEntry();
    }

    private static byte[] readLimited(InputStream in, int limit) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        byte[] buffer = new byte[4096];
        while (bytes.size() < limit) {
            int count = in.read(buffer, 0, Math.min(buffer.length, limit - bytes.size()));
            if (count < 0) break;
            bytes.write(buffer, 0, count);
        }
        return bytes.toByteArray();
    }

    static synchronized String store(Context context, String name, String mime, byte[] contents, boolean replace) throws Exception {
        UserManager users = context.getSystemService(UserManager.class);
        if (users == null || !users.isSystemUser()) throw new IOException("请在手机主用户中导出；当前用户无法写入主用户 Download");
        if (!name.matches("[A-Za-z0-9._-]{1,160}")) throw new IOException("Invalid export filename");
        if (Build.VERSION.SDK_INT < 29) {
            File directory = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS);
            if (!directory.isDirectory() && !directory.mkdirs()) throw new IOException("主用户 Download 目录不可写");
            File file = new File(directory, name);
            try (OutputStream out = new FileOutputStream(file)) { out.write(contents); }
            return name;
        }
        ContentResolver resolver = context.getContentResolver();
        Uri downloads = MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY);
        Uri item = null;
        boolean created = false;
        String relative = Environment.DIRECTORY_DOWNLOADS + "/";
        SharedPreferences exports = context.getSharedPreferences("download-exports", Context.MODE_PRIVATE);
        try {
            // A previous installation may still own the unnumbered filename.
            // Reuse this installation's actual MediaStore row, including its suffix.
            long savedId = replace ? exports.getLong(name, -1) : -1;
            if (savedId >= 0) {
                Uri saved = ContentUris.withAppendedId(downloads, savedId);
                try (android.database.Cursor row = resolver.query(saved, new String[]{MediaStore.Downloads.DISPLAY_NAME, MediaStore.Downloads.RELATIVE_PATH}, null, null, null)) {
                    String remembered = exports.getString(name + ".display", name);
                    if (row != null && row.moveToFirst() && remembered.equals(row.getString(0)) && relative.equals(row.getString(1))) item = saved;
                } catch (SecurityException ignored) { /* No longer this installation's row. */ }
            }
            if (replace && item == null) try (android.database.Cursor cursor = resolver.query(downloads, new String[]{MediaStore.Downloads._ID},
                MediaStore.Downloads.DISPLAY_NAME + "=? AND " + MediaStore.Downloads.RELATIVE_PATH + "=?",
                new String[]{name, relative}, null)) {
                if (cursor != null && cursor.moveToFirst()) item = ContentUris.withAppendedId(downloads, cursor.getLong(0));
            }
            ContentValues values = new ContentValues();
            values.put(MediaStore.Downloads.DISPLAY_NAME, name); values.put(MediaStore.Downloads.MIME_TYPE, mime);
            values.put(MediaStore.Downloads.RELATIVE_PATH, relative); values.put(MediaStore.Downloads.IS_PENDING, 1);
            if (item == null) { item = resolver.insert(downloads, values); created = true; }
            // Keep the existing filename. Asking to rename an owned numbered
            // export back to the original would collide on every re-export.
            if (item == null) throw new IOException("主用户 Download 不可用");
            try (android.database.Cursor row = resolver.query(item, new String[]{MediaStore.Downloads.DISPLAY_NAME}, null, null, null)) {
                if (row == null || !row.moveToFirst()) throw new IOException("无法确认导出文件");
            }
            try (OutputStream out = resolver.openOutputStream(item, "wt")) {
                if (out == null) throw new IOException("主用户 Download 不可写");
                out.write(contents);
            }
            values.clear(); values.put(MediaStore.Downloads.IS_PENDING, 0);
            if (created && resolver.update(item, values, null, null) != 1) throw new IOException("文件未保存到 Download");
            // Some providers choose a unique name only when the pending row is published.
            try (android.database.Cursor row = resolver.query(item, new String[]{MediaStore.Downloads.DISPLAY_NAME}, null, null, null)) {
                if (row == null || !row.moveToFirst()) throw new IOException("无法确认导出文件名");
                String actual = row.getString(0);
                if (replace) exports.edit().putLong(name, ContentUris.parseId(item)).putString(name + ".display", actual).apply();
                return actual;
            }
        } catch (Exception error) {
            if (item != null) try {
                if (created) resolver.delete(item, null, null);
                else { ContentValues visible = new ContentValues(); visible.put(MediaStore.Downloads.IS_PENDING, 0); resolver.update(item, visible, null, null); }
            } catch (Exception ignored) { }
            throw error;
        }
    }

    static String filename() {
        return "Skyward-logs-" + new SimpleDateFormat("yyyyMMdd-HHmmss-SSS", Locale.ROOT).format(new Date()) + ".zip";
    }
}
