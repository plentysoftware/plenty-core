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
}

dependencies {
    // MapLibre Native for Android (BSD-2-Clause), no Google services
    implementation("org.maplibre.gl:android-sdk:11.8.0")
}
