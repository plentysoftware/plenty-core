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
}
