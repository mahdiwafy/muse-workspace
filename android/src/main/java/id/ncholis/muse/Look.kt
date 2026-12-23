package id.ncholis.muse

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*

/** Tema warna pilihan; kosong berarti warna bawaan terang atau gelap. */
internal var palette by mutableStateOf("")
internal var darkMode by mutableStateOf(true)

internal fun chooseTheme(prefs: SharedPreferences, name: String, dark: Boolean) {
    palette = name
    darkMode = dark
    prefs.edit().putString("palette", name).putBoolean("dark", dark).apply()
}

/** Oranye hanya untuk hal yang menunggu pemilik akun. */
internal val call = Color(0xFFFF9360)
internal val onCall = Color(0xFF351404)

/** Warna cangkang di luar lembar isi. */
internal fun shell(night: Boolean) = when (palette) {
    "nila" -> Color(0xFF12142A)
    "meja" -> Color(0xFF14213D)
    else -> if (night) Color(0xFF0A3B2E) else Color(0xFF0F4A3A)
}
internal val shellInk get() = if (palette.isEmpty()) Color(0xFFC0E2D4) else Color(0xFFC4CBE0)

internal fun themeColors(night: Boolean) = when {
    palette == "nila" -> darkColorScheme(
        primary = Color(0xFF5EE0B5), onPrimary = Color(0xFF14162B), secondary = Color(0xFF5EE0B5),
        primaryContainer = Color(0xFF2B4A5C), onPrimaryContainer = Color(0xFFF4F2FF),
        secondaryContainer = Color(0xFF2B4A5C), onSecondaryContainer = Color(0xFFF4F2FF),
        background = Color(0xFF20223F), onBackground = Color(0xFFF4F2FF),
        surface = Color(0xFF2A2D50), onSurface = Color(0xFFF4F2FF), onSurfaceVariant = Color(0xFFBDBCE0),
        surfaceVariant = Color(0xFF363A62), surfaceContainerLow = Color(0xFF2A2D50), surfaceContainer = Color(0xFF2A2D50),
        surfaceContainerHigh = Color(0xFF2A2D50), surfaceContainerHighest = Color(0xFF363A62),
        outline = Color(0xFF8583B0), outlineVariant = Color(0xFF454A7C), error = Color(0xFFFF9DAB))
    palette == "meja" -> lightColorScheme(
        primary = Color(0xFF14213D), onPrimary = Color.White, secondary = Color(0xFF14213D),
        primaryContainer = Color(0xFFFFE49C), onPrimaryContainer = Color(0xFF14213D),
        secondaryContainer = Color(0xFFFFE49C), onSecondaryContainer = Color(0xFF14213D),
        background = Color(0xFFEEF1F7), onBackground = Color(0xFF14213D),
        surface = Color.White, onSurface = Color(0xFF14213D), onSurfaceVariant = Color(0xFF4A5573),
        surfaceVariant = Color(0xFFE0E6F2), surfaceContainerLow = Color.White, surfaceContainer = Color.White,
        surfaceContainerHigh = Color.White, surfaceContainerHighest = Color(0xFFE0E6F2),
        outlineVariant = Color(0xFFD0D7E8), error = Color(0xFFB02A43))
    night -> darkColorScheme(
        primary = Color(0xFF86E3C4), onPrimary = Color(0xFF06281E), secondary = Color(0xFF86E3C4),
        primaryContainer = Color(0xFF204A3D), onPrimaryContainer = Color(0xFFEEF6F1),
        secondaryContainer = Color(0xFF204A3D), onSecondaryContainer = Color(0xFFEEF6F1),
        background = Color(0xFF13211C), onBackground = Color(0xFFEEF6F1),
        surface = Color(0xFF1B2C25), onSurface = Color(0xFFEEF6F1), onSurfaceVariant = Color(0xFFA2B9AE),
        surfaceVariant = Color(0xFF263B33), surfaceContainerLow = Color(0xFF1B2C25), surfaceContainer = Color(0xFF1B2C25),
        surfaceContainerHigh = Color(0xFF1B2C25), surfaceContainerHighest = Color(0xFF263B33),
        outline = Color(0xFF7D978B), outlineVariant = Color(0xFF30493F), error = Color(0xFFFF98A6))
    else -> lightColorScheme(
        primary = Color(0xFF0F6650), onPrimary = Color.White, secondary = Color(0xFF0F6650),
        primaryContainer = Color(0xFFCFEEDF), onPrimaryContainer = Color(0xFF14231D),
        secondaryContainer = Color(0xFFCFEEDF), onSecondaryContainer = Color(0xFF14231D),
        background = Color(0xFFF1F5F0), onBackground = Color(0xFF14231D),
        surface = Color.White, onSurface = Color(0xFF14231D), onSurfaceVariant = Color(0xFF54675D),
        surfaceVariant = Color(0xFFE4EBE4), surfaceContainerLow = Color.White, surfaceContainer = Color.White,
        surfaceContainerHigh = Color.White, surfaceContainerHighest = Color(0xFFE4EBE4),
        outlineVariant = Color(0xFFD5DFD6), error = Color(0xFFB3263F))
}

