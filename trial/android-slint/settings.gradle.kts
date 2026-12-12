// Phase 0 toolkit trial: the Android wrapper for the Slint trial. No code of its own: Android's NativeActivity
// starts the Rust library (built by `cargo ndk` into ../slint/jniLibs).
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "plenty-trial-slint"
include(":app")
