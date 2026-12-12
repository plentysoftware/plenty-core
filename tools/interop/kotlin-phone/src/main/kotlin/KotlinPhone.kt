// The Kotlin phone: one round (or a pairing) on a socket, with a few records, printing what it ended with as JSON.
//   plenty-kotlin-phone respond <port> <appKey b64u> <pairId> <work dir>      listens, answers one round
//   plenty-kotlin-phone initiate <port> <appKey b64u> <pairId> <work dir>     connects, starts one round
//   plenty-kotlin-phone pair-show <port> <secret b64u> <work dir>             shows a code: answers the scanning phone
//   plenty-kotlin-phone folder <folder> <password> <work dir>                 reads and writes a folder-sync file
// Records: "notes" with k1 {title: "From Kotlin"} and a photo it holds; prints {"notes": {...}, "files": [...]}.
import kotlinx.serialization.json.*
import org.plentysoftware.sync.*
import java.io.File
import java.net.ServerSocket
import java.net.Socket

class Phone(val dir: File) : SyncCore.Store {
    val notes = LinkedHashMap<String, JsonObject>()
    val files = HashMap<String, ByteArray>()
    var n = 0
    override fun records(collection: String) = notes.toMap()
    override fun write(collection: String, localId: String?, data: JsonObject): String? {
        val id = localId ?: "in${++n}"
        notes[id] = data
        return id
    }
    override fun delete(collection: String, localId: String) { notes.remove(localId) }
    override fun files(collection: String, data: JsonObject): List<FileRef> =
        (data["photo"] as? JsonPrimitive)?.contentOrNull?.let { listOf(FileRef(it, -1, it)) }.orEmpty()
    override fun openFile(collection: String, ref: FileRef) = files[ref.hash]?.inputStream()
    override fun saveFile(collection: String, ref: FileRef, file: File): Boolean { files[ref.hash] = file.readBytes(); return true }
}

fun photo(): ByteArray = ByteArray(1_300_000) { (it % 241).toByte() }

fun setup(work: File): Pair<Phone, SyncCore> {
    val p = Phone(work)
    val ph = photo()
    val h = SyncCrypto.b64u(java.security.MessageDigest.getInstance("SHA-256").digest(ph))
    p.notes["k1"] = buildJsonObject { put("title", "From Kotlin"); put("photo", h) }
    p.files[h] = ph
    val core = SyncCore(SyncLedger("kotlinPhone01"), listOf("notes"), SyncLedger.REFS, p, File(work, "parts"))
    core.scan(System.currentTimeMillis())
    return p to core
}

fun side(core: SyncCore) = object : SyncWire.Side {
    override fun outgoing(pair: SyncWire.Link) = core.outgoing(pair.peer)
    override fun delivered(pair: SyncWire.Link, mark: Long) = core.delivered(pair.peer, mark)
    override fun take(pair: SyncWire.Link, items: List<SyncLedger.Item>) = core.take(pair.peer, items)
    override val files: SyncWire.Files get() = core
}

fun report(p: Phone, extra: JsonObject = JsonObject(emptyMap())) {
    println(buildJsonObject {
        put("notes", JsonObject(p.notes))
        put("files", JsonArray(p.files.keys.sorted().map { JsonPrimitive(it) }))
        extra.forEach { (k, v) -> put(k, v) }
    })
}

