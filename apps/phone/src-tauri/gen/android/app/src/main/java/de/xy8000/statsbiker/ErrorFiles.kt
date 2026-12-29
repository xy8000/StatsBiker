package de.xy8000.statsbiker

import android.content.Context
import android.os.Build
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.FileOutputStream

/**
 * The Kotlin half of the on-device error capture (PLT-25, DSN-09).
 *
 * Every file lands in `<getDataDir()>/errors/`, the same directory the Rust
 * panic hook and the start-error path write to: Tauri's `app_data_dir()` is
 * Android's `Context.getDataDir()` (`/data/user/0/<pkg>`), NOT `filesDir`
 * (`/data/user/0/<pkg>/files`). Writing to `filesDir/errors` kept every
 * Kotlin report — `launch.log` included — out of the Error reports screen,
 * which reads `<getDataDir()>/errors`.
 *
 *  * `launch.log` — one breadcrumb line per process start
 *    (`<epoch-ms> launch pid=<pid> version=<versionName>`), so a death before
 *    any handler still leaves "the process started" behind;
 *  * `android-<epoch>-<thread>.txt` — the default uncaught-exception handler
 *    (`SbApplication`): exception class, message, full stack, thread name,
 *    timestamp, device model, Android release / SDK level, supported ABIs,
 *    the page size (`Os.sysconf("SC_PAGESIZE")` — the 16-KB signal) and the
 *    app version;
 *  * `kotlin-init-<epoch>.txt` — a `MainActivity.onCreate` death before the
 *    first frame (a `SuperNotCalledException` is not the point: a
 *    `UnsatisfiedLinkError` / dlopen failure while `super.onCreate` loads the
 *    native library is), written before the throwable is rethrown.
 *
 * The directory cap mirrors the Rust side (`sb-adapter-export::error_reports`):
 * at most 10 files and at most 256 KB in total, the oldest deleted first. The
 * writer never throws: every step is wrapped, because a broken capturer must
 * not crash the app. Nothing is uploaded and no report carries a secret, a
 * credential or ride data.
 */
object ErrorFiles {
    /** The directory name inside the app data dir (the Rust side's `ERROR_DIR_NAME`). */
    const val DIR = "errors"
    /** The launch breadcrumb's file name. */
    const val LAUNCH_LOG = "launch.log"
    /** At most this many files stay in the directory; the oldest go first. */
    const val MAX_FILES = 10
    /** At most this many bytes stay in the directory in total. */
    const val MAX_BYTES = 256L * 1024L

    private const val KIND_ANDROID = "android-crash"
    private const val KIND_KOTLIN_INIT = "kotlin-init"

    /**
     * `<getDataDir()>/errors` (created lazily by the writers) — the directory
     * the Rust side reads (`app_data_dir()/errors` = `getDataDir()/errors` on
     * Android; `filesDir` is `<data-dir>/files` and was invisible to the
     * Error reports screen).
     */
    @JvmStatic
    fun dir(context: Context): File = File(context.dataDir, DIR)

    /** Append one launch breadcrumb line; a no-op on any failure. */
    @JvmStatic
    fun launchBreadcrumb(context: Context) {
        try {
            val root = dir(context)
            root.mkdirs()
            val now = System.currentTimeMillis()
            val line = "$now launch pid=${android.os.Process.myPid()} version=${versionName(context)}\n"
            FileOutputStream(File(root, LAUNCH_LOG), true).use { out ->
                out.write(line.toByteArray(Charsets.UTF_8))
                out.flush()
            }
            prune(root)
        } catch (_: Throwable) {
            // The breadcrumb must never hurt the start.
        }
    }

    /** Write an `android-<epoch>-<thread>.txt` report; never throws. */
    @JvmStatic
    fun androidCrashReport(context: Context, thread: Thread, error: Throwable) {
        try {
            val now = System.currentTimeMillis()
            val safeThread = thread.name.replace(Regex("[^A-Za-z0-9_.-]"), "_").take(48)
            val text = StringBuilder()
            text.append("kind: ").append(KIND_ANDROID).append('\n')
            appendHeader(text, context, now, thread.name)
            appendThrowable(text, error)
            writeText(context, "android-$now-$safeThread.txt", text.toString())
        } catch (_: Throwable) {
            // A broken capturer must not crash the app.
        }
    }

    /** Write a `kotlin-init-<epoch>.txt` report for a `MainActivity.onCreate` death. */
    @JvmStatic
    fun kotlinInitReport(context: Context, error: Throwable) {
        try {
            val now = System.currentTimeMillis()
            val text = StringBuilder()
            text.append("kind: ").append(KIND_KOTLIN_INIT).append('\n')
            appendHeader(text, context, now, Thread.currentThread().name)
            appendThrowable(text, error)
            writeText(context, "kotlin-init-$now.txt", text.toString())
        } catch (_: Throwable) {
            // A broken capturer must not crash the app.
        }
    }

    private fun appendHeader(text: StringBuilder, context: Context, now: Long, thread: String) {
        text.append("timestamp: ").append(now).append('\n')
        text.append("thread: ").append(thread).append('\n')
        text.append("version: ").append(versionName(context)).append('\n')
        text.append("device: ").append(Build.MODEL).append('\n')
        text.append("android: ").append(Build.VERSION.RELEASE).append('\n')
        text.append("sdk: ").append(Build.VERSION.SDK_INT).append('\n')
        try {
            text.append("abis: ").append(Build.SUPPORTED_ABIS.joinToString(",")).append('\n')
        } catch (_: Throwable) {
            text.append("abis: unknown\n")
        }
        text.append("page_size: ").append(pageSize()).append('\n')
    }

    private fun appendThrowable(text: StringBuilder, error: Throwable) {
        text.append("exception: ").append(error.javaClass.name).append('\n')
        text.append("message: ").append(error.message ?: "").append('\n')
        text.append("stack:\n")
        text.append(error.stackTraceToString())
        if (!text.endsWith("\n")) text.append('\n')
    }

    private fun pageSize(): String {
        return try {
            // Os.sysconf takes the OsConstants int (the Linux `_SC_PAGESIZE`),
            // not a String — this is the 16-KB page-size signal.
            Os.sysconf(OsConstants._SC_PAGESIZE).toString()
        } catch (_: Throwable) {
            "unknown"
        }
    }

    private fun versionName(context: Context): String {
        return try {
            val info = context.packageManager.getPackageInfo(context.packageName, 0)
            info.versionName ?: "unknown"
        } catch (_: Throwable) {
            "unknown"
        }
    }

    private fun writeText(context: Context, name: String, text: String) {
        val root = dir(context)
        root.mkdirs()
        File(root, name).writeBytes(text.toByteArray(Charsets.UTF_8))
        prune(root)
    }

    /**
     * Keep at most [MAX_FILES] files and [MAX_BYTES] bytes in `root`, deleting
     * the oldest (by modification time, then name) first. Best effort: a
     * failed delete never fails the writer.
     */
    private fun prune(root: File) {
        try {
            val files = root.listFiles() ?: return
            val regular = files.filter { it.isFile }
            val sorted = regular.sortedWith(
                compareBy<File> { it.lastModified() }.thenBy { it.name }
            )
            var total = sorted.sumOf { it.length() }
            var remaining = sorted.size
            for (file in sorted) {
                if (remaining <= MAX_FILES && total <= MAX_BYTES) break
                val length = file.length()
                if (file.delete()) {
                    remaining -= 1
                    total -= length
                }
            }
        } catch (_: Throwable) {
            // Best effort only.
        }
    }
}
