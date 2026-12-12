plugins { id("com.android.application") }

android {
    namespace = "org.plentysoftware.trial.slint"
    compileSdk = 36
    defaultConfig {
        applicationId = "org.plentysoftware.trial.slint"
        minSdk = 30
        targetSdk = 36
        versionCode = 1
        versionName = "0.1-trial"
    }
    sourceSets["main"].jniLibs.directories.add("../../slint/jniLibs")
    packaging { jniLibs { useLegacyPackaging = false } }
    // Measured as people would get it: a release build with unused code removed. Signed with this computer's
    // debug key only so it installs for the trial; real releases are signed in GitHub Actions.
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}
