package com.richkobe.skywardpreview;

import android.app.*;
import android.content.Intent;
import android.os.IBinder;

/** Keeps a user-enabled MCP endpoint alive while switching to another app to share its config. */
public final class McpService extends Service {
    static volatile McpServer server;
    static volatile String error;
    static final String STOP = "com.richkobe.skywardpreview.STOP_MCP";

    @Override public void onCreate() {
        super.onCreate();
        NotificationManager manager = getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel("mcp", "MCP 连接服务", NotificationManager.IMPORTANCE_LOW));
        PendingIntent open = PendingIntent.getActivity(this, 0,
            new Intent(this, RecoveryActivity.class).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        PendingIntent stop = PendingIntent.getService(this, 1, new Intent(this, McpService.class).setAction(STOP), PendingIntent.FLAG_IMMUTABLE);
        startForeground(47655, new Notification.Builder(this, "mcp").setSmallIcon(R.drawable.ic_skyward_lock)
            .setContentTitle("Skyward MCP 已开启").setContentText("可切换应用分享配置 · 点按返回 MCP")
            .setContentIntent(open).addAction(new Notification.Action.Builder(null, "关闭 MCP", stop).build()).setOngoing(true).build());
        try { server = new McpServer(this); error = null; }
        catch (Exception failure) { error = "MCP 启动失败：" + failure.getMessage(); stopSelf(); }
    }
    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && STOP.equals(intent.getAction())) stopSelf();
        else if(intent != null && intent.hasExtra("address")) {
            String address=intent.getStringExtra("address"), key=intent.getStringExtra("key");
            McpServer previous=server;
            String oldAddress=previous==null?null:previous.address(), oldKey=previous==null?null:previous.token();
            boolean stopped=false;
            try {
                McpServer.validateConfiguration(this,address,key);
                if(previous!=null) {previous.close();stopped=true;}
                server=new McpServer(this,address,key); error=null;
                getSharedPreferences("mcp-connection",MODE_PRIVATE).edit().putString("address",address).putString("key",key).apply();
            } catch(Exception failure) {
                error="MCP 配置未保存："+failure.getMessage();
                if(stopped && oldAddress!=null) try {server=new McpServer(this,oldAddress,oldKey);} catch(Exception ignored) {server=null;}
            }
        }
        return START_NOT_STICKY;
    }
    @Override public void onDestroy() {
        McpServer current = server;
        server = null;
        if (current != null) current.close();
        stopForeground(STOP_FOREGROUND_REMOVE);
        super.onDestroy();
    }
    @Override public IBinder onBind(Intent intent) { return null; }
}
