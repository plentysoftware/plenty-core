# The SMB client's class is reached from Rust through JNI by name
-keep class org.plentysoftware.shell.smb.PlentySmb { *; }
# smbj finds its message classes and BouncyCastle's ciphers by name
-keep class com.hierynomus.** { *; }
-keep class net.engio.mbassy.** { *; }
-keep class org.bouncycastle.** { *; }
-dontwarn com.hierynomus.**
-dontwarn net.engio.mbassy.**
-dontwarn org.bouncycastle.**
-dontwarn org.slf4j.**
-dontwarn javax.el.**
-dontwarn org.ietf.jgss.**
