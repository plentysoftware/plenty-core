plugins { id("com.android.application") }

android {
    namespace = "org.plentysoftware.sample"
    compileSdk = 36
    defaultConfig {
        applicationId = "org.plentysoftware.sample"
        minSdk = 30
        targetSdk = 36
        versionCode = 1
        versionName = "0.1-sample"
        // -PappSuffix=.two makes a second copy, to try the family door between two apps
        providers.gradleProperty("appSuffix").orNull?.let { applicationIdSuffix = it }
    }
    sourceSets["main"].jniLibs.directories.add("../../plenty-sample/jniLibs")
    packaging { jniLibs { useLegacyPackaging = false } }
    // Signed with this computer's debug key only so it installs for checking; real releases are signed in GitHub Actions.
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

dependencies { implementation(project(":shell")) }
