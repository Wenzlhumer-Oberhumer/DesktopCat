import java.io.File

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

fun readCargoVersion(): String {
    val override = providers.gradleProperty("appVersion").orNull?.trim()
    if (!override.isNullOrEmpty()) return override
    val cargoToml = File(rootDir, "../Cargo.toml")
    if (cargoToml.isFile) {
        val m = Regex("""(?m)^version\s*=\s*"([^"]+)"""").find(cargoToml.readText())
        if (m != null) return m.groupValues[1]
    }
    return "8.2.0"
}

fun versionCodeFromSemver(v: String): Int {
    val clean = v.substringBefore('-')
    val parts = clean.split('.')
    val major = parts.getOrNull(0)?.toIntOrNull() ?: 1
    val minor = parts.getOrNull(1)?.toIntOrNull() ?: 0
    val patch = parts.getOrNull(2)?.toIntOrNull() ?: 0
    return (major * 10000 + minor * 100 + patch).coerceAtLeast(1)
}

val appVer = readCargoVersion()

android {
    namespace = "de.nairolf.desktopcat"
    compileSdk = 35

    defaultConfig {
        applicationId = "de.nairolf.desktopcat"
        minSdk = 26
        targetSdk = 35
        versionCode = versionCodeFromSemver(appVer)
        versionName = appVer
    }

    val ksPath = System.getenv("ANDROID_KEYSTORE_PATH")
    val ksPass = System.getenv("ANDROID_KEYSTORE_PASSWORD")
    val keyAliasEnv = System.getenv("ANDROID_KEY_ALIAS")
    val keyPass = System.getenv("ANDROID_KEY_PASSWORD")
    val hasReleaseSigning = !ksPath.isNullOrBlank() &&
        File(ksPath).isFile &&
        !ksPass.isNullOrBlank() &&
        !keyAliasEnv.isNullOrBlank() &&
        !keyPass.isNullOrBlank()

    signingConfigs {
        if (hasReleaseSigning) {
            create("releaseEnv") {
                storeFile = File(ksPath!!)
                storePassword = ksPass
                keyAlias = keyAliasEnv
                keyPassword = keyPass
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = if (hasReleaseSigning) {
                signingConfigs.getByName("releaseEnv")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.webkit:webkit:1.12.1")
}
