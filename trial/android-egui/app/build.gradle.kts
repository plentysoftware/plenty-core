plugins { id("com.android.application") }

android {
    namespace = "org.plentysoftware.trial.egui"
    compileSdk = 36
    defaultConfig {
        applicationId = "org.plentysoftware.trial.egui"
        minSdk = 30
        targetSdk = 36
        versionCode = 1
        versionName = "0.1-trial"
    }
    sourceSets["main"].jniLibs.directories.add("../../egui/jniLibs")
    packaging { jniLibs { useLegacyPackaging = false } }
}

dependencies {
    // the version android-activity 0.6 asks for (its README)
    implementation("androidx.games:games-activity:4.4.0")
    // GameActivity is built on AppCompatActivity, which games-activity doesn't bring with it
    implementation("androidx.appcompat:appcompat:1.7.1")
}
