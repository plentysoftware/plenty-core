package org.plentysoftware.shell;

/**
 * The answers to texts and picture messages this app sent (sent, delivered, MMS sent and downloaded): the same work as
 * {@link PlentySmsIn}, on its own unexported receiver, because these come from the app's own pending intents and
 * PlentySmsIn is guarded by a permission only Android's phone holds.
 */
public class PlentySmsReport extends PlentySmsIn {
}
