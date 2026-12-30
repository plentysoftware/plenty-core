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
    // Android Lint as a failing check (Plenty Core 0.35.2, outside review ENG-04; Check's shell-java job runs
    // lintRelease): any error or warning fails. Off only: the checks that ask Maven and Google what's newest, which
    // change by themselves and not with this code.
    lint {
        abortOnError = true
        warningsAsErrors = true
        checkReleaseBuilds = true
        textReport = true
        textOutput = file("stdout")
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }
}

dependencies {
    // smbj (Apache-2.0), as Plenty Files 0.20.x; SMB 2 and 3 only, never the unsafe SMB 1
    implementation("com.hierynomus:smbj:0.13.0")
}
