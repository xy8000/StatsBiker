package de.xy8000.statsbiker

import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Build
import android.os.Looper
import android.util.Log
import androidx.core.content.ContextCompat
import java.net.InetAddress
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import java.util.concurrent.TimeUnit

/**
 * The Android side of the LAN-cluster discovery (Cluster-Sync-MVP, CLU-01,
 * PLT-20, plan §5.2): the platform `NsdManager` advertises this device as
 * `_statsbiker._tcp.` (SRV port = the cluster listener port, the six TXT
 * attributes `id`, `name`, `platform`, `proto`, `data`, `transport`) and
 * browses the same service type. It is the platform path the plan names — no
 * mDNS parser is carried in the product.
 *
 * The Rust discovery (`crates/sb-adapter-android/src/cluster.rs`) calls this
 * object over JNI (`startService`, `stopService`, `peers`, `transportWord`,
 * `deviceName`) and owns the parsing of the peer lines and the port contract.
 * `AndroidClusterDiscovery` is attached from `MainActivity.onCreate` with the
 * application context (`attach`) — the same hand-over as `Secrets` / `Radio`.
 *
 * Android reports a vanished service with `onServiceLost` and does not
 * re-deliver `onServiceFound` while a service is alive, so the peer map below
 * is the live list: `peers()` answers it on every call (a timer from the last
 * `onServiceFound` would expire live services; the platform owns the TTL).
 * Issue 514 removed the last such timer (`STALE_MS = 60_000` dropped every
 * live peer after a minute without a new found callback, the phone's mirror of
 * the desktop 3-s resolved-event age-out). `resolveService` is not
 * concurrency-safe on Android, so resolutions are serialised through a queue:
 * one in flight, the rest wait in `pending`.
 *
 * Issue 459 changed three things here:
 *
 * - **The registration is confirmed and the answer names the step.**
 *   `startService` answers a status line — `ok`, or
 *   `err:<step>:<code>:<detail>` with the step that failed (`permission`,
 *   `context`, `nsd`, `thread`, `setAttribute`, `registerService`,
 *   `discoverServices`), the `NsdManager.FAILURE_*` word or the exception
 *   class and its message. It awaits the platform's answer to the
 *   registration (`onServiceRegistered` / `onRegistrationFailed`) and to the
 *   browse start (`onDiscoveryStarted` / `onStartDiscoveryFailed`), so an
 *   error code the platform reports asynchronously reaches the caller instead
 *   of disappearing in logcat. The old boolean answer hid the step, lost
 *   every error code and made a browse failure after a successful
 *   registration read "NsdManager refused the service registration".
 * - **The local-network permission (Android 17 / API 37).** An app targeting
 *   API 37 may not register or browse with `NsdManager` — nor open or accept a
 *   LAN socket — without `ACCESS_LOCAL_NETWORK` (the `NEARBY_DEVICES` group;
 *   the Setup screen's Bluetooth row asks for it from API 37 on, see
 *   `crates/sb-adapter-android/src/probe.rs`). A missing grant answers step
 *   `permission` — a `SecurityException` thrown by `registerService` is the
 *   same fact one layer down.
 * - **The documented calls and fresh listeners.** `registerService` and
 *   `discoverServices` use the API 34+ Executor overloads
 *   (`ContextCompat.getMainExecutor`, the shape `resolveService` already
 *   had) wherever the compileSdk 37 stubs surface that shape — for
 *   `discoverServices` they no longer do (the stubs carry the
 *   `DiscoveryRequest` and `Network` overloads), so that one is looked up by
 *   name and falls back to the deprecated listener overload every API level
 *   has. Every listener is a fresh object per call —
 *   `NsdManager` refuses a listener that is still in use — and the callbacks
 *   never take the start/stop lock, so awaiting them cannot deadlock the main
 *   thread that runs them.
 *
 * No permission other than the local-network one above is needed for NSD
 * itself (`INTERNET` is declared); `connectivityManager.activeNetwork` for
 * the link-class word needs the normal install-time `ACCESS_NETWORK_STATE`
 * permission, which the manifest declares.
 */
object ClusterDiscovery {
    private const val LOG_TAG = "StatsBikerCluster"

