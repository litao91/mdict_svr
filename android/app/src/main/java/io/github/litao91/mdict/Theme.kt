package io.github.litao91.mdict

import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val daylight = lightColorScheme(
    primary = Color(0xFF0F65B4), onPrimary = Color.White,
    primaryContainer = Color(0xFFDFEFFF), onPrimaryContainer = Color(0xFF064B8C),
    secondary = Color(0xFF246762), secondaryContainer = Color(0xFFDDF2EF),
    onSecondaryContainer = Color(0xFF125651),
    background = Color(0xFFF4F7FB), onBackground = Color(0xFF172337),
    surface = Color.White, onSurface = Color(0xFF172337),
    surfaceVariant = Color(0xFFEBF0F7), onSurfaceVariant = Color(0xFF54657B),
    outline = Color(0xFF8895A8), outlineVariant = Color(0xFFDCE4EE),
    error = Color(0xFFAC3127)
)
private val night = darkColorScheme(
    primary = Color(0xFF92C7FF), onPrimary = Color(0xFF003461),
    primaryContainer = Color(0xFF193E62), onPrimaryContainer = Color(0xFFC2E0FF),
    secondary = Color(0xFF93D7CE), secondaryContainer = Color(0xFF183F3E),
    onSecondaryContainer = Color(0xFFADE7E0),
    background = Color(0xFF10151D), onBackground = Color(0xFFE7EFFB),
    surface = Color(0xFF1B2330), onSurface = Color(0xFFE7EFFB),
    surfaceVariant = Color(0xFF253043), onSurfaceVariant = Color(0xFFAFBFD4),
    outline = Color(0xFF8293A9), outlineVariant = Color(0xFF354257)
)

val tones: ColorScheme @Composable get() = MaterialTheme.colorScheme

@Composable
fun MDictTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (isSystemInDarkTheme()) night else daylight, content = content)
}

// A shared 24-unit stroke grid keeps the reader controls and the book mark consistent.
enum class Symbol(val path: String) {
    Book("M12 6Q8 3 2 4v15q6-1 10 2 4-3 10-2V4Q16 3 12 6v15M5 8l4 1m-4 3 4 1"),
    Search("M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6"),
    Stack("M2 7l10-5 10 5-10 5ZM2 12l10 5 10-5M2 17l10 5 10-5"),
    Saved("M5 5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16l-7-4.5L5 21Z"),
    Settings("M3 6h4m5 0h9M3 12h10m5 0h3M3 18h4m5 0h9M12 6a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0M18 12a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0M12 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0"),
    History("M3 10a9 9 0 1 1 2 8M3 4v6h6M12 7v5l3 2"),
    Back("M21 12H3m7-7-7 7 7 7"),
    Next("M3 12h18m-7-7 7 7-7 7"),
    FillSearch("M6 17V6h11M6 6l13 13"),
    Right("M9 6l6 6-6 6"),
    Left("M15 6l-6 6 6 6"),
    Down("M6 9l6 6 6-6"),
    Up("M6 15l6-6 6 6"),
    Close("M6 6l12 12M6 18 18 6"),
    Check("M4 12l5 5L20 6"),
    Sound("M3 9h4l5-4v14l-5-4H3ZM16 9q3 3 0 6M19 6q6 6 0 12"),
    Stop("M6 6h12v12H6Z"),
    More("M5 12a1 1 0 1 0 2 0 1 1 0 0 0-2 0M11 12a1 1 0 1 0 2 0 1 1 0 0 0-2 0M17 12a1 1 0 1 0 2 0 1 1 0 0 0-2 0"),
    Copy("M8 8h12v13H8ZM4 16H3V3h12v1"),
    Key("M21 8a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 12 3 21m5-5 3 3m-6 0 2 2"),
    Globe("M2 12h20M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 3q-8 9 0 18 8-9 0-18Z"),
    Eye("M2 12s3-7 10-7 10 7 10 7-3 7-10 7S2 12 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0"),
    EyeOff(Eye.path + "M3 3l18 18"),
    Info("M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 11v5M12 7.5v.2"),
    Expand("M4 10V4h6m4 0h6v6m0 4v6h-6m-4 0H4v-6"),
    Zoom("M3 12h18M12 3v18"),
    Minus("M3 12h18"),
    Exit("M10 4H4v16h6M9 12h12m-5-5 5 5-5 5"),
    Alert("M12 3 2 20h20ZM12 9v5m0 3v.1"),
    Retry("M3 4v6h6M3 10a9 9 0 1 1 2 8"),
}

@Composable
fun Glyph(
    symbol: Symbol,
    description: String? = null,
    size: Dp = 22.dp,
    color: Color = LocalContentColor.current,
    filled: Boolean = false,
) {
    val label = if (description == null) Modifier else Modifier.semantics {
        contentDescription = description
    }
    Spacer(Modifier.size(size).then(label).drawWithCache {
        // Older Android renderers can rasterize a path before scaling the canvas.
        // Cache the outline in device pixels so the strokes stay sharp at every size.
        val factor = this.size.minDimension / 24f
        val path = PathParser().parsePathString(symbol.path).toPath()
        path.transform(Matrix().apply { scale(factor, factor) })
        val stroke = Stroke(1.8f * factor, cap = StrokeCap.Round, join = StrokeJoin.Round)
        onDrawBehind {
            if (filled) drawPath(path, color)
            drawPath(path, color, style = stroke)
        }
    })
}

@Composable
fun Action(symbol: Symbol, label: String, selected: Boolean = false, action: () -> Unit) {
    IconButton(onClick = action) {
        Glyph(symbol, label, color = if (selected) tones.primary else tones.onSurface, filled = selected)
    }
}

@Composable
fun Logo(size: Dp) {
    Box(
        Modifier.size(size).background(Color(0xFF0F6CBD), RoundedCornerShape(size * .25f)),
        contentAlignment = Alignment.Center
    ) {
        Glyph(Symbol.Book, size = size * .72f, color = Color.White)
    }
}

@Composable
fun GroupTitle(title: String, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) {
    Row(modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, Modifier.weight(1f), fontSize = 15.sp, fontWeight = FontWeight.SemiBold,
            color = tones.onBackground, maxLines = 1, overflow = TextOverflow.Ellipsis)
        action?.invoke()
    }
}

@Composable
fun Loading(label: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 28.dp), horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically) {
        CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
        Spacer(Modifier.width(12.dp))
        Text(label, color = tones.onSurfaceVariant)
    }
}

@Composable
fun ReadingSize(value: Int, resize: (Int) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton({ resize(value - 2) }, enabled = value > 14) {
            Glyph(Symbol.Minus, "Smaller text", 17.dp)
        }
        Text(value.toString(), fontWeight = FontWeight.Medium, fontSize = 16.sp)
        IconButton({ resize(value + 2) }, enabled = value < 26) {
            Glyph(Symbol.Zoom, "Larger text", 17.dp)
        }
    }
}
