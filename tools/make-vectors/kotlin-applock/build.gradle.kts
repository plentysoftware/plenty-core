// Compiles the REAL App lock hash of the Kotlin apps, read from the plenty-apps clone at build time (nothing copied by
// hand): commons/src/main/kotlin/org/plentysoftware/PlentyHash.kt (pure Java APIs). Writes vectors/applock/kotlin.json.
// Run (from plenty-core):
//   ../plenty-apps/gradlew -p tools/make-vectors/kotlin-applock run --args="$PWD/vectors"
// The clone defaults to ~/plenty/plenty-apps; override with -PappsRepo=…
plugins {
    kotlin("jvm") version "2.4.20"
    application
}

repositories { mavenCentral() }

val home: String = System.getProperty("user.home")
val appsRepo = file((findProperty("appsRepo") as String?) ?: "$home/plenty/plenty-apps")
val generated = layout.buildDirectory.dir("generated/apps")

val appSources by tasks.registering {
    val hash = appsRepo.resolve("commons/src/main/kotlin/org/plentysoftware/PlentyHash.kt")
    inputs.files(hash)
    outputs.dir(generated)
    doLast {
        val out = generated.get().asFile
        out.mkdirs()
        hash.copyTo(out.resolve("PlentyHash.kt"), overwrite = true)
    }
}

sourceSets.main { kotlin.srcDir(generated) }
tasks.named("compileKotlin") { dependsOn(appSources) }

application { mainClass.set("AppLockVectorsKt") }
tasks.named<JavaExec>("run") {
    environment("PLENTY_APPS_COMMIT", providers.exec { commandLine("git", "-C", appsRepo.path, "rev-parse", "HEAD") }.standardOutput.asText.get().trim())
}
