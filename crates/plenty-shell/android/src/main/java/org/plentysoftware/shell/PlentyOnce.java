package org.plentysoftware.shell;

import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Each reminder delivered once for each time it's due (Plenty Core 0.34.7): PlentyReminder keeps the last few hundred
 * (id, due time) it has shown, and a second delivery of the same one is dropped. On the Pixel 3a a clock change showed
 * a reminder late, and its alarm, still set, fired about 150 ms later and came to the app a second time. Plain Java
 * with no Android in it, so tools/PlentyOnceTest.java tests it in Check; kept as lines of "at TAB id".
 */
public final class PlentyOnce {
    /** How many deliveries are remembered (the oldest go first). */
    public static final int KEEP = 200;
    private final LinkedHashMap<String, Long> shown = new LinkedHashMap<>();

    /** From the kept text (null or empty for none; a line that doesn't read is left out). */
    public PlentyOnce(String text) {
        if (text == null) return;
        for (String line : text.split("\n")) {
            int tab = line.indexOf('\t');
            if (tab <= 0 || tab == line.length() - 1) continue;
            try {
                note(line.substring(tab + 1), Long.parseLong(line.substring(0, tab)));
            } catch (NumberFormatException e) {
                // left out
            }
        }
    }

    /** True the first time a reminder is delivered for this due time, and noted; false for a repeat. */
    public boolean first(String id, long at) {
        Long before = shown.get(id);
        if (before != null && before == at) return false;
        note(id, at);
        return true;
    }

    /** Whether a reminder with this id has been delivered (its alarm going off again after it was shown). */
    public boolean delivered(String id) {
        return shown.containsKey(id);
    }

    /** The text to keep. */
    public String text() {
        StringBuilder out = new StringBuilder();
        for (Map.Entry<String, Long> e : shown.entrySet()) {
            out.append(e.getValue()).append('\t').append(e.getKey()).append('\n');
        }
        return out.toString();
    }

    private void note(String id, long at) {
        if (id.indexOf('\n') >= 0) return;
        shown.remove(id);
        shown.put(id, at);
        Iterator<String> oldest = shown.keySet().iterator();
        while (shown.size() > KEEP && oldest.hasNext()) {
            oldest.next();
            oldest.remove();
        }
    }
}