internal val lettering = Typography().run {
    copy(headlineSmall = headlineSmall.copy(fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.ExtraBold, letterSpacing = (-.7).sp),
        titleLarge = titleLarge.copy(fontSize = 25.sp, lineHeight = 31.sp, fontWeight = FontWeight.ExtraBold, letterSpacing = (-.6).sp),
        titleMedium = titleMedium.copy(fontSize = 17.sp, fontWeight = FontWeight.Bold, letterSpacing = (-.2).sp),
        titleSmall = titleSmall.copy(fontWeight = FontWeight.Bold))
}
internal val corners = Shapes(small = RoundedCornerShape(12.dp), medium = RoundedCornerShape(18.dp),
    large = RoundedCornerShape(22.dp), extraLarge = RoundedCornerShape(28.dp))

private val roomsLight = listOf(0xFFB9D5F3, 0xFFD4C5F1, 0xFFAEE2C5, 0xFFFFC7A0, 0xFFA8DFE2, 0xFFFADD83, 0xFFF8BFD0)
private val roomsDark = listOf(0xFF28496C, 0xFF46396D, 0xFF1D5B45, 0xFF76401F, 0xFF1B575D, 0xFF675013, 0xFF6D324A)

@Composable
internal fun night() = MaterialTheme.colorScheme.background.luminance() < .5f

/** Warna kamar menurut urutan akun, supaya kamar yang berdekatan tidak sewarna. */
@Composable
internal fun roomColor(id: String): Color {
    val prefs = LocalContext.current.getSharedPreferences("workspace", Context.MODE_PRIVATE)
    val order = remember(id) { prefs.getStringSet("ids", emptySet()).orEmpty().sortedBy { prefs.getString(it, "") }.indexOf(id) }
    val rooms = if (night()) roomsDark else roomsLight
    return Color(rooms[Math.floorMod(if (order >= 0) order else id.hashCode(), rooms.size)])
}