    /** The DNS-SD service type both sides advertise and browse (plan §5.2). */
    private const val SERVICE_TYPE = "_statsbiker._tcp."

    /** The `startService` answer when the advert is registered and the browse runs. */
    private const val STATUS_OK = "ok"

    /**
     * Android 17 (API 37): `NsdManager` and every LAN socket are blocked for
     * an app targeting API 37 unless this runtime permission is granted (the
     * `NEARBY_DEVICES` group; developer.android.com local-network-permission).
     */
    private const val LOCAL_NETWORK_PERMISSION = "android.permission.ACCESS_LOCAL_NETWORK"
    private const val API_LOCAL_NETWORK = 37

    /** How long a start waits for one platform callback before answering a timeout. */
    private const val CONFIRM_TIMEOUT_MS = 5_000L

    /** Guards the listener fields and the start/stop sequence. */
    private val serviceLock = Any()

    /** Guards the peer map, the resolve queue and the service-name aliases. */
    private val peerLock = Any()

    private class Peer(
        val id: String,
        val name: String,
        val platform: String,
        val proto: Int,
        val data: Int,
        val transport: String,
        val port: Int,
        val addresses: List<String>,
    )

    /** One awaited platform answer: the latch plus an `NsdManager` failure code. */
    private class Answer {
        val latch = CountDownLatch(1)

        @Volatile
        var failureCode: Int? = null

        fun failed(code: Int) {
            failureCode = code
            latch.countDown()
        }
    }

    @Volatile
    private var context: Context? = null

    private var registrationListener: NsdManager.RegistrationListener? = null
    private var discoveryListener: NsdManager.DiscoveryListener? = null
    private val pending = ArrayDeque<NsdServiceInfo>()
    private var resolveInFlight = false
    private var resolvingName: String? = null
    private val found = HashMap<String, NsdServiceInfo>()
    private val peers = LinkedHashMap<String, Peer>()
    private val aliases = HashMap<String, String>()

    /** Called from `MainActivity.onCreate`: hands the app context to the bridge. */
    @JvmStatic
    fun attach(context: Context) {
        this.context = context.applicationContext
    }

    /** `Build.MODEL` — the initial device name of the cluster identity. */
    @JvmStatic
    fun deviceName(): String = Build.MODEL ?: "Android phone"

    /**
     * The link class of this device as the peer advert carries it
     * (`wired` | `wifi` | `unknown`): `ConnectivityManager`'s active network,
     * never a guess — an unreadable answer is `unknown` (CLU-01).
     */
    @JvmStatic
    fun transportWord(): String {
        val ctx = context ?: return "unknown"
        val manager = ctx.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return "unknown"
        val capabilities = manager.getNetworkCapabilities(manager.activeNetwork) ?: return "unknown"
        return when {
            capabilities.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> "wired"
            capabilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"
            else -> "unknown"
        }
    }

    /**
     * Register the advert and start browsing the same service type: the
     * instance name is `sb-<short id>`, the SRV port the cluster listener
     * port, `txtKeys`/`txtValues` the six TXT attributes in pairs. Answers
     * `ok`, or `err:<step>:<code>:<detail>` naming the step that failed and
     * the platform's error word/code or exception (issue 459) — never a bare
     * `false`. Every `err` is the Rust port's `Unavailable` with that text: a
     * browse that fails after the registration unregisters the advert again,
     * so a failed start never leaves a phantom advert on the wire.
     */
    @JvmStatic
    fun startService(
        instanceName: String,
        port: Int,
        txtKeys: Array<String>,
        txtValues: Array<String>,
    ): String = synchronized(serviceLock) {
        startLocked(instanceName, port, txtKeys, txtValues)
    }

