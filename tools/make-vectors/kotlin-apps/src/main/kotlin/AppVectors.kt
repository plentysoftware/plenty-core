// Writes vectors/parcels/kotlin.json (Plenty Files' Parcel) and vectors/mail-settings/kotlin.json (Plenty Mail's
// MailBackupFormat), using the apps' real code compiled in by build.gradle.kts. Made-up keys (vectors/keys.json) and
// made-up contents only. Big sealed bodies are written as binary files beside the JSON (secret scanners trip on long
// base64 by chance). Each value is opened again here as a check.

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.json.JSONObject
import org.plentysoftware.files.share.Parcel
import org.plentysoftware.mail.MailBackupFormat
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.security.KeyFactory
import java.security.spec.X509EncodedKeySpec
import java.util.Base64

private fun b64(b: ByteArray) = Base64.getUrlEncoder().withoutPadding().encodeToString(b)
private fun un(s: String) = Base64.getUrlDecoder().decode(s)
private fun bytes(n: Int, start: Int = 0) = ByteArray(n) { ((it + start) % 251).toByte() }
private val pretty = Json { prettyPrint = true }

private fun write(dir: File, path: String, value: JsonObject) {
    val f = File(dir, path)
    f.parentFile.mkdirs()
    f.writeText(pretty.encodeToString(JsonObject.serializer(), value) + "\n")
    println("wrote $path")
}

private fun check(ok: Boolean, what: String) {
    if (!ok) throw IllegalStateException("the app's own code didn't open its own output: $what")
}

