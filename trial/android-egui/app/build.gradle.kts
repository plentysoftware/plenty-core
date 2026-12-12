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
    // Measured as people would get it: a release build with unused code removed. Signed with this computer's
    // debug key only so it installs for the trial; real releases are signed in GitHub Actions.
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("debug")
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
}

dependencies {
    // the version android-activity 0.6 asks for (its README)
    implementation("androidx.games:games-activity:4.4.0")
    // GameActivity is built on AppCompatActivity, which games-activity doesn't bring with it
    implementation("androidx.appcompat:appcompat:1.7.1")
}
