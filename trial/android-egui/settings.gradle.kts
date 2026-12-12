// Phase 0 toolkit trial: the Android wrapper for the egui trial. No code of its own: Google's GameActivity
// (androidx.games) starts the Rust library (built by `cargo ndk` into ../egui/jniLibs). GameActivity, not
// NativeActivity, because egui's screen-reader support (AccessKit) only works with it.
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
rootProject.name = "plenty-trial-egui"
include(":app")
