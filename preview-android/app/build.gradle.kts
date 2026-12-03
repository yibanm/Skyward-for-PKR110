plugins {
    id("com.android.application")
}

android {
    namespace = "com.richkobe.skywardpreview"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.richkobe.skywardpreview"
        minSdk = 28
        targetSdk = 34
        versionCode = 501
        versionName = "0.5.1-preview"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
