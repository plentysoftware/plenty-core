// Writes vectors/applock/kotlin.json: today's App lock hashes from the apps' real PlentyHash (compiled in by
// build.gradle.kts). Made-up PINs and patterns only. The PIN and pattern each become SHA-1 lowercase hex first, as
// Fossify's PinTab.getHashedPin and PatternLockUtils.patternToSha1 do (Android views, so done here the same way:
// SHA-1 of the UTF-8 text, zero-padded hex); PlentyHash then stretches that.

import org.plentysoftware.PlentyHash
import java.io.File
import java.math.BigInteger
import java.security.MessageDigest

private fun sha1Hex(text: String): String {
    val d = MessageDigest.getInstance("SHA-1").digest(text.toByteArray(Charsets.UTF_8))
    return String.format("%0${d.size * 2}x", BigInteger(1, d)).lowercase()
}

private fun q(s: String) = "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"") + "\""

fun main(args: Array<String>) {
    val dir = File(args.firstOrNull() ?: error("Give the vectors folder"))
    val commit = System.getenv("PLENTY_APPS_COMMIT") ?: "unknown"
    // a PIN is its digits; a pattern is each dot's row*3+column, joined
    val secrets = listOf("1234", "0000", "98765432", "01258", "036478", "4012")
    val salt = "00112233445566778899aabbccddeeff"
    val rows = secrets.map { s ->
        val entered = sha1Hex(s)
        val stretched = PlentyHash.derive(entered, salt)
        val stored = "p2:$salt:$stretched"
        // what today's code compares: against a new-style stored hash, and against an old Fossify SHA-1 one
        val againstNew = PlentyHash.forCompare(entered, stored)
        val againstOld = PlentyHash.forCompare(entered, entered)
        check(againstNew == stored) { "p2 compare" }
        check(againstOld == entered) { "old compare" }
        "    {\"secret\": ${q(s)}, \"sha1\": ${q(entered)}, \"salt\": ${q(salt)}, \"stored\": ${q(stored)}}"
    }
    val out = File(dir, "applock").also { it.mkdirs() }
    File(out, "kotlin.json").writeText(
        "{\n  \"about\": \"App lock: a PIN or pattern as SHA-1 hex, then PlentyHash's p2 (PBKDF2-HMAC-SHA256, 210,000 rounds, the salt's hex text as its bytes)\",\n" +
            "  \"source\": {\"writer\": \"plenty-core tools/make-vectors/kotlin-applock (plenty-apps PlentyHash.kt, compiled from the repo)\", \"plenty_apps\": ${q(commit)}, \"java\": ${q(System.getProperty("java.version"))}},\n" +
            "  \"cases\": [\n" + rows.joinToString(",\n") + "\n  ]\n}\n",
    )
    println("wrote applock/kotlin.json (${rows.size} cases)")
}
