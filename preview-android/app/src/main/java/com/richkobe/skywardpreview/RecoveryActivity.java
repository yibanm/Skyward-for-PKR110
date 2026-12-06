package com.richkobe.skywardpreview;

import android.app.*;
import android.content.*;
import android.graphics.*;
import android.os.*;
import android.net.Uri;
import android.provider.MediaStore;
import android.view.*;
import android.widget.*;
import org.json.*;
import java.io.*;
import java.nio.ByteBuffer;
import java.text.SimpleDateFormat;
import java.util.*;

/** Displays the Recovery's Rust renderer; Android supplies clipboard, sharing and real MCP. */
public final class RecoveryActivity extends Activity {
    static volatile JSONObject diagnosticSnapshot;
    private RecoveryView recovery;
    private volatile long pendingService;
    private File engineRoot;
    private volatile boolean clipboardVerified;
    private volatile boolean previewDark;
    private volatile Typeface dialogTypeface;
    private boolean foreground;
    private boolean previewNoticeAcknowledged;
    private final long activityCreatedAtUptimeMs = SystemClock.uptimeMillis();
    private volatile String lastHostError = "";
    private final Handler handler = new Handler(Looper.getMainLooper());

    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        DiagnosticExport.installCrashHandler(this);
        getWindow().setFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN, WindowManager.LayoutParams.FLAG_FULLSCREEN);
        WindowManager.LayoutParams layout = getWindow().getAttributes();
        layout.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        getWindow().setAttributes(layout);
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        engineRoot = new File(getFilesDir(), "recovery-preview");
        recovery = new RecoveryView(); setContentView(recovery);
        previewNoticeAcknowledged = saved != null && saved.getBoolean("previewNoticeAcknowledged", false);
        if (!previewNoticeAcknowledged && !getPreferences(MODE_PRIVATE).getBoolean("previewNoticeSuppressedV2", false)) {
            CheckBox suppressNotice = new CheckBox(this);
            suppressNotice.setText("不再提示");
            int inset = Math.round(24 * getResources().getDisplayMetrics().density);
            LinearLayout options = new LinearLayout(this);
            options.setPadding(inset, 0, inset, 0);
            options.addView(suppressNotice);
            showRoundedDialog(new AlertDialog.Builder(this).setTitle("APK 预览演示")
                .setMessage("本 APK 仅为预览演示。安装、清除、重启、Wi-Fi、模块等 Recovery 操作只改变应用内示例状态，不会修改手机系统，可放心体验。\n\n需要 AI 诊断时，在设置 → MCP 开启当前服务，点“复制客户端配置”，可复制配置、分享或导出文本到手机 Download。MCP 仅查询状态，不能执行挂载、清除等操作。\n\n剪贴板、分享、导出、保存图片和 MCP 服务会实际执行。Android 局域网地址和临时密钥仅本次服务有效，不能跨重启沿用。")
                .setView(options).setCancelable(false).setPositiveButton("明白，开始预览", (dialog, which) -> {
                    previewNoticeAcknowledged = true;
                    getPreferences(MODE_PRIVATE).edit().putBoolean("previewNoticeSuppressedV2", suppressNotice.isChecked()).apply();
                }));
        }
    }
    private void prepareFonts() throws IOException {
        if (!engineRoot.isDirectory() && !engineRoot.mkdirs()) throw new IOException("无法创建字体目录");
        for (String name : new String[]{"MiSansVF.ttf", "KirkMono-Regular.ttf"}) {
            File file = new File(engineRoot, name);
            if (file.isFile() && file.length() > 0) continue;
            File partial = File.createTempFile("font-", ".tmp", engineRoot);
            try {
                try (InputStream in = getAssets().open("fonts/" + name); OutputStream out = new FileOutputStream(partial)) {
                    byte[] buffer = new byte[65536];
                    for (int n; (n = in.read(buffer)) != -1;) out.write(buffer, 0, n);
                }
                if (!partial.renameTo(file)) throw new IOException("字体保存失败：" + name);
            } finally { partial.delete(); }
        }
        dialogTypeface = Typeface.createFromFile(new File(engineRoot, "MiSansVF.ttf"));
    }

    @Override protected void onSaveInstanceState(Bundle outState) { outState.putBoolean("previewNoticeAcknowledged", previewNoticeAcknowledged); super.onSaveInstanceState(outState); }
    @Override protected void onResume() { super.onResume(); foreground = true; if (recovery != null) recovery.resume(); }
    @Override public void onWindowFocusChanged(boolean focused) { super.onWindowFocusChanged(focused); if (focused && foreground && recovery != null) recovery.resume(); }
    @Override protected void onPause() { foreground = false; if (recovery != null) { recovery.active = false; recovery.renderHandler.post(() -> { if (recovery.handle != 0) NativeEngine.flush(recovery.handle); }); } super.onPause(); }
    @Override protected void onDestroy() { handler.removeCallbacksAndMessages(null); if (recovery != null) recovery.close(); super.onDestroy(); }
    @Override public void onBackPressed() { if (recovery != null) recovery.renderHandler.post(() -> { if (recovery.handle != 0) NativeEngine.back(recovery.handle, SystemClock.uptimeMillis()); }); }

    private void events(String json) {
        try {
            JSONArray events = new JSONArray(json);
            for (int i = 0; i < events.length(); i++) {
                JSONObject event = events.getJSONObject(i);
                switch (event.getString("type")) {
                    case "reset_settings": {
                        pendingService = 0;
                        stopService(new Intent(this, McpService.class));
                        boolean connectionReset = getSharedPreferences("mcp-connection", MODE_PRIVATE).edit().clear().commit();
                        boolean noticeReset = getPreferences(MODE_PRIVATE).edit().clear().commit();
                        int ready = connectionReset && noticeReset ? 1 : 0;
                        recovery.renderHandler.post(() -> { if (recovery.handle != 0) NativeEngine.resetSettings(recovery.handle, ready, SystemClock.uptimeMillis()); });
                        break;
                    }
                    case "brightness": {
                        android.view.WindowManager.LayoutParams attributes = getWindow().getAttributes();
                        attributes.screenBrightness = Math.max(.02f, Math.min(1f, (float)event.getDouble("value")));
                        getWindow().setAttributes(attributes);
                        break;
                    }
                    case "mcp_config":
                        pendingService=SystemClock.uptimeMillis()+3000;
                        startForegroundService(new Intent(this,McpService.class).putExtra("address",event.getString("address")).putExtra("key",event.getString("key"))); break;
                    case "config_export": saveConfiguration(event.getString("text")); break;
                    case "logs_export": exportDiagnosticLogs(event); break;
                    case "backup_share": shareBackup(event.getString("name"),event.getJSONObject("manifest").toString(2)); break;
                    case "haptic": recovery.performHapticFeedback(HapticFeedbackConstants.CONTEXT_CLICK); break;
                    case "mcp":
                        if (event.optBoolean("enabled")) { McpService.error = null; pendingService = SystemClock.uptimeMillis() + 3000; startForegroundService(new Intent(this, McpService.class)); }
                        else { pendingService = 0; stopService(new Intent(this, McpService.class)); }
                        break;
                    case "clipboard":
                        String text = event.optString("text"); getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("Skyward", text));
                        ClipData copied = getSystemService(ClipboardManager.class).getPrimaryClip();
                        clipboardVerified = copied != null && copied.getItemCount() > 0 && text.contentEquals(copied.getItemAt(0).coerceToText(this));
                        Toast.makeText(this, "已复制到 Android 系统剪贴板", Toast.LENGTH_SHORT).show();
                        break;
                    case "share": share(event.optString("text")); break;
                    case "media": saveMedia(new File(event.getString("path")), event.getString("mime")); break;
                }
            }
        } catch (Exception error) { reportAndroidError(error); }
    }
    private void saveConfiguration(String configuration) {
        if (!mayWriteDownload(() -> saveConfiguration(configuration))) return;
        new Thread(() -> {
            try {
                String file = DiagnosticExport.store(this, "skyward-mcp.txt", "text/plain", configuration.getBytes(java.nio.charset.StandardCharsets.UTF_8), true);
                handler.post(() -> Toast.makeText(this, "当前配置已保存到 /storage/emulated/0/Download/" + file, Toast.LENGTH_LONG).show());
            } catch (Exception error) { reportAndroidError(error); }
        }, "Skyward configuration export").start();
    }

    private volatile boolean exportingLogs;
    private Runnable pendingLegacyExport;

    private boolean mayWriteDownload(Runnable retry) {
        if (Build.VERSION.SDK_INT >= 29 || checkSelfPermission(android.Manifest.permission.WRITE_EXTERNAL_STORAGE)
                == android.content.pm.PackageManager.PERMISSION_GRANTED) return true;
        if (pendingLegacyExport == null) {
            pendingLegacyExport = retry;
            requestPermissions(new String[]{android.Manifest.permission.WRITE_EXTERNAL_STORAGE}, 37);
        }
        return false;
    }

    @Override public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (code == 37) {
            Runnable retry = pendingLegacyExport;
            pendingLegacyExport = null;
            if (results.length > 0 && results[0] == android.content.pm.PackageManager.PERMISSION_GRANTED) {
                if (retry != null) retry.run();
            } else Toast.makeText(this, "导出到手机 Download 需要存储权限", Toast.LENGTH_LONG).show();
        }
    }

    private void exportDiagnosticLogs(JSONObject request) {
        if (!mayWriteDownload(() -> exportDiagnosticLogs(request))) return;
        if (exportingLogs) { Toast.makeText(this, "正在导出诊断日志…", Toast.LENGTH_SHORT).show(); return; }
        exportingLogs = true;
        JSONObject snapshot = request == null ? diagnosticSnapshot : request.optJSONObject("snapshot");
        JSONArray redactions = request == null ? null : request.optJSONArray("redactions");
        boolean appLog = request == null || request.optBoolean("recovery", true);
        boolean kernel = request == null || request.optBoolean("kernel", true);
        new Thread(() -> {
            try {
                String name = DiagnosticExport.filename();
                byte[] contents = DiagnosticExport.collect(this, snapshot, redactions, appLog, kernel, lastHostError);
                String file = DiagnosticExport.store(this, name, "application/zip", contents, false);
                handler.post(() -> Toast.makeText(this, "日志已保存到 /storage/emulated/0/Download/" + file, Toast.LENGTH_LONG).show());
            } catch (Exception error) {
                DiagnosticExport.rememberError(this, error);
                lastHostError = error.toString();
                handler.post(() -> showRoundedDialog(new AlertDialog.Builder(this).setTitle("日志导出失败")
                    .setMessage("未能写入主用户 Download：" + error.getMessage())
                    .setPositiveButton("重试", (dialog, which) -> exportDiagnosticLogs(request)).setNegativeButton("关闭", null)));
            } finally { exportingLogs = false; }
        }, "Skyward diagnostic export").start();
    }

    private void reportAndroidError(Throwable error) {
        lastHostError = error.toString();
        DiagnosticExport.rememberError(this, error);
        handler.post(() -> showRoundedDialog(new AlertDialog.Builder(this).setTitle("操作遇到问题")
            .setMessage("可以导出诊断日志协助排查。\n" + error.getClass().getSimpleName())
            .setPositiveButton("导出日志", (dialog, which) -> exportDiagnosticLogs(null)).setNegativeButton("关闭", null)));
    }

    private void shareBackup(String name,String manifest) {
        new Thread(()->{
            try {
                if(!name.matches("[A-Za-z0-9._-]{1,100}")) throw new IOException("Invalid backup name");
                File directory=new File(getCacheDir(),"shared-backups");
                if(!directory.isDirectory() && !directory.mkdirs()) throw new IOException("Cannot create share folder");
                File file=new File(directory,"Skyward-preview-"+name+".zip");
                try(java.util.zip.ZipOutputStream zip=new java.util.zip.ZipOutputStream(new FileOutputStream(file))) {
                    zip.putNextEntry(new java.util.zip.ZipEntry("preview-manifest.json"));
                    zip.write(manifest.getBytes(java.nio.charset.StandardCharsets.UTF_8));zip.closeEntry();
                    zip.putNextEntry(new java.util.zip.ZipEntry("README.txt"));
                    zip.write("Skyward APK preview backup. Demonstration metadata only; no real partition data.\n".getBytes(java.nio.charset.StandardCharsets.UTF_8));zip.closeEntry();
                }
                Uri uri=new Uri.Builder().scheme("content").authority(getPackageName()+".backups").appendPath(file.getName()).build();
                handler.post(()->{
                    Intent intent=new Intent(Intent.ACTION_SEND).setType("application/zip").putExtra(Intent.EXTRA_STREAM,uri)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                    intent.setClipData(ClipData.newRawUri("Skyward preview backup",uri));
                    try { startActivity(Intent.createChooser(intent,"分享示例备份（不含真实分区数据）")); }
                    catch (RuntimeException error) { reportAndroidError(error); }
                });
            } catch(Exception error) { reportAndroidError(error); }
        },"Skyward backup share").start();
    }

    private void showRoundedDialog(AlertDialog.Builder builder) {
        if (isFinishing() || isDestroyed()) return;
        AlertDialog dialog = builder.create();
        try { dialog.show(); }
        catch (WindowManager.BadTokenException error) { DiagnosticExport.rememberError(this, error); return; }
        if (dialog.getWindow() != null) {
            android.util.TypedValue background = new android.util.TypedValue();
            getTheme().resolveAttribute(android.R.attr.colorBackground, background, true);
            android.graphics.drawable.GradientDrawable shape = new android.graphics.drawable.GradientDrawable();
            shape.setColor(previewDark ? Color.rgb(29,29,29) : Color.rgb(250,250,250));
            shape.setCornerRadius(24 * getResources().getDisplayMetrics().density);
            dialog.getWindow().setBackgroundDrawable(shape);
            dialog.getWindow().getDecorView().setClipToOutline(true);
            dialog.getWindow().setDimAmount(.32f);
            dialog.getWindow().setWindowAnimations(0);
            styleDialogText(dialog.getWindow().getDecorView());
            dialog.getWindow().getDecorView().post(() -> styleDialogText(dialog.getWindow().getDecorView()));
        }
    }
    private void styleDialogText(View view) {
        if (view instanceof TextView text) {
            if (dialogTypeface != null) text.setTypeface(dialogTypeface);
            text.setTextColor(view instanceof Button ? Color.rgb(70,122,255) : (previewDark ? Color.rgb(240,240,240) : Color.rgb(30,30,30)));
        }
        if (view instanceof ViewGroup group) for (int i=0;i<group.getChildCount();i++) styleDialogText(group.getChildAt(i));
    }
    private void share(String text) { startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_SUBJECT,"Skyward MCP").putExtra(Intent.EXTRA_TEXT,text), "传送到电脑或其他应用")); }
    private void saveMedia(File source, String mime) {
        new Thread(() -> {
            Uri inserted = null;
            try {
                File root = engineRoot.getCanonicalFile();
                if (!source.getCanonicalFile().getParentFile().equals(root)) throw new IOException("Invalid capture path");
                if (Build.VERSION.SDK_INT >= 29) {
                    ContentValues values = new ContentValues();
                    values.put(MediaStore.Images.Media.DISPLAY_NAME, source.getName());
                    values.put(MediaStore.Images.Media.MIME_TYPE, mime);
                    values.put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/Skyward");
                    values.put(MediaStore.Images.Media.IS_PENDING, 1);
                    inserted = getContentResolver().insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values);
                    if (inserted == null) throw new IOException("Cannot create capture");
                    try (InputStream in = new FileInputStream(source); OutputStream out = getContentResolver().openOutputStream(inserted)) {
                        if (out == null) throw new IOException("Cannot write capture");
                        byte[] buffer = new byte[65536]; for (int n; (n = in.read(buffer)) != -1;) out.write(buffer,0,n);
                    }
                    values.clear(); values.put(MediaStore.Images.Media.IS_PENDING,0);
                    getContentResolver().update(inserted,values,null,null);
                    source.delete();
                    handler.post(() -> Toast.makeText(this,"已保存到相册 Pictures/Skyward",Toast.LENGTH_SHORT).show());
                } else {
                    File directory = new File(getExternalFilesDir(Environment.DIRECTORY_PICTURES),"Skyward");
                    if (!directory.isDirectory() && !directory.mkdirs()) throw new IOException("Cannot create capture folder");
                    try (InputStream in = new FileInputStream(source); OutputStream out = new FileOutputStream(new File(directory,source.getName()))) {
                        byte[] buffer=new byte[65536]; for(int n;(n=in.read(buffer))!=-1;)out.write(buffer,0,n);
                    }
                    source.delete();
                    handler.post(() -> Toast.makeText(this,"已保存到应用 Pictures/Skyward 文件夹",Toast.LENGTH_LONG).show());
                }
            } catch (IOException | RuntimeException error) {
                if (inserted != null) try { getContentResolver().delete(inserted,null,null); } catch (RuntimeException ignored) { }
                reportAndroidError(error);
            }
        },"Skyward capture export").start();
    }
    final class RecoveryView extends View {
        private volatile int bottomInset;
        @Override public WindowInsets onApplyWindowInsets(WindowInsets insets) {
            bottomInset = Build.VERSION.SDK_INT >= 29 ? insets.getMandatorySystemGestureInsets().bottom : insets.getStableInsetBottom();
            return super.onApplyWindowInsets(insets);
        }
        long handle;
        Bitmap bitmap;
        volatile boolean active = true;
        volatile boolean closed;
        final Object frameLock = new Object();
        final HandlerThread renderThread = new HandlerThread("Skyward Rust renderer");
        final Handler renderHandler;
        String lastStatus = "";
        long lastInspection;
        long lastTelemetry;
        String clock = "";
        final SimpleDateFormat clockFormat = new SimpleDateFormat("HH:mm",Locale.ROOT);
        final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
        RecoveryView() { super(RecoveryActivity.this); renderThread.start(); renderHandler = new Handler(renderThread.getLooper()); setFocusable(true); setContentDescription("Skyward Recovery 原生交互界面"); }
        void resume() { active = true; renderHandler.post(() -> { if (handle != 0 && !closed) NativeEngine.resume(handle, SystemClock.uptimeMillis()); }); invalidate(); }
        @Override protected void onSizeChanged(int w, int h, int oldw, int oldh) {
            if (w <= 0 || h <= 0 || handle != 0) return;
            if (Build.VERSION.SDK_INT >= 29) {
                int half = Math.round(100 * getResources().getDisplayMetrics().density);
                setSystemGestureExclusionRects(Arrays.asList(new Rect(0,h/2-half,48,h/2+half),new Rect(w-48,h/2-half,w,h/2+half)));
            }
            renderHandler.post(() -> {
                if (closed || handle != 0) return;
                try {
                    prepareFonts();
                    if (closed) return;
                    handle = NativeEngine.create(w, h, getResources().getDisplayMetrics().density, engineRoot.getAbsolutePath());
                } catch (IOException | RuntimeException error) {
                    reportAndroidError(error);
                    return;
                }
                if (handle == 0) { reportAndroidError(new IOException("Recovery 预览初始化失败")); return; }
                synchronized (frameLock) { bitmap = Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888); }
                renderHandler.post(renderFrame);
            });
        }
        @Override protected void onDraw(Canvas canvas) {
            synchronized (frameLock) { if (bitmap != null) canvas.drawBitmap(bitmap,null,new Rect(0,0,getWidth(),getHeight()),paint); }
        }
        final Runnable renderFrame = new Runnable() { @Override public void run() {
            if (closed) return;
            if (!active) { renderHandler.postDelayed(this, 200); return; }
            if (handle == 0) return;
            long now = SystemClock.uptimeMillis();
            McpServer server = McpService.server;
            if (server != null || now > pendingService || McpService.error != null) {
                JSONObject status = PreviewState.json("enabled", server != null, "address", server == null ? JSONObject.NULL : server.address(), "key", server == null ? "" : server.token(), "error", McpService.error == null ? JSONObject.NULL : McpService.error);
                String json = status.toString(); if (!json.equals(lastStatus)) { NativeEngine.status(handle,json); lastStatus=json; }
            }
            if (now - lastTelemetry >= 1000 || lastTelemetry == 0) {
                lastTelemetry = now;
                long wallTime = System.currentTimeMillis();
                clockFormat.setTimeZone(TimeZone.getDefault());
                clock = clockFormat.format(new Date(wallTime));
                Intent battery = registerReceiver(null,new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
                int raw = battery == null ? -1 : battery.getIntExtra(BatteryManager.EXTRA_LEVEL,-1);
                int scale = battery == null ? 0 : battery.getIntExtra(BatteryManager.EXTRA_SCALE,0);
                JSONObject readings = PreviewState.json("unixSeconds",wallTime / 1000,"timeZone",TimeZone.getDefault().getID(),"bottomInset",bottomInset,
                    "level",raw >= 0 && scale > 0 ? Math.round(raw * 100f / scale) : -1,
                    "status",battery == null ? BatteryManager.BATTERY_STATUS_UNKNOWN : battery.getIntExtra(BatteryManager.EXTRA_STATUS,BatteryManager.BATTERY_STATUS_UNKNOWN),
                    "plugged",battery != null && battery.getIntExtra(BatteryManager.EXTRA_PLUGGED,0) != 0,
                    "temperature",battery == null ? JSONObject.NULL : battery.getIntExtra(BatteryManager.EXTRA_TEMPERATURE,0),
                    "voltage",battery == null ? JSONObject.NULL : battery.getIntExtra(BatteryManager.EXTRA_VOLTAGE,0));
                NativeEngine.telemetry(handle,readings.toString());
            }
            ByteBuffer pixels = NativeEngine.frame(handle,now,clock);
            if (pixels != null) { synchronized (frameLock) { pixels.rewind(); bitmap.copyPixelsFromBuffer(pixels); } postInvalidateOnAnimation(); }
            String nativeEvents = NativeEngine.events(handle);
            if (!"[]".equals(nativeEvents)) handler.post(() -> events(nativeEvents));
            if (now - lastInspection > 500) {
                lastInspection = now;
                try {
                    JSONObject inspection = new JSONObject(NativeEngine.inspect(handle)); previewDark=inspection.optBoolean("dark"); inspection.put("systemClipboardVerified",clipboardVerified); inspection.put("activityCreatedAtUptimeMs",activityCreatedAtUptimeMs);
                    JSONObject snapshot = inspection.getJSONObject("diagnostics"); snapshot.put("source", "Android preview sandbox"); snapshot.put("sampledAtUptimeMs", now); diagnosticSnapshot = snapshot;
                    if ((getApplicationInfo().flags & android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0) {
                        File temp = new File(getFilesDir(), "preview-inspect.tmp");
                        try (Writer out = new OutputStreamWriter(new FileOutputStream(temp), java.nio.charset.StandardCharsets.UTF_8)) { out.write(inspection.toString()); }
                        if (!temp.renameTo(new File(getFilesDir(), "preview-inspect.json"))) temp.delete();
                    }
                } catch (IOException | JSONException ignored) { }
            }
            Choreographer.getInstance().postFrameCallback(frameCallback);
        }};
        final Choreographer.FrameCallback frameCallback = frameTimeNanos -> renderFrame.run();
        void close() { closed = true; renderHandler.removeCallbacksAndMessages(null); renderHandler.post(() -> { if (handle != 0) { NativeEngine.flush(handle); NativeEngine.destroy(handle); handle = 0; } renderThread.quitSafely(); }); }
        @Override public boolean onTouchEvent(MotionEvent event) {
            int action = event.getActionMasked();
            float mappedX = event.getX(), mappedY = event.getY();
            synchronized (frameLock) { if (bitmap != null && getWidth() > 0 && getHeight() > 0) { mappedX *= (float)bitmap.getWidth()/getWidth(); mappedY *= (float)bitmap.getHeight()/getHeight(); } }
            final float x = mappedX, y = mappedY; long now = SystemClock.uptimeMillis();
            if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_MOVE || action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
                int kind = action == MotionEvent.ACTION_DOWN ? 0 : action == MotionEvent.ACTION_MOVE ? 1 : action == MotionEvent.ACTION_CANCEL ? 3 : 2;
                renderHandler.post(() -> { if (handle != 0) NativeEngine.touch(handle,kind,x,y,now); });
            }
            return true;
        }
    }
}