/** Wajah akun; cincin di sekelilingnya menunjukkan sisa kuota. */
@Composable
fun AccountAvatar(a: Account, unread: Boolean = false, size: Dp = 44.dp, around: Color = MaterialTheme.colorScheme.background) {
    val c = MaterialTheme.colorScheme
    val prefs = LocalContext.current.getSharedPreferences("workspace", Context.MODE_PRIVATE)
    val saved = avatars[a.id] ?: prefs.getString("avatar-${a.id}", null)
    val photo = remember(saved) { dataImage(saved) }
    var filled by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { filled = true }
    val left by animateFloatAsState(if (filled) (a.percent ?: 0) / 100f else 0f, tween(900, easing = EaseOutCubic), label = "Kuota")
    val ring = if ((a.percent ?: 100) <= 20) (if (night()) Color(0xFFFFB088) else Color(0xFFA02C05)) else c.onBackground
    val line = if (size > 60.dp) 4.dp else 3.dp
    Box(Modifier.size(size)) {
        Box(Modifier.fillMaxSize().drawBehind {
            val w = line.toPx()
            val area = Size(this.size.width - w, this.size.height - w)
            drawArc(ring.copy(alpha = .2f), 0f, 360f, false, Offset(w / 2, w / 2), area, style = Stroke(w))
            if (left > 0f) drawArc(ring, -90f, 360f * left, false, Offset(w / 2, w / 2), area, style = Stroke(w, cap = StrokeCap.Round))
        }.padding(line * 2).clip(CircleShape).background(roomColor(a.id)), contentAlignment = Alignment.Center) {
            if (photo != null) Image(photo, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            else Text(a.name.split(Regex("\\s+")).take(2).joinToString("") { it.take(1) }.uppercase(),
                color = c.onBackground, fontSize = (size.value * .3f).sp, fontWeight = FontWeight.ExtraBold)
        }
        if (a.percent != null) Box(Modifier.align(Alignment.BottomEnd).size(size * .24f)
            .background(around, CircleShape).padding(2.dp).background(Color(0xFF1F9D76), CircleShape))
        if (unread) Badge(Modifier.align(Alignment.TopEnd).semantics { contentDescription = "Balasan belum dibaca" },
            containerColor = call, contentColor = onCall)
    }
}

/** Naik-turun pelan untuk akun yang sedang bekerja atau punya balasan baru. */
@Composable
internal fun Modifier.bob(): Modifier {
    val y = rememberInfiniteTransition(label = "Kerja").animateFloat(0f, -5f,
        infiniteRepeatable(tween(750, easing = FastOutSlowInEasing), RepeatMode.Reverse), label = "Naik turun")
    return graphicsLayer { translationY = y.value.dp.toPx() }
}

/** Mengetuk pelan agar terlihat bahwa Muse menunggu jawaban. */
@Composable
internal fun Modifier.knock(): Modifier {
    val turn = rememberInfiniteTransition(label = "Menunggu").animateFloat(0f, 0f, infiniteRepeatable(keyframes {
        durationMillis = 2600
        0f at 1900
        -8f at 2050
        8f at 2220
        -8f at 2390
        0f at 2600
    }), label = "Ketuk")
    return graphicsLayer { rotationZ = turn.value }
}

@Composable
internal fun Dots(color: Color = MaterialTheme.colorScheme.primary) {
    val move = rememberInfiniteTransition(label = "Menulis")
    Row(Modifier.padding(vertical = 5.dp).semantics { contentDescription = "Sedang menulis" },
        horizontalArrangement = Arrangement.spacedBy(5.dp)) {
        repeat(3) { n ->
            val y = move.animateFloat(0f, 0f, infiniteRepeatable(keyframes {
                durationMillis = 1100
                0f at n * 150
                -5f at n * 150 + 250
                0f at n * 150 + 500
            }), label = "Titik $n")
            Box(Modifier.graphicsLayer { translationY = y.value.dp.toPx() }.size(8.dp).background(color, CircleShape))
        }
    }
}

/** Masuk berurutan satu kali saat layar dibuka. */
@Composable
internal fun Modifier.rise(index: Int): Modifier {
    // Baris yang digulir kembali ke layar tidak mengulang geraknya.
    var seen by rememberSaveable { mutableStateOf(false) }
    val shown = remember { Animatable(if (seen) 1f else 0f) }
    LaunchedEffect(Unit) {
        seen = true
        shown.animateTo(1f, tween(380, if (index < 7) index * 45 else 0, EaseOutQuint))
    }
    return graphicsLayer {
        alpha = shown.value
        translationY = (1f - shown.value) * 22.dp.toPx()
    }
}

/** Satu kelompok pengaturan. */
@Composable
internal fun Section(title: String, index: Int, content: @Composable ColumnScope.() -> Unit) {
    Surface(Modifier.rise(index).fillMaxWidth().padding(bottom = 12.dp), shape = corners.large) {
        Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            content()
        }
    }
}

