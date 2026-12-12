// Compiles the REAL sealing code of two apps, read from their clones at build time (nothing is copied by hand):
//   Plenty Files: app/src/main/kotlin/org/plentysoftware/files/share/Parcel.kt (pure Java APIs, used as it is)
//   Plenty Mail:  MailBackupFormat, the self-contained object at the end of app-common/.../mail/MailBackup.kt
//                 (that file also holds Android code, so only the object and its plain imports are taken)
// Run (from plenty-core):
//   ../plenty-apps/gradlew -p tools/make-vectors/kotlin-apps run --args="$PWD/vectors"
// Repos default to ~/plenty/plenty-files and ~/plenty/plenty-mail; override with -PfilesRepo=… -PmailRepo=…
plugins {
    kotlin("jvm") version "2.4.20"
    application
}

repositories { mavenCentral() }

dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0")
    implementation("org.json:json:20250517")
}

val home: String = System.getProperty("user.home")
val filesRepo = file((findProperty("filesRepo") as String?) ?: "$home/plenty/plenty-files")
val mailRepo = file((findProperty("mailRepo") as String?) ?: "$home/plenty/plenty-mail")
val generated = layout.buildDirectory.dir("generated/apps")

val appSources by tasks.registering {
    val parcel = filesRepo.resolve("app/src/main/kotlin/org/plentysoftware/files/share/Parcel.kt")
    val mail = mailRepo.resolve("app-common/src/main/kotlin/org/plentysoftware/mail/MailBackup.kt")
    inputs.files(parcel, mail)
    outputs.dir(generated)
    doLast {
        val out = generated.get().asFile
        out.resolve("files").mkdirs()
        parcel.copyTo(out.resolve("files/Parcel.kt"), overwrite = true)
        val text = mail.readText()
        val start = text.indexOf("object MailBackupFormat")
        check(start > 0) { "MailBackupFormat not found in $mail" }
        val kdoc = text.lastIndexOf("/**", start)
        val imports = text.lines().filter { l ->
            l.startsWith("import java.") || l.startsWith("import javax.") || l.startsWith("import kotlinx.serialization.") || l.startsWith("import org.json.")
        }
        out.resolve("mail").mkdirs()
        out.resolve("mail/MailBackupFormat.kt").writeText(
            "// Taken at build time from ${mail.path} (MailBackupFormat only). Don't edit.\npackage org.plentysoftware.mail\n\n" +
                imports.joinToString("\n") + "\n\n" + text.substring(if (kdoc in 0 until start) kdoc else start),
        )
    }
}

sourceSets.main { kotlin.srcDir(generated) }
tasks.named("compileKotlin") { dependsOn(appSources) }

application { mainClass.set("AppVectorsKt") }
tasks.named<JavaExec>("run") {
    environment("PLENTY_FILES_COMMIT", providers.exec { commandLine("git", "-C", filesRepo.path, "rev-parse", "HEAD") }.standardOutput.asText.get().trim())
    environment("PLENTY_MAIL_COMMIT", providers.exec { commandLine("git", "-C", mailRepo.path, "rev-parse", "HEAD") }.standardOutput.asText.get().trim())
}
