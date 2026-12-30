package de.xy8000.statsbiker

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns

/**
 * The Android side of the SAF export destination (issue 671).
 *
 * Android's save dialog (`tauri-plugin-dialog`, ACTION_CREATE_DOCUMENT) does
 * not answer a filesystem path: the Storage Access Framework creates the
 * document inside a `DocumentsProvider` (Downloads:
 * `com.android.providers.downloads.documents`) and hands back its
 * `content://…` document URI. No temp file can be created beside such a URI
 * and there is nothing to rename, so the shared export writer never treats it
 * as a path: the Rust bridge in `crates/sb-adapter-android` calls this object
 * over JNI with the URI and the rendered bytes.
 *
 * The write is the documented SAF route — `ContentResolver.openOutputStream`
 * on the document URI, the same `ContentResolver` path `tauri-plugin-fs` takes
 * for its own `content://` writes (`openAssetFileDescriptor`) — and `"w"`
 * (write, no append) is the mode that plugin uses. The dialog always creates a
 * fresh document, so there is a previous content to truncate. This object only
 * does what needs the Android runtime: the export writer owns the decision,
 * the bytes and the error wording; here the answer is a status line,
 * `ok:<display name>` (the name the provider lists, which Downloads shows) or
 * `err:<detail>` (the exception class and message, or that no stream could be
 * opened).
 */
object Documents {
    @Volatile
    private var context: Context? = null

    /**
     * Called from `MainActivity.onCreate` with the application context — the
     * same hand-over as `ClusterDiscovery` / `Secrets` / `Radio`.
     */
    @JvmStatic
    fun attach(context: Context) {
        this.context = context.applicationContext
    }

    /**
     * Write [bytes] into the document at [uri] and answer `ok:<display name>`
     * or `err:<detail>`. Never throws into the JNI caller: every failure is an
     * `err:` line the Rust side turns into a permanent export-write error.
     */
    @JvmStatic
    fun writeDocument(uri: String, bytes: ByteArray): String {
        val context = this.context ?: return "err:no application context"
        return try {
            val document = Uri.parse(uri)
            val stream = context.contentResolver.openOutputStream(document, "w")
                ?: return "err:the document provider opened no stream"
            stream.use { output ->
                output.write(bytes)
                output.flush()
            }
            "ok:" + displayName(context, document)
        } catch (error: Throwable) {
            "err:" + error.javaClass.simpleName + ": " + (error.message ?: "")
        }
    }

    /**
     * The document's display name from the provider (`OpenableColumns`), or —
     * when the provider lists none — the URI's own last segment.
     */
    private fun displayName(context: Context, uri: Uri): String {
        try {
            context.contentResolver
                .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                ?.use { cursor ->
                    if (cursor.moveToFirst()) {
                        val column = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (column >= 0) {
                            val name = cursor.getString(column)
                            if (!name.isNullOrEmpty()) return name
                        }
                    }
                }
        } catch (ignored: Throwable) {
            // A provider that refuses the name query is not a failed write:
            // the bytes are in the document, the caller falls back to the URI.
        }
        return uri.lastPathSegment ?: "document"
    }
}
