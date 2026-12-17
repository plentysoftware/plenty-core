# The map's class is reached from Rust through JNI by name
-keep class org.plentysoftware.shell.map.PlentyMap { *; }
-keep class org.maplibre.android.** { *; }
-dontwarn org.maplibre.android.**
