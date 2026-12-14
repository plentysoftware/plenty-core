package org.plentysoftware

import java.security.SecureRandom
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.PBEKeySpec

/**
 * App lock PINs and patterns are stored as a salted, slow hash (PBKDF2-HMAC-SHA256, 210,000 rounds), not the
 * plain SHA-1 Fossify used, so a copied settings file doesn't give the PIN away in a second. Stored as
 * "p2:<salt>:<hash>". Locks set before this still work (their old hash is compared as before) and are
 * upgraded the next time the lock is set.
 */
object PlentyHash {
    private const val PREFIX = "p2:"
    private const val ROUNDS = 210_000

    /** What [entered] (the old-style SHA-1 hex of the PIN or pattern) should be compared with [stored] as. */
    fun forCompare(entered: String, stored: String): String {
        if (entered.isEmpty()) return entered
        if (stored.isNotEmpty() && !stored.startsWith(PREFIX)) return entered      // an old lock: compare as before
        val salt = if (stored.startsWith(PREFIX)) stored.removePrefix(PREFIX).substringBefore(':') else newSalt()
        return PREFIX + salt + ":" + derive(entered, salt)
    }

    private fun newSalt(): String {
        val bytes = ByteArray(16).also { SecureRandom().nextBytes(it) }
        return bytes.joinToString("") { "%02x".format(it) }
    }

    fun derive(secret: String, salt: String): String {
        val spec = PBEKeySpec(secret.toCharArray(), salt.toByteArray(), ROUNDS, 256)
        val key = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).encoded
        spec.clearPassword()
        return key.joinToString("") { "%02x".format(it) }
    }
}