fun main(args: Array<String>) {
    when (args[0]) {
        "respond", "initiate" -> {
            val port = args[1].toInt()
            val link = SyncWire.Link(args[3], SyncCrypto.unb64u(args[2])!!)
            val (p, core) = setup(File(args[4]))
            val s = if (args[0] == "respond") ServerSocket(port).use { println("ready"); System.out.flush(); it.accept() } else Socket("127.0.0.1", port)
            s.use {
                val r = if (args[0] == "respond") SyncWire.respond(it.getInputStream(), it.getOutputStream(), listOf(link), side(core))
                else SyncWire.initiate(it.getInputStream(), it.getOutputStream(), link, side(core))
                report(p, buildJsonObject { put("sent", r.sent); put("received", r.received); put("got_files", r.files) })
            }
        }
        "pair-show" -> {
            val port = args[1].toInt()
            val kp = SyncCrypto.newKeyPair()
            val offer = SyncWire.PairOffer("192.168.1.20", port, SyncCrypto.unb64u(args[2])!!, kp.public.encoded, "notes", "Kotlin phone")
            ServerSocket(port).use { ss ->
                println(offer.link()); System.out.flush()
                ss.accept().use { s ->
                    val pairing = SyncWire.pairAnswer(s.getInputStream(), s.getOutputStream(), offer, kp.private, "kotlinPhone01", "Kotlin phone")
                    val ok = pairing.confirm(true)
                    println(buildJsonObject { put("code", pairing.code); put("ok", ok); put("peer", pairing.peer); put("root", SyncCrypto.b64u(pairing.root)) })
                }
            }
        }
        "region" -> {
            val commit = ProcessBuilder("git", "-C", System.getProperty("user.home") + "/plenty/plenty-apps", "rev-parse", "HEAD").start().inputStream.bufferedReader().readText().trim()
            val out = buildJsonObject {
                put("about", "What each region writes by default (Settings, Format), from the Kotlin PlentyFormatDefaults on the JVM's locale data: units, temperature, currency, date format, 24-hour time, first day of the week (1 = Sunday), and the decimal and thousands marks. Rust carries this table as it is.")
                put("source", buildJsonObject { put("writer", "tools/interop/kotlin-phone (region)"); put("plenty_apps", commit); put("java", System.getProperty("java.version")) })
                put("countries", buildJsonObject {
                    java.util.Locale.getISOCountries().sorted().forEach { cc ->
                        val d = org.plentysoftware.theme.PlentyFormatDefaults.forCountry(cc)
                        val s = org.plentysoftware.theme.PlentyFormatDefaults.separatorsFor(cc)
                        put(cc, buildJsonObject {
                            put("name", java.util.Locale("", cc).getDisplayCountry(java.util.Locale.ENGLISH))
                            put("metric", d.metric); put("fahrenheit", d.fahrenheit); put("currency", d.currency)
                            put("date", d.dateFormat); put("h24", d.use24Hour); put("first_day", d.firstDayOfWeek)
                            put("decimal", s.decimal.toString()); put("thousands", s.thousands.toString())
                        })
                    }
                })
                put("date_format_for", buildJsonObject {
                    listOf("d/MM/yy", "M/d/yy", "y-MM-dd", "dd.MM.yy", "dd-MM-yy", "yy/MM/dd", "", "d MMM y").forEach { put(it, org.plentysoftware.theme.PlentyFormatDefaults.dateFormatFor(it)) }
                })
            }
            File(args[1], "region").mkdirs()
            File(args[1], "region/kotlin.json").writeText(Json { prettyPrint = true }.encodeToString(JsonObject.serializer(), out) + "\n")
            println("wrote region")
        }
        "folder" -> {
            val folder = File(args[1])
            val pw = args[2].toCharArray()
            val (p, core) = setup(File(args[3]))
            val keys = SyncFolderFile.Keys { salt, rounds -> SyncCrypto.passwordKey(pw, salt, rounds) }
            var read = 0
            folder.listFiles()?.forEach { f ->
                val phone = SyncFolderFile.phoneOf("notes", f.name) ?: return@forEach
                if (phone == "kotlinPhone01") return@forEach
                val c = SyncFolderFile.decode(f.readBytes(), keys, allowPlain = false)
                if (core.take(phone, c.items)) read++
            }
            val salt = SyncCrypto.random(16)
            val key = SyncCrypto.passwordKey(pw, salt, 10_000)
            File(folder, SyncFolderFile.fileName("notes", "kotlinPhone01")).writeBytes(
                SyncFolderFile.encode(SyncFolderFile.Content("notes", "kotlinPhone01", "Kotlin phone", System.currentTimeMillis(), core.snapshot()), key, salt, 10_000))
            report(p, buildJsonObject { put("read", read) })
        }
    }
}
