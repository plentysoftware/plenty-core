// Writes vectors/notelock/kotlin.json: locked notes and their sealed photos and files, made by Plenty Notes 0.20.4's
// real NoteLock (compiled in by build.gradle.kts). Made-up passwords and notes only. New locks take 600,000 rounds;
// most cases here are built at the 100,000 Notes still accepts (the same Key, through the same JCE calls NoteLock's
// derive makes), so checking them stays quick.

package org.plentysoftware.notes

import java.io.File
import java.util.Base64
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

private fun q(s: String) = "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n").replace("\r", "\\r").replace("\t", "\\t") + "\""
private val b64 = Base64.getUrlEncoder().withoutPadding()

private fun keyAt(password: String, salt: ByteArray, rounds: Int): NoteLock.Key {
    val spec = PBEKeySpec(password.toCharArray(), salt, rounds, 256)
    return NoteLock.Key(salt, rounds, SecretKeySpec(SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).encoded, "AES"))
}

fun main(args: Array<String>) {
    val dir = File(args.firstOrNull() ?: error("Give the vectors folder"))
    val commit = System.getenv("PLENTY_NOTES_COMMIT") ?: "unknown"
    val notice = "🔒 This note is locked with a password in Plenty Notes. Open it in Plenty Notes to read it."
    val notes = listOf(
        Triple("correct horse", "# Bank\nThe PIN is not here.\n- [ ] ring them #money", 100_000),
        Triple("pässwörd ✓", "Ünïcödé text, emoji 🙂 and a ![photo](.attachments/photo-1.jpg)", 100_000),
        Triple("password1", "", 100_000),
        Triple("a much longer password with spaces", "line one\r\nline two\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n", 100_000),
        Triple("six66!", "The 600,000 rounds every new lock takes.", NoteLock.ROUNDS),
    )
    val rows = notes.mapIndexed { i, (password, text, rounds) ->
        val salt = ByteArray(16) { ((it * 7 + i * 31 + 3) and 0xff).toByte() }
        val key = keyAt(password, salt, rounds)
        val locked = NoteLock.seal(text, key, notice)
        check(NoteLock.isLocked(locked)) { "not locked" }
        check(NoteLock.open(locked, NoteLock.keyFor(locked, password.toCharArray())) == text) { "didn't open" }
        val wrong = try { NoteLock.keyFor(locked, (password + "x").toCharArray()); false } catch (_: NoteLock.WrongPassword) { true }
        check(wrong) { "a wrong password opened it" }
        "    {\"password\": ${q(password)}, \"text\": ${q(text)}, \"rounds\": $rounds, \"salt\": ${q(b64.encodeToString(salt))}, \"locked\": ${q(locked)}}"
    }
    val fileKeySalt = ByteArray(16) { (it * 3 + 1).toByte() }
    val fileKey = keyAt("correct horse", fileKeySalt, 100_000)
    val files = listOf(ByteArray(0), "a small file".toByteArray(), ByteArray(5000) { (it % 251).toByte() }).map { bytes ->
        val sealed = NoteLock.sealBytes(bytes, fileKey)
        // what today's code gives back (an empty file sealed is 35 bytes, which isSealedBytes doesn't take as sealed)
        val opened = NoteLock.openBytes(sealed, fileKey)
        "    {\"bytes\": ${q(b64.encodeToString(bytes))}, \"sealed\": ${q(b64.encodeToString(sealed))}, \"is_sealed\": ${NoteLock.isSealedBytes(sealed)}, \"opens_to\": ${q(b64.encodeToString(opened))}}"
    }
    // what today's rules say about texts that only look locked
    val looks = listOf(
        "<!-- plenty-lock v1 600000 AAAAAAAAAAAAAAAAAAAAAA AAAAAAAAAAAAAAAA AAAA -->",
        "<!-- plenty-lock v1 600000 AAAA AAAAAAAAAAAAAAAA AAAA -->",
        "<!-- plenty-lock v2 600000 AAAAAAAAAAAAAAAAAAAAAA AAAAAAAAAAAAAAAA AAAA -->",
        "text before\n<!-- plenty-lock v1 1 AAAAAAAAAAAAAAAAAAAAAA AAAAAAAAAAAAAAAA A -->\ntext after",
        "plain note",
    ).map { "    {\"text\": ${q(it)}, \"locked\": ${NoteLock.isLocked(it)}}" }
    val out = File(dir, "notelock").also { it.mkdirs() }
    File(out, "kotlin.json").writeText(
        "{\n  \"about\": \"Plenty Notes' locked notes: the notice, then <!-- plenty-lock v1 rounds salt iv sealed --> (AES-256-GCM, PBKDF2-HMAC-SHA256, AAD plenty-notes-lock-v1), and photos and files as PNLOCK1 | iv | sealed (AAD PNLOCK1). files[] use the key of password 'correct horse', 100,000 rounds, salt file_salt\",\n" +
            "  \"source\": {\"writer\": \"plenty-core tools/make-vectors/kotlin-notelock (plenty-notes NoteLock.kt, compiled from the repo)\", \"plenty_notes\": ${q(commit)}, \"java\": ${q(System.getProperty("java.version"))}},\n" +
            "  \"notice\": ${q(notice)},\n" +
            "  \"notes\": [\n" + rows.joinToString(",\n") + "\n  ],\n" +
            "  \"file_salt\": ${q(b64.encodeToString(fileKeySalt))},\n" +
            "  \"files\": [\n" + files.joinToString(",\n") + "\n  ],\n" +
            "  \"looks_locked\": [\n" + looks.joinToString(",\n") + "\n  ]\n}\n",
    )
}
