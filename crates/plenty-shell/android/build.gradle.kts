// plenty-shell's Android classes: only what Android insists on starting itself (docs/SHELL.md). Each hands straight to
// the app's Rust library. Built into every Rust app.
plugins { id("com.android.library") }

android {
    namespace = "org.plentysoftware.shell"
    compileSdk = 36
    defaultConfig {
        minSdk = 30
        consumerProguardFiles("consumer-rules.pro")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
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
}
