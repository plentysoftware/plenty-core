// Phase 0 toolkit trial: the Android wrapper for the Slint trial built against Slint's screen-reader branch. No code of its own: Android's NativeActivity
// starts the Rust library (built by `cargo ndk` into ../slint-a11y/jniLibs).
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
rootProject.name = "plenty-trial-slint-a11y"
include(":app")
