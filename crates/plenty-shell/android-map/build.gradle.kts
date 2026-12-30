// plenty-shell's map (Plenty Refuel and Plenty Find; Declan's yes to MapLibre, family answer 59): MapLibre Native
// under the app's Rust screen, labelled pins in a clustered GeoJSON source, the person's dot. Its own library so only
// apps that show a map carry MapLibre. Each call hands straight to the app's Rust; no logic here.
plugins { id("com.android.library") }

android {
    namespace = "org.plentysoftware.shell.map"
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
    // MapLibre Native for Android (BSD-2-Clause), no Google services
    implementation("org.maplibre.gl:android-sdk:11.8.0")
}
