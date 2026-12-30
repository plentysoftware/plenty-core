// plenty-shell's Android classes: only what Android insists on starting itself (docs/SHELL.md). Each hands straight to
// the app's Rust library. Built into every Rust app.
plugins { id("com.android.library") }

android {
    namespace = "org.plentysoftware.shell"
    compileSdk = 36
    defaultConfig {
        minSdk = 26
        consumerProguardFiles("consumer-rules.pro")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    // Android Lint as a failing check (Plenty Core 0.35.2, outside review ENG-04; Check's shell-java job runs
    // lintRelease): any error or warning fails. Off only: the checks that ask Maven and Google what's newest, which
    // change by themselves and not with this code.
    lint {
        abortOnError = true
        warningsAsErrors = true
        checkReleaseBuilds = true
        textReport = true
        textOutput = file("stdout")
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }
}

dependencies {
    // the same WorkManager the Kotlin apps use (plenty-apps gradle/libs.versions.toml)
    implementation("androidx.work:work-runtime:2.10.0")
    // sharing a file (FileProvider): the androidx.core the Kotlin apps use
    implementation("androidx.core:core:1.18.0")
    // scanning QR codes with the camera: the same library and versions the Kotlin apps use
    implementation("com.google.zxing:core:3.5.3")
    implementation("com.journeyapps:zxing-android-embedded:4.3.0") { isTransitive = false }
    // Health Connect on Android 9 to 13 (and 14+, where it uses Android's own): Google's Jetpack client, Apache-2.0,
    // the only way to reach the Health Connect app before Android 14 (Declan's yes, 16 December 2026, answer A1)
    implementation("androidx.health.connect:connect-client:1.1.0")
    // the media browser service Android Auto searches through (onSearch is androidx's only, Plenty Core 0.33.0); the
    // session stays Android's own, carried under androidx's token. As the Kotlin Plenty Music. `api` (Plenty Core
    // 0.34.0), so an app's own code (Plenty Music's) sees it too
    api("androidx.media:media:1.7.0")
}
