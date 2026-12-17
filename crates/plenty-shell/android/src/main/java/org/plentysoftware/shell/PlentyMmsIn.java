package org.plentysoftware.shell;

/**
 * Picture messages' notices (WAP_PUSH_DELIVER) for the default texting app: the same work as {@link PlentySmsIn},
 * declared on its own because Android guards it with another permission (BROADCAST_WAP_PUSH).
 */
public class PlentyMmsIn extends PlentySmsIn {
}
