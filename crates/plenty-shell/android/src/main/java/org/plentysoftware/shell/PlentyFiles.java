package org.plentysoftware.shell;

import androidx.core.content.FileProvider;

/**
 * Shares files Plenty's shared code makes (exports, Send once) with another app, from the cache folder's "plenty"
 * folder, at the Kotlin apps' address (<package>.plentyfiles). Its own class so it never clashes with another
 * FileProvider. No logic here (docs/SHELL.md); Rust removes files there after a day.
 */
public final class PlentyFiles extends FileProvider {
}
