// plenty-shell's SMB client (Plenty Core 0.33.0; Plenty Files' and Plenty Music's network folders): smbj, the SMB 2 and
// 3 client the Kotlin Plenty Files used, behind a few calls Rust makes by name (plenty_shell::smb). Its own library so
// only apps that reach SMB shares carry it. No logic here.
plugins { id("com.android.library") }

android {
    namespace = "org.plentysoftware.shell.smb"
    compileSdk = 36
    defaultConfig {
        minSdk = 26
        consumerProguardFiles("consumer-rules.pro")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    // smbj (Apache-2.0), as Plenty Files 0.20.x; SMB 2 and 3 only, never the unsafe SMB 1
    implementation("com.hierynomus:smbj:0.13.0")
}