fun main(args: Array<String>) {
    val dir = File(args.firstOrNull() ?: error("Give the vectors folder"))
    val keys = Json.parseToJsonElement(File(dir, "keys.json").readText()).jsonObject
    fun key(name: String, part: String) = keys.getValue(name).jsonObject.getValue(part).jsonPrimitive.content
    val filesCommit = System.getenv("PLENTY_FILES_COMMIT") ?: "unknown"
    val mailCommit = System.getenv("PLENTY_MAIL_COMMIT") ?: "unknown"

    // ---- Parcels ----
    val fileKey = bytes(32, 3)
    val recipients = listOf("phone_box", "phone_box_2")
    val wrapped = buildJsonArray {
        for (r in recipients) {
            val w = Parcel.wrap(fileKey, key(r, "spki"))
            check(Parcel.unwrap(w, Parcel.privateKey(un(key(r, "pkcs8"))), un(key(r, "spki"))).contentEquals(fileKey), "unwrap for $r")
            add(buildJsonObject { put("inbox_spki", key(r, "spki")); put("inbox_pkcs8", key(r, "pkcs8")); put("wrapped", w) })
        }
    }
    val names = buildJsonArray {
        for (n in listOf("Holiday photo.jpg", "Zoë’s café menu.pdf", "../../etc/passwd", ".hidden", "a\u0007b\\c", "   ", "x".repeat(130) + ".pdf")) {
            val sealed = Parcel.sealName(fileKey, n)
            add(buildJsonObject { put("name", n); put("sealed", sealed); put("opens_as", Parcel.openName(fileKey, sealed)) })
        }
    }
    File(dir, "parcels").mkdirs()
    val bodies = buildJsonArray {
        for ((i, size) in listOf(0, 1, 65_536, 65_537, 200_000).withIndex()) {
            val plain = bytes(size, i)
            val out = ByteArrayOutputStream()
            val sha = Parcel.sealStream(fileKey, ByteArrayInputStream(plain), out)
            val sealed = out.toByteArray()
            val back = ByteArrayOutputStream()
            Parcel.openStream(fileKey, ByteArrayInputStream(sealed), back)
            check(back.toByteArray().contentEquals(plain), "body of $size bytes")
            val path = "kotlin-body-$size.sealed"
            File(dir, "parcels/$path").writeBytes(sealed)
            add(
                buildJsonObject {
                    put("size", size)
                    put("plain_is", "bytes($size, start $i): byte k is (k + $i) mod 251")
                    put("file_path", path)
                    put("sha256", sha)
                    put("sealed_size", Parcel.sealedSize(size.toLong()))
                },
            )
        }
    }
    val safe = buildJsonArray {
        for (n in listOf("ok.txt", "a/b.txt", "..", "...x", " spaced ", "", "\u0000x", "y".repeat(200), "z".repeat(119) + ".tar.gz")) {
            add(buildJsonObject { put("name", n); put("safe", Parcel.safeName(n)) })
        }
    }
    write(
        dir,
        "parcels/kotlin.json",
        buildJsonObject {
            put("about", "Files sent through Plenty Connect, sealed on the phone by Plenty Files (share/Parcel.kt). The file key is wrapped for each recipient phone: 2-byte length | one-off P-256 SPKI | AES-256-GCM(iv 12 | ciphertext | tag) with key = HKDF-SHA256(ECDH, salt = one-off SPKI | recipient SPKI, 'plenty-parcel-v1 key'), AAD 'key'. Names: the same seal with AAD 'name'. Bodies: 'PLP1', then pieces of length (4) | iv (12) | ciphertext | tag, at most 64 KiB of plain each, AAD = piece number (8) | 1 if last else 0; a file always ends with a last piece (an empty file is one empty last piece). sha256 is of the sealed bytes, base64url.")
            put("source", buildJsonObject { put("writer", "plenty-core tools/make-vectors/kotlin-apps (Plenty Files' Parcel.kt, compiled from the repo)"); put("plenty_files", filesCommit); put("java", System.getProperty("java.version")) })
            put("file_key", b64(fileKey))
            put("wrapped", wrapped)
            put("names", names)
            put("bodies", bodies)
            put("safe_names", safe)
        },
    )

    // ---- Mail settings backup ----
    val passphrase = "bin night kettle reef"
    val salt = bytes(16, 21)
    val iterations = 600_000
    val mailKey = MailBackupFormat.derive(passphrase.toCharArray(), salt, iterations)
    val xml = "<?xml version='1.0' encoding='UTF-8'?>\n<k9settings format=\"1\" version=\"99\"><global><value key=\"theme\">dark</value></global><accounts><account uuid=\"00000000-0000-0000-0000-000000000001\"><name>Alice (made up)</name></account></accounts></k9settings>\n"
    val look = JSONObject().put("accent", "#B04F2C").put("black", true)
    val payload = MailBackupFormat.payload(xml.toByteArray(), look)
    val record = MailBackupFormat.seal(mailKey, salt, iterations, payload, "Alice's phone", 1, 1797052555000)
    check(MailBackupFormat.open(record, passphrase.toCharArray())!!.contentEquals(payload), "mail backup")
    check(MailBackupFormat.open(record, "not the passphrase".toCharArray()) == null, "wrong passphrase refused")
    val swapped = JsonObject(record + ("device" to JsonPrimitive("Someone else's phone")))
    check(MailBackupFormat.open(swapped, passphrase.toCharArray()) == null, "a changed header refused")
    write(
        dir,
        "mail-settings/kotlin.json",
        buildJsonObject {
            put("about", "Plenty Mail's settings backup, the 'mailsettings' record (MailBackupFormat in app-common/.../mail/MailBackup.kt). Key = PBKDF2-HMAC-SHA256(passphrase, salt, iter, 32). box = AES-256-GCM(gzip(payload)) with the tag at the end; AAD = 'plenty-mail-backup\\n1\\n<at>\\n<device>\\n<accounts>\\n<salt as base64url>\\n<iter>'. Open it and compare the payload; don't expect the same gzip bytes. A changed header field or the wrong passphrase must not open it.")
            put("source", buildJsonObject { put("writer", "plenty-core tools/make-vectors/kotlin-apps (Plenty Mail's MailBackupFormat, compiled from the repo)"); put("plenty_mail", mailCommit); put("java", System.getProperty("java.version")) })
            put("passphrase", passphrase)
            put("key", b64(mailKey))
            put("record", record)
            put("payload", String(payload))
            put("swapped_device_record", swapped)
            put("swapped_device_opens", false)
            put("wrong_passphrase_opens", false)
        },
    )
}
