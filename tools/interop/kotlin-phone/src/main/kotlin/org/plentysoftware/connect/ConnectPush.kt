package org.plentysoftware.connect

// Stand-in for the one rule SyncLedger uses from ConnectPush (an Android file): the same rule, word for word.
object ConnectPush {
    const val SMALL = 20
    const val CONFIRM_MS = 60 * 60 * 1000L
    enum class Deletes { SEND, HOLD }
    fun deletes(known: Int, deleting: Int, heldSince: Long?, now: Long): Deletes {
        if (deleting == 0) return Deletes.SEND
        val big = deleting > SMALL && deleting * 2 > known
        if (!big) return Deletes.SEND
        return if (heldSince != null && now - heldSince >= CONFIRM_MS) Deletes.SEND else Deletes.HOLD
    }
}
