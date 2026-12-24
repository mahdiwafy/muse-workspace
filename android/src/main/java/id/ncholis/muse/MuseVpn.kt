package id.ncholis.muse

import android.content.Context
import android.content.SharedPreferences
import android.net.*
import androidx.compose.runtime.*
import com.wireguard.android.backend.GoBackend
import com.wireguard.android.backend.Tunnel
import com.wireguard.android.backend.Tunnel.State
import com.wireguard.config.Config
import kotlinx.coroutines.*
import java.io.ByteArrayOutputStream
import java.io.InputStream

internal fun parseTunnel(input: InputStream, app: String): Config {
    val bytes = ByteArrayOutputStream()
    val buffer = ByteArray(4096)
    while (true) {
        val n = input.read(buffer)
        if (n < 0) break
        require(n > 0 && bytes.size() + n <= 65536)
        bytes.write(buffer, 0, n)
    }
    val source = bytes.toByteArray().decodeToString(throwOnInvalidSequence = true)
    val lines = source.lineSequence().map { it.substringBefore('#').trim() }
        .filter { it.isNotEmpty() }.toList()
    require(lines.count { it.equals("[Interface]", true) } == 1)
    require(lines.none { it.substringBefore('=').trim().lowercase() in
        setOf("includedapplications", "excludedapplications") })
    val scoped = lines.joinToString("\n") {
        if (it.equals("[Interface]", true)) "[Interface]\nIncludedApplications = $app" else it
    }
    val config = Config.parse(scoped.byteInputStream())
    val local = config.`interface`
    require(local.includedApplications == setOf(app) && local.excludedApplications.isEmpty())
    require(local.dnsServers.isNotEmpty() && local.addresses.isNotEmpty())
    val peer = config.peers.single()
    require(peer.endpoint.isPresent)
    // Semua keluarga alamat yang disetel harus punya rute penuh.
    val families = peer.allowedIps.filter { it.mask == 0 }.map { it.address.address.size }
    require(4 in families && local.addresses.all { it.address.address.size in families } &&
        local.dnsServers.all { it.address.size in families })
    return config
}

internal object MuseVpn : Tunnel {
    private lateinit var prefs: SharedPreferences
    private lateinit var cm: ConnectivityManager
    private lateinit var app: Context
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val backend by lazy { GoBackend(app) }
    private var monitor: Job? = null
    private var bound: Network? = null
    private var stopped = true
    private var required by mutableStateOf(false)
    var active by mutableStateOf(false)
        private set
    var busy by mutableStateOf(false)
        private set
    var message by mutableStateOf("")
        private set
    val blocked get() = busy || (required && !active)
    val label get() = when {
        busy -> "Memeriksa VPN…"
        active -> "VPN aktif"
        required -> "VPN terputus"
        else -> "Atur VPN"
    }

    fun init(context: Context, store: SharedPreferences) {
        if (::app.isInitialized) return
        app = context
        prefs = store
        required = prefs.getBoolean("vpn-required", false)
        cm = app.getSystemService(ConnectivityManager::class.java)
        cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                scope.launch { if (active && !allowed()) stop() }
            }
            override fun onLost(network: Network) {
                scope.launch { if (network == bound && active) stop() }
            }
        })
    }

    override fun getName() = "Muse"
    override fun onStateChange(newState: State) {
        if (newState == State.DOWN) scope.launch { if (active) stop() }
    }

    private fun vpn(): Network? = cm.activeNetwork?.takeIf {
        cm.getNetworkCapabilities(it)?.hasTransport(NetworkCapabilities.TRANSPORT_VPN) == true
    }

    fun allowed(): Boolean = !blocked && (!required || (bound != null && bound == vpn() &&
        cm.boundNetworkForProcess == bound))

    fun downloadNetwork(): Network? {
        check(allowed()) { "Sambungkan VPN untuk mengunduh." }
        return bound
    }

    fun start(config: Config) {
        if (busy || active) return
        required = true
        busy = true
        message = "Menunggu respons server WireGuard…"
        scope.launch {
            try {
                check(withContext(Dispatchers.IO) { prefs.edit().putBoolean("vpn-required", true).commit() })
                if (bound != null) {
                    check(cm.bindProcessToNetwork(null))
                    bound = null
                }
                val previous = vpn()
                stopped = false
                check(withContext(Dispatchers.IO) { backend.setState(this@MuseVpn, State.UP, config) } == State.UP)
                val network = withTimeout(10000) {
                    while (vpn()?.takeUnless { it == previous } == null) delay(150)
                    checkNotNull(vpn()).also { check(it != previous) }
                }
                check(cm.bindProcessToNetwork(network))
                bound = network
                val peer = config.peers.single().publicKey
                fun handshake() = backend.getStatistics(this@MuseVpn).peer(peer)?.latestHandshakeEpochMillis() ?: 0L
                withTimeout(20000) {
                    withContext(Dispatchers.IO) {
                        network.getAllByName("muse.ai")
                        while (handshake() <= 0) delay(300)
                    }
                }
                check(network == vpn() && backend.getState(this@MuseVpn) == State.UP)
                active = true
                busy = false
                message = "WireGuard tersambung khusus Muse Workspace."
                monitor = scope.launch {
                    while (active) {
                        delay(5000)
                        val last = runCatching { withContext(Dispatchers.IO) { handshake() } }.getOrDefault(0L)
                        if (!allowed() || last <= 0 || System.currentTimeMillis() - last > 180000) {
                            stop()
                            break
                        }
                    }
                }
            } catch (_: Exception) {
                stop()
            } catch (_: LinkageError) {
                stop()
            }
        }
    }

    fun stop() {
        busy = true
        active = false
        monitor?.cancel()
        scope.launch {
            val down = runCatching {
                withContext(Dispatchers.IO) { backend.setState(this@MuseVpn, State.DOWN, null) }
            }.getOrNull() == State.DOWN
            // Tetap terikat ke jaringan yang putus sampai pengguna memilih jalur baru.
            stopped = down
            message = if (down) "Akses Muse dijeda. Sambungkan ulang atau nonaktifkan kewajiban VPN."
                else "VPN gagal dihentikan. Tutup aplikasi dan periksa VPN di Android."
            busy = false
        }
    }

    fun disable() {
        if (busy || active || !stopped) return
        if (bound != null && !cm.bindProcessToNetwork(null)) return
        bound = null
        prefs.edit().putBoolean("vpn-required", false).apply()
        required = false
        message = ""
    }
}
