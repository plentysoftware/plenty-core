// Compiles the REAL locked-note code of Plenty Notes 0.20.4, read from the plenty-notes clone at build time (nothing
// copied by hand): app/src/main/kotlin/org/plentysoftware/notes/NoteLock.kt (pure Java APIs). Writes
// vectors/notelock/kotlin.json.
// Run (from plenty-core):
//   ../plenty-apps/gradlew -p tools/make-vectors/kotlin-notelock run --args="$PWD/vectors"
// The clone defaults to ~/plenty/plenty-notes; override with -PnotesRepo=…
plugins {
    kotlin("jvm") version "2.4.20"
    application
}

repositories { mavenCentral() }

val home: String = System.getProperty("user.home")
val notesRepo = file((findProperty("notesRepo") as String?) ?: "$home/plenty/plenty-notes")
val generated = layout.buildDirectory.dir("generated/apps")

val appSources by tasks.registering {
    val lock = notesRepo.resolve("app/src/main/kotlin/org/plentysoftware/notes/NoteLock.kt")
    inputs.files(lock)
    outputs.dir(generated)
    doLast {
        val out = generated.get().asFile
        out.mkdirs()
        lock.copyTo(out.resolve("NoteLock.kt"), overwrite = true)
    }
}

sourceSets.main { kotlin.srcDir(generated) }
tasks.named("compileKotlin") { dependsOn(appSources) }

application { mainClass.set("org.plentysoftware.notes.NoteLockVectorsKt") }
tasks.named<JavaExec>("run") {
    environment("PLENTY_NOTES_COMMIT", providers.exec { commandLine("git", "-C", notesRepo.path, "rev-parse", "main") }.standardOutput.asText.get().trim())
}
