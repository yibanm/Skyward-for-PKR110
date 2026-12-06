package com.richkobe.skywardpreview;
import java.nio.ByteBuffer;

/** Thin JNI host. UI, MIUI metrics, typography and gestures are owned by skyward-ui. */
final class NativeEngine {
    static { System.loadLibrary("skyward_android_preview"); }
    static native long create(int width, int height, float density, String directory);
    static native ByteBuffer frame(long handle, long time, String clock);
    static native void touch(long handle, int kind, float x, float y, long time);
    static native String events(long handle);
    static native void status(long handle, String json);
    static native void telemetry(long handle, String json);
    static native void back(long handle, long time);
    static native void resume(long handle, long time);
    static native void flush(long handle);
    static native void resetSettings(long handle, int platformReady, long time);
    static native String inspect(long handle);
    static native void destroy(long handle);
}