    /** The body of [startService] under `serviceLock`. */
    private fun startLocked(
        instanceName: String,
        port: Int,
        txtKeys: Array<String>,
        txtValues: Array<String>,
    ): String {
        val ctx = context ?: return "err:context:missing:no application context attached"
        val nsd = ctx.getSystemService(Context.NSD_SERVICE) as? NsdManager
            ?: return "err:nsd:missing:the platform offers no NsdManager"
        stopLocked(nsd)
        if (!localNetworkGranted(ctx)) {
            Log.w(LOG_TAG, "startService: $LOCAL_NETWORK_PERMISSION is not granted")
            return "err:permission:denied:$LOCAL_NETWORK_PERMISSION is not granted"
        }
        if (Looper.myLooper() == Looper.getMainLooper()) {
            // The platform answers on the main executor; awaiting on the main
            // thread could never return. The shell calls from its cluster lane.
            Log.w(LOG_TAG, "startService called on the main thread")
            return "err:thread:main:startService must not run on the main thread"
        }
        val info = NsdServiceInfo()
        info.serviceName = instanceName
        info.serviceType = SERVICE_TYPE
        info.port = port
        for (index in txtKeys.indices) {
            val value = txtValues.getOrNull(index) ?: continue
            try {
                info.setAttribute(txtKeys[index], value)
            } catch (error: RuntimeException) {
                Log.w(LOG_TAG, "setAttribute(${txtKeys[index]}) failed: ${failure(error)}")
                return "err:setAttribute:${failure(error)}"
            }
        }
        val registration = Answer()
        val registrationCallback = object : NsdManager.RegistrationListener {
            override fun onServiceRegistered(serviceInfo: NsdServiceInfo) {
                Log.i(LOG_TAG, "registered ${serviceInfo.serviceName}")
                registration.latch.countDown()
            }

            override fun onRegistrationFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                Log.w(
                    LOG_TAG,
                    "registration failed for ${serviceInfo.serviceName}: " +
                        "${nsdErrorWord(errorCode)} ($errorCode)",
                )
                registration.failed(errorCode)
            }

            override fun onServiceUnregistered(serviceInfo: NsdServiceInfo) {
                // Intentionally empty: a successful unregistration needs no
                // action here. stopLocked() already drops the listener and the
                // registration answer is settled by onServiceRegistered /
                // onRegistrationFailed, so there is nothing left to observe.
            }

            override fun onUnregistrationFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                Log.w(
                    LOG_TAG,
                    "unregistration failed for ${serviceInfo.serviceName}: " +
                        "${nsdErrorWord(errorCode)} ($errorCode)",
                )
            }
        }
        registrationListener = registrationCallback
        try {
            register(nsd, ctx, info, registrationCallback)
        } catch (error: RuntimeException) {
            Log.w(LOG_TAG, "registerService failed: ${failure(error)}")
            registrationListener = null
            return "err:registerService:${failure(error)}"
        }
        if (!await(registration)) {
            Log.w(LOG_TAG, "no registration answer within $CONFIRM_TIMEOUT_MS ms")
            stopLocked(nsd)
            return "err:registerService:timeout:no answer within $CONFIRM_TIMEOUT_MS ms"
        }
        registration.failureCode?.let { code ->
            registrationListener = null
            return "err:registerService:${nsdErrorWord(code)}:onRegistrationFailed code $code"
        }
        val browsing = Answer()
        val discoveryCallback = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(regType: String) {
                browsing.latch.countDown()
            }

            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                onFound(serviceInfo)
            }

            override fun onServiceLost(serviceInfo: NsdServiceInfo) {
                onLost(serviceInfo)
            }

            override fun onDiscoveryStopped(serviceType: String) {
                // Intentionally empty: stopping discovery is the expected end of
                // a scan this class asked to stop, so there is nothing to log
                // or fail. The browsing answer is settled by onDiscoveryStarted /
                // onStartDiscoveryFailed, and a late stop has no caller waiting.
            }

            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                Log.w(
                    LOG_TAG,
                    "discovery start failed: ${nsdErrorWord(errorCode)} ($errorCode)",
                )
                browsing.failed(errorCode)
            }

            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {
                Log.w(
                    LOG_TAG,
                    "discovery stop failed: ${nsdErrorWord(errorCode)} ($errorCode)",
                )
            }
        }
        discoveryListener = discoveryCallback
        try {
            discover(nsd, ctx, discoveryCallback)
        } catch (error: RuntimeException) {
            Log.w(LOG_TAG, "discoverServices failed: ${failure(error)}")
            // The advert is on the wire; a port that cannot browse must not
            // leave it there (never a phantom advert).
            stopLocked(nsd)
            return "err:discoverServices:${failure(error)}"
        }
        if (!await(browsing)) {
            Log.w(LOG_TAG, "no discovery start answer within $CONFIRM_TIMEOUT_MS ms")
            stopLocked(nsd)
            return "err:discoverServices:timeout:no answer within $CONFIRM_TIMEOUT_MS ms"
        }
        browsing.failureCode?.let { code ->
            stopLocked(nsd)
            return "err:discoverServices:${nsdErrorWord(code)}:onStartDiscoveryFailed code $code"
        }
        return STATUS_OK
    }

    /** Stop browsing, unregister the advert and clear the peer cache. */
    @JvmStatic
    fun stopService() {
        synchronized(serviceLock) {
            val ctx = context ?: return
            val nsd = ctx.getSystemService(Context.NSD_SERVICE) as? NsdManager ?: return
            stopLocked(nsd)
        }
    }

    /** The body of [stopService] under `serviceLock`. */
    private fun stopLocked(nsd: NsdManager) {
        discoveryListener?.let { listener ->
            try {
                nsd.stopServiceDiscovery(listener)
            } catch (error: RuntimeException) {
                Log.w(LOG_TAG, "stopServiceDiscovery failed: ${error.message}")
            }
        }
        discoveryListener = null
        registrationListener?.let { listener ->
            try {
                nsd.unregisterService(listener)
            } catch (error: RuntimeException) {
                Log.w(LOG_TAG, "unregisterService failed: ${error.message}")
            }
        }
        registrationListener = null
        synchronized(peerLock) {
            pending.clear()
            resolveInFlight = false
            resolvingName = null
            found.clear()
            aliases.clear()
            peers.clear()
        }
    }

    /**
     * Android 17 (API 37) blocks local network access for an app targeting API
     * 37 unless `ACCESS_LOCAL_NETWORK` is granted. Below API 37 the permission
     * does not exist and NSD needs none.
     */
    private fun localNetworkGranted(ctx: Context): Boolean {
        if (Build.VERSION.SDK_INT < API_LOCAL_NETWORK) {
            return true
        }
        return ContextCompat.checkSelfPermission(ctx, LOCAL_NETWORK_PERMISSION) ==
            PackageManager.PERMISSION_GRANTED
    }

    /**
     * `NsdManager.registerService` on the Executor overload from API 34 on
     * (`ContextCompat.getMainExecutor` — the documented form that replaced the
     * listener-only overload); below API 34 that overload is the only one the
     * runtime has.
     */
    @Suppress("DEPRECATION")
    private fun register(
        nsd: NsdManager,
        ctx: Context,
        info: NsdServiceInfo,
        listener: NsdManager.RegistrationListener,
    ) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            nsd.registerService(
                info,
                NsdManager.PROTOCOL_DNS_SD,
                ContextCompat.getMainExecutor(ctx),
                listener,
            )
        } else {
            nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, listener)
        }
    }

    /**
     * `NsdManager.discoverServices`. From API 34 on the Executor overload
     * `discoverServices(String, int, Executor, DiscoveryListener)` is the
     * documented form — but the compileSdk 37 stubs no longer surface that
     * shape (they carry the `DiscoveryRequest` and `Network` overloads
     * instead), so it is looked up by name like [resolveLegacy]. Every API
     * level, API 37 included, still has the deprecated
     * `discoverServices(String, int, DiscoveryListener)` overload, which is
     * the fallback; its callbacks arrive on the platform's own handler thread
     * (the latches and locks of this object do not care which thread answers).
     */
    private fun discover(nsd: NsdManager, ctx: Context, listener: NsdManager.DiscoveryListener) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            val executor = ContextCompat.getMainExecutor(ctx)
            try {
                val method = NsdManager::class.java.getMethod(
                    "discoverServices",
                    String::class.java,
                    Int::class.javaPrimitiveType!!,
                    Executor::class.java,
                    NsdManager.DiscoveryListener::class.java,
                )
                method.invoke(nsd, SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, executor, listener)
                return
            } catch (error: ReflectiveOperationException) {
                Log.w(LOG_TAG, "discoverServices executor overload unavailable: ${error.message}")
            }
        }
        discoverLegacy(nsd, listener)
    }

    /** `discoverServices(String, int, DiscoveryListener)` — the overload of every API level. */
    @Suppress("DEPRECATION")
    private fun discoverLegacy(nsd: NsdManager, listener: NsdManager.DiscoveryListener) {
        nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
    }

    /** Wait for one platform callback on the calling (bridge) thread; `true` when it arrived. */
    private fun await(answer: Answer): Boolean {
        return try {
            answer.latch.await(CONFIRM_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        } catch (error: InterruptedException) {
            Thread.currentThread().interrupt()
            false
        }
    }

    /** The `NsdManager.FAILURE_*` word of one error code (the code part of the status line). */
    private fun nsdErrorWord(code: Int): String = when (code) {
        NsdManager.FAILURE_INTERNAL_ERROR -> "FAILURE_INTERNAL_ERROR"
        NsdManager.FAILURE_ALREADY_ACTIVE -> "FAILURE_ALREADY_ACTIVE"
        NsdManager.FAILURE_MAX_LIMIT -> "FAILURE_MAX_LIMIT"
        else -> "FAILURE_UNKNOWN"
    }

    /** `<exception class>:<message>` — the code and detail part of the status line. */
    private fun failure(error: RuntimeException): String =
        "${error.javaClass.simpleName}:${error.message ?: "no message"}"

    /**
     * The live peer list, one line per device:
     * `id \t name \t platform \t proto \t data \t port \t transport \t addr1,addr2`.
     * The Rust bridge parses the lines into `PeerAdvert`s; an empty answer
     * means no peer is discovered right now.
     */
    @JvmStatic
    fun peers(): String = synchronized(peerLock) {
        val builder = StringBuilder()
        for (peer in peers.values) {
            builder.append(peer.id).append('\t')
                .append(peer.name).append('\t')
                .append(peer.platform).append('\t')
                .append(peer.proto).append('\t')
                .append(peer.data).append('\t')
                .append(peer.port).append('\t')
                .append(peer.transport).append('\t')
                .append(peer.addresses.joinToString(",")).append('\n')
        }
        builder.toString()
    }

    /**
     * Re-resolve every discovered service so a changed address list replaces
     * the snapshot taken at `onServiceFound` (issue 780). The Rust adapter
     * calls this on its 2 s TTL while the cluster poll runs. One resolve is in
     * flight at a time (`resolveService` refuses an overlapping call): entries
     * not already queued and not the one being resolved are appended to the
     * queue, then `pumpResolve` drains it.
     */
    @JvmStatic
    fun refresh() {
        synchronized(peerLock) {
            for ((name, service) in found) {
                if (resolveInFlight && resolvingName == name) {
                    continue
                }
                if (pending.any { it.serviceName == name }) {
                    continue
                }
                pending.addLast(service)
            }
            pumpResolve()
        }
    }

    private fun onFound(service: NsdServiceInfo) {
        synchronized(peerLock) {
            val name = service.serviceName ?: return
            found[name] = service
            if (pending.any { it.serviceName == name }) {
                return
            }
            pending.addLast(service)
            pumpResolve()
        }
    }

    private fun pumpResolve() {
        synchronized(peerLock) {
            if (resolveInFlight) {
                return
            }
            val next = pending.removeFirstOrNull() ?: return
            val ctx = context ?: return
            val nsd = ctx.getSystemService(Context.NSD_SERVICE) as? NsdManager ?: return
            resolveInFlight = true
            resolvingName = next.serviceName
            val listener = object : NsdManager.ResolveListener {
                override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                    Log.w(
                        LOG_TAG,
                        "resolve failed for ${serviceInfo.serviceName}: " +
                            "${nsdErrorWord(errorCode)} ($errorCode)",
                    )
                    resolveFinished()
                }

                override fun onServiceResolved(serviceInfo: NsdServiceInfo) {
                    store(serviceInfo)
                    resolveFinished()
                }
            }
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    // API 34+: the Executor overload is the current one; the
                    // deprecated (serviceInfo, listener) form is gone from the
                    // compileSdk 37 stubs.
                    nsd.resolveService(next, ContextCompat.getMainExecutor(ctx), listener)
                } else {
                    resolveLegacy(nsd, next, listener)
                }
            } catch (error: RuntimeException) {
                Log.w(LOG_TAG, "resolveService failed: ${error.message}")
                resolveInFlight = false
                resolvingName = null
            }
        }
    }

    /**
     * `NsdManager.resolveService(NsdServiceInfo, ResolveListener)` below API
     * 34: the method exists on every device from API 16 on, but the compileSdk
     * 37 stubs no longer surface it, so it is looked up by name here. A lookup
     * that fails ends the resolve like a refused call.
     */
    private fun resolveLegacy(
        nsd: NsdManager,
        info: NsdServiceInfo,
        listener: NsdManager.ResolveListener,
    ) {
        try {
            val method = NsdManager::class.java.getMethod(
                "resolveService",
                NsdServiceInfo::class.java,
                NsdManager.ResolveListener::class.java,
            )
            method.invoke(nsd, info, listener)
        } catch (error: ReflectiveOperationException) {
            Log.w(LOG_TAG, "resolveService unavailable: ${error.message}")
            resolveInFlight = false
            resolvingName = null
        }
    }

    private fun resolveFinished() {
        synchronized(peerLock) {
            resolveInFlight = false
            resolvingName = null
            pumpResolve()
        }
    }

    private fun onLost(service: NsdServiceInfo) {
        synchronized(peerLock) {
            val name = service.serviceName ?: return
            pending.removeAll { it.serviceName == name }
            found.remove(name)
            val id = aliases.remove(name) ?: return
            if (!aliases.containsValue(id)) {
                peers.remove(id)
            }
        }
    }

    private fun store(info: NsdServiceInfo) {
        synchronized(peerLock) {
            val attributes = HashMap<String, String>()
            info.attributes?.forEach { (key, value) ->
                attributes[key.lowercase()] = String(value, Charsets.UTF_8)
            }
            val id = attributes["id"]?.trim()?.takeIf { it.isNotEmpty() } ?: return
            val platform = attributes["platform"]?.trim()?.takeIf { it.isNotEmpty() } ?: return
            val proto = attributes["proto"]?.trim()?.toIntOrNull() ?: return
            val data = attributes["data"]?.trim()?.toIntOrNull() ?: return
            val transport = attributes["transport"]?.trim()?.takeIf { it.isNotEmpty() } ?: "unknown"
            val name = sanitize(attributes["name"] ?: "device ${id.takeLast(4)}")
            val port = info.port
            if (port <= 0) {
                return
            }
            val addresses = resolvedAddresses(info)
            val previous = peers[id]?.addresses
            // A failed/empty re-resolve must not blank a peer that was
            // resolvable a second ago (issue 780).
            val kept = if (addresses.isEmpty() && previous != null) previous else addresses
            if (kept != previous) {
                Log.i(
                    LOG_TAG,
                    "resolved ${info.serviceName}: ${kept.joinToString(",")}"
                )
            }
            peers[id] = Peer(
                id = id,
                name = name,
                platform = platform,
                proto = proto,
                data = data,
                transport = transport,
                port = port,
                addresses = kept,
            )
            val serviceName = info.serviceName
            if (serviceName != null) {
                aliases[serviceName] = id
            }
        }
    }

    /**
     * Every address Android resolved for the service (issue 729): the
     * deprecated `getHost()` keeps only the first record, which can be a
     * virtual interface or a scoped link-local IPv6 while the host listens on
     * IPv4 `0.0.0.0`. `getHostAddresses()` (API 34+) returns the full list;
     * scope suffixes are stripped (no `IpAddr` literal for the dialer) and
     * IPv4 comes first.
     */
    @Suppress("DEPRECATION")
    private fun resolvedAddresses(info: NsdServiceInfo): List<String> {
        val raw: List<InetAddress> =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                info.hostAddresses
            } else {
                listOfNotNull(info.host)
            }
        return raw.mapNotNull { it.hostAddress }
            .map { it.substringBefore('%') }
            .filter { it.isNotEmpty() }
            .distinct()
            .sortedBy { if (it.contains(':')) 1 else 0 }
    }

    /** The TXT name rule of plan §5.2: printable ASCII, at most 40 bytes. */
    private fun sanitize(name: String): String {
        val clean = name.map { ch ->
            if (ch.code < 0x20 || ch.code > 0x7e) '_' else ch
        }.joinToString("")
        val cut = clean.take(40).trim()
        return if (cut.isEmpty()) "StatsBiker" else cut
    }
}
