// plenty-shell's camera (Plenty Camera handover §11 and §12 #3; Declan's yes, 14 December 2026): the live picture
// under the app's Rust screen, photos, video, the torch, zoom, focus, Pro's manual controls, the phone maker's modes
// and frames handed to Rust, on CameraX. Its own library so only apps that use the camera carry CameraX. Each call
// hands straight to the app's Rust; no logic here (docs/SHELL.md "The camera").
plugins { id("com.android.library") }

android {
    namespace = "org.plentysoftware.shell.camera"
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
    // the same CameraX Plenty Camera 0.3.3 used (its gradle/libs.versions.toml)
    val camerax = "1.5.1"
    implementation("androidx.camera:camera-core:$camerax")
    implementation("androidx.camera:camera-camera2:$camerax")
    implementation("androidx.camera:camera-lifecycle:$camerax")
    implementation("androidx.camera:camera-view:$camerax")
    implementation("androidx.camera:camera-video:$camerax")
    implementation("androidx.camera:camera-extensions:$camerax")
    implementation("androidx.core:core:1.18.0")
    // HEIC photos (Android 9 and later), as Plenty Camera 0.3.3's format choice promised
    implementation("androidx.heifwriter:heifwriter:1.1.0")
}