@Composable
internal fun ThemePicker(prefs: SharedPreferences, night: Boolean) {
    val choices = listOf(
        listOf("Terang", 0xFF0F4A3A, 0xFFF1F5F0, 0xFF0F6650), listOf("Gelap", 0xFF0A3B2E, 0xFF13211C, 0xFF86E3C4),
        listOf("Nila", 0xFF12142A, 0xFF20223F, 0xFF5EE0B5), listOf("Meja", 0xFF14213D, 0xFFEEF1F7, 0xFFFFCB57))
    val c = MaterialTheme.colorScheme
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        choices.forEachIndexed { i, (label, side, sheet, dot) ->
            val picked = when (i) { 0 -> palette.isEmpty() && !night; 1 -> palette.isEmpty() && night; 2 -> palette == "nila"; else -> palette == "meja" }
            val edge by animateColorAsState(if (picked) c.primary else c.outlineVariant)
            Column(Modifier.weight(1f).clip(corners.medium).border(if (picked) 2.dp else 1.dp, edge, corners.medium)
                .selectableTheme(picked) { chooseTheme(prefs, listOf("", "", "nila", "meja")[i], i == 1 || i == 2) }
                .padding(6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Canvas(Modifier.fillMaxWidth().height(48.dp).clip(corners.small)) {
                    drawRect(Color(sheet as Long))
                    drawRect(Color(side as Long), size = Size(size.width * .28f, size.height))
                    drawCircle(Color(dot as Long), 9.dp.toPx(), Offset(size.width * .66f, size.height / 2))
                }
                Text(label as String, Modifier.padding(top = 6.dp), style = MaterialTheme.typography.labelMedium)
            }
        }
    }
}

private fun Modifier.selectableTheme(picked: Boolean, choose: () -> Unit) =
    semantics { selected = picked }.clickable(role = Role.RadioButton, onClick = choose)

/** Ikon garis yang sama dengan versi Windows. */
private fun line(path: String) = ImageVector.Builder(defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 24f, viewportHeight = 24f)
    .addPath(addPathNodes(path), stroke = SolidColor(Color.Black), strokeLineWidth = 1.8f,
        strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round).build()

internal val tabIcons by lazy {
    listOf(
        "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
        "M21 11.5c0 5-4 8.5-9 8.5a10 10 0 0 1-4-.8L3 21l1.5-5A8 8 0 0 1 3 11.5C3 6.8 7 3 12 3s9 3.8 9 8.5ZM8 10h8m-8 4h5",
        "M15 21v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2m10-14a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0Zm4-3a3.5 3.5 0 0 1 0 6.5M18 14a5 5 0 0 1 4 5v2",
        "M11 3c0 6-3 9-9 9 6 0 9 3 9 9 0-6 3-9 9-9-6 0-9-3-9-9Zm8-1v5m-2.5-2.5h5M20 17v4m-2-2h4",
        "M6 5H5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-1M8 2h8v5H8zm0 12 3 3 5-6",
        "M10 2h4l.6 2.5 2 .9 2.4-1.2 2.8 3-1.3 2.2.9 2.1 2 .5v3l-2.5.6-.8 1.7.9 2.2-2.7 2.2-2.4-1.3-1.9.7-.5 2h-3.7l-.6-2.4-2-.8-2.3 1.2-2.6-2.8L3.6 16l-.8-2L1 13.5V10l2.2-.6.9-2L3 5.3 6 3l2.2 1.4 1.4-.5ZM16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z").map(::line)
}
