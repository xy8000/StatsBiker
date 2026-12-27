package de.xy8000.statsbiker

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Build
import android.os.SystemClock
import android.util.Log
import androidx.core.content.ContextCompat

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
 * `resolveService` is not concurrency-safe on Android, so resolutions are
 * serialised through a queue: one in flight, the rest wait in `pending`.
 *
 * No permission is needed for NSD itself (`INTERNET` is declared);
 * `connectivityManager.activeNetwork` for the link-class word needs the normal
 * install-time `ACCESS_NETWORK_STATE` permission, which the manifest declares.
 */
object ClusterDiscovery {
    private const val LOG_TAG = "StatsBikerCluster"

    /** The DNS-SD service type both sides advertise and browse (plan §5.2). */
    private const val SERVICE_TYPE = "_statsbiker._tcp."

    /** An advert older than this without any resolve leaves the list (CLU-01). */
    private const val STALE_MS = 60_000L

    private class Peer(
        val id: String,
        val name: String,
        val platform: String,
        val proto: Int,
        val data: Int,
        val transport: String,
        val port: Int,
        val addresses: List<String>,
        var lastSeenMs: Long,
    )

    @Volatile
    private var context: Context? = null

    private var registrationListener: NsdManager.RegistrationListener? = null
    private var discoveryListener: NsdManager.DiscoveryListener? = null
    private val pending = ArrayDeque<NsdServiceInfo>()
    private var resolveInFlight = false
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
     * whether the platform accepted the registration; a refused call is
     * `false` and the Rust port answers `Unavailable` (never a phantom advert).
     */
    @JvmStatic
    @Synchronized
    fun startService(
        instanceName: String,
        port: Int,
        txtKeys: Array<String>,
        txtValues: Array<String>,
    ): Boolean {
        val ctx = context ?: return false
        val nsd = ctx.getSystemService(Context.NSD_SERVICE) as? NsdManager ?: return false
        stopService()
        val info = NsdServiceInfo()
        info.serviceName = instanceName
        info.serviceType = SERVICE_TYPE
        info.port = port
        for (index in txtKeys.indices) {
            val value = txtValues.getOrNull(index) ?: continue
            try {
                info.setAttribute(txtKeys[index], value)
            } catch (error: RuntimeException) {
                Log.w(LOG_TAG, "setAttribute(${txtKeys[index]}) failed: ${error.message}")
                return false
            }
        }
        val registration = object : NsdManager.RegistrationListener {
            override fun onServiceRegistered(serviceInfo: NsdServiceInfo) {
                Log.i(LOG_TAG, "registered ${serviceInfo.serviceName}")
            }

            override fun onRegistrationFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                Log.w(LOG_TAG, "registration failed for ${serviceInfo.serviceName}: $errorCode")
            }

            override fun onServiceUnregistered(serviceInfo: NsdServiceInfo) {}

            override fun onUnregistrationFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                Log.w(LOG_TAG, "unregistration failed for ${serviceInfo.serviceName}: $errorCode")
            }
        }
        registrationListener = registration
        try {
            nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, registration)
        } catch (error: RuntimeException) {
            Log.w(LOG_TAG, "registerService failed: ${error.message}")
            registrationListener = null
            return false
        }
        val discovery = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(regType: String) {}

            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                onFound(serviceInfo)
            }

            override fun onServiceLost(serviceInfo: NsdServiceInfo) {
                onLost(serviceInfo)
            }

            override fun onDiscoveryStopped(serviceType: String) {}

            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                Log.w(LOG_TAG, "discovery start failed: $errorCode")
            }

            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {
                Log.w(LOG_TAG, "discovery stop failed: $errorCode")
            }
        }
        discoveryListener = discovery
        try {
            nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, discovery)
        } catch (error: RuntimeException) {
            Log.w(LOG_TAG, "discoverServices failed: ${error.message}")
            discoveryListener = null
            return false
        }
        return true
    }

    /** Stop browsing, unregister the advert and clear the peer cache. */
    @JvmStatic
    @Synchronized
    fun stopService() {
        val ctx = context ?: return
        val nsd = ctx.getSystemService(Context.NSD_SERVICE) as? NsdManager ?: return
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
        pending.clear()
        resolveInFlight = false
        aliases.clear()
        peers.clear()
    }

    /**
     * The live peer list, one line per device:
     * `id \t name \t platform \t proto \t data \t port \t transport \t addr1,addr2`.
     * The Rust bridge parses the lines into `PeerAdvert`s; an empty answer
     * means no peer is discovered right now.
     */
    @JvmStatic
    @Synchronized
    fun peers(): String {
        val now = SystemClock.elapsedRealtime()
        val iterator = peers.values.iterator()
        while (iterator.hasNext()) {
            if (now - iterator.next().lastSeenMs > STALE_MS) {
                iterator.remove()
            }
        }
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
        return builder.toString()
    }

    @Synchronized
    private fun onFound(service: NsdServiceInfo) {
        val name = service.serviceName ?: return
        if (pending.any { it.serviceName == name }) {
            return
        }
        pending.addLast(service)
        pumpResolve()
    }

    @Synchronized
    private fun pumpResolve() {
        if (resolveInFlight) {
            return
        }
        val next = pending.removeFirstOrNull() ?: return
        val ctx = context ?: return
        val nsd = ctx.getSystemService(Context.NSD_SERVICE) as? NsdManager ?: return
        resolveInFlight = true
        val listener = object : NsdManager.ResolveListener {
            override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                Log.w(LOG_TAG, "resolve failed for ${serviceInfo.serviceName}: $errorCode")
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
        }
    }

    @Synchronized
    private fun resolveFinished() {
        resolveInFlight = false
        pumpResolve()
    }

    @Synchronized
    private fun onLost(service: NsdServiceInfo) {
        val name = service.serviceName ?: return
        pending.removeAll { it.serviceName == name }
        val id = aliases.remove(name) ?: return
        if (!aliases.containsValue(id)) {
            peers.remove(id)
        }
    }

    @Synchronized
    private fun store(info: NsdServiceInfo) {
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
        val host = info.host?.hostAddress ?: ""
        val addresses = if (host.isNotEmpty()) listOf(host) else emptyList()
        peers[id] = Peer(
            id = id,
            name = name,
            platform = platform,
            proto = proto,
            data = data,
            transport = transport,
            port = port,
            addresses = addresses,
            lastSeenMs = SystemClock.elapsedRealtime(),
        )
        val serviceName = info.serviceName
        if (serviceName != null) {
            aliases[serviceName] = id
        }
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
