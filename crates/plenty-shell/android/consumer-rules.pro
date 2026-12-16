# The classes Android or Rust find by name: keep them and their native methods.
-keep class org.plentysoftware.shell.** { *; }
-keepclasseswithmembernames class * { native <methods>; }
# WorkManager's Room database is made by reflection (found on the Pixel 9a: R8 removed its constructor and the app
# stopped at start).
-keep class * extends androidx.room.RoomDatabase { <init>(); }
# The WorkManager classes Rust calls through JNI (background.rs): R8 can't see those calls.
-keep public class androidx.work.WorkManager { public *; }
-keep public class androidx.work.Data$Builder { public *; }
-keep public class androidx.work.Constraints$Builder { public *; }
-keep public class androidx.work.NetworkType { public *; }
-keep public class androidx.work.ExistingWorkPolicy { public *; }
-keep public class androidx.work.ExistingPeriodicWorkPolicy { public *; }
-keep public class androidx.work.WorkRequest$Builder { public *; }
-keep public class androidx.work.OneTimeWorkRequest$Builder { public *; }
-keep public class androidx.work.PeriodicWorkRequest$Builder { public *; }
# and the classes named in those methods' signatures, so their names stay as Rust spells them
-keep public class androidx.work.Data { public *; }
-keep public class androidx.work.Constraints { public *; }
-keep public class androidx.work.WorkRequest { public *; }
-keep public class androidx.work.OneTimeWorkRequest { public *; }
-keep public class androidx.work.PeriodicWorkRequest { public *; }
-keep public interface androidx.work.Operation
# The QR scanner's activity is started by name.
-keep class com.journeyapps.barcodescanner.** { *; }
# zxing-android-embedded's ScanContract names androidx.activity's ActivityResultContract, which isn't in the apps
# (the shell starts the scanner by intent, never through ScanContract); without this R8 stops an app's release
# build. Apps that carry the same line in their own rules can drop it.
-dontwarn androidx.activity.result.contract.ActivityResultContract
# FileProvider.getUriForFile, called from Rust (files.rs share_file).
-keep public class androidx.core.content.FileProvider { public *; }
