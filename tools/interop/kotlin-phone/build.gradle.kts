// A Kotlin "phone" for checking that Rust phones and today's Kotlin phones sync with each other. It compiles the
// REAL phone-sync code from the plenty-apps clone at build time (nothing copied by hand): SyncWire, SyncLedger,
// SyncCore, SyncCrypto, SyncFolderFile, FileRef, PlentyChunks, ConnectBox, ConnectProtocol, PlentyNet. Only
// ConnectPush.deletes (in an Android file) is stood in for, with the same rule. It also writes vectors/region (the
// region defaults for every country, from PlentyFormatDefaults and the JVM's locale data): `region <vectors dir>`.
// Build (from plenty-core):
//   ../plenty-apps/gradlew -p tools/interop/kotlin-phone installDist
// Then the Rust test finds build/install/plenty-kotlin-phone/bin/plenty-kotlin-phone.
plugins {
    kotlin("jvm") version "2.4.20"
    application
}

repositories { mavenCentral() }

dependencies { implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0") }

val home: String = System.getProperty("user.home")
val appsRepo = file((findProperty("appsRepo") as String?) ?: "$home/plenty/plenty-apps")
val generated = layout.buildDirectory.dir("generated/real")
val real = listOf(
    "sync/SyncWire.kt", "sync/SyncLedger.kt", "sync/SyncCore.kt", "sync/SyncCrypto.kt", "sync/SyncFolderFile.kt", "sync/FileRef.kt",
    "share/PlentyChunks.kt", "connect/ConnectBox.kt", "connect/ConnectProtocol.kt", "PlentyNet.kt", "theme/PlentyFormatDefaults.kt",
)

val realSources by tasks.registering {
    val base = appsRepo.resolve("commons/src/main/kotlin/org/plentysoftware")
    inputs.files(real.map { base.resolve(it) })
    outputs.dir(generated)
    doLast {
        val out = generated.get().asFile
        real.forEach { f -> base.resolve(f).copyTo(out.resolve(f), overwrite = true) }
    }
}

sourceSets.main { kotlin.srcDir(generated) }
tasks.named("compileKotlin") { dependsOn(realSources) }
application { mainClass.set("KotlinPhoneKt") }
