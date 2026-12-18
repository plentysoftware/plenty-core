// The Android wrapper for the plenty-ui sample. No code of its own: Android's NativeActivity starts the Rust library
// (built by `cargo ndk` into ../plenty-sample/jniLibs). In apps this is plenty-shell's job.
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
rootProject.name = "plenty-sample"
include(":app")
// plenty-shell's Android classes (the Worker)
include(":shell")
project(":shell").projectDir = file("../../crates/plenty-shell/android")
// plenty-shell's camera (CameraX), compiled by Check; the sample's app doesn't carry it
include(":shell-camera")
project(":shell-camera").projectDir = file("../../crates/plenty-shell/android-camera")
include(":shell-map")
project(":shell-map").projectDir = file("../../crates/plenty-shell/android-map")
// plenty-shell's SMB client (smbj), compiled by Check; the sample's app doesn't carry it
include(":shell-smb")
project(":shell-smb").projectDir = file("../../crates/plenty-shell/android-smb")
