# Skyward Recovery UI preview

This installable Android app is a local gallery of the PKR110 recovery UI screens rendered by `skyward-preview`. It does not run recovery operations inside Android. Keep its screenshots in `app/src/main/assets/previews/`; the gallery reads those images directly and does not need storage or network permissions.

Build from this folder with `gradle :app:assembleDebug`. The result is `app/build/outputs/apk/debug/app-debug.apk`.
