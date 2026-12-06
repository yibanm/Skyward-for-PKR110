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
        versionCode = 1000
        versionName = "0.5.1-Release1.0"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    flavorDimensions += "abi"
    productFlavors {
        if (providers.gradleProperty("previewTestAbi").orNull == "x86_64") {
            create("internalx86") {
                dimension = "abi"
                ndk { abiFilters += "x86_64" }
            }
        }
        create("arm64") {
            dimension = "abi"
            ndk { abiFilters += "arm64-v8a" }
        }
        create("arm32") {
            dimension = "abi"
            ndk { abiFilters += "armeabi-v7a" }
        }
    }
}
