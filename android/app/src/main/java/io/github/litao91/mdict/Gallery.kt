package io.github.litao91.mdict

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

@Composable
fun Picture(
    item: Resource, word: String, model: ReaderModel, large: Boolean, modifier: Modifier,
    content: @Composable (ImageBitmap) -> Unit
) {
    var bitmap by remember(item, large) { mutableStateOf<ImageBitmap?>(null) }
    var failed by remember(item, large) { mutableStateOf(false) }
    var attempt by remember(item) { mutableIntStateOf(0) }
    LaunchedEffect(item, large, attempt) {
        failed = false
        bitmap = model.image(item, large)?.asImageBitmap()
        failed = bitmap == null
    }
    Box(modifier, contentAlignment = Alignment.Center) {
        val loaded = bitmap
        when {
            loaded != null -> content(loaded)
            failed -> TextButton(onClick = { attempt++ }) {
                Glyph(Symbol.Retry, "Retry illustration of $word", 18.dp)
                Spacer(Modifier.width(6.dp))
                Text("Retry image")
            }
            else -> CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp)
        }
    }
}

@Composable
fun Gallery(
    photos: List<Resource>, current: Resource, word: String, model: ReaderModel,
    select: (Resource) -> Unit, close: () -> Unit
) {
    val index = photos.indexOf(current)
    var scale by remember(current) { mutableFloatStateOf(1f) }
    var shift by remember(current) { mutableStateOf(Offset.Zero) }
    fun reset() {
        shift = Offset.Zero
        scale = 1f
    }
    Dialog(onDismissRequest = close, properties = DialogProperties(
        usePlatformDefaultWidth = false, decorFitsSystemWindows = false
    )) {
        Column(Modifier.fillMaxSize().background(Color(0xFF0D1623)).safeDrawingPadding()) {
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(word, color = Color.White, fontSize = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(current.dictionary, color = Color(0xFFB7CAE3), fontSize = 13.sp,
                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                IconButton(close) { Glyph(Symbol.Close, "Close illustration", color = Color.White) }
            }
            Picture(current, word, model, large = true,
                Modifier.weight(1f).fillMaxWidth().clipToBounds().background(Color.White)) { image ->
                Image(image, "Illustration of $word", Modifier.fillMaxSize()
                    .pointerInput(current) {
                        detectTapGestures(onDoubleTap = {
                            if (scale > 1f) reset() else scale = 2f
                        })
                    }
                    .pointerInput(current) {
                        detectTransformGestures { centroid, pan, zoom, _ ->
                            val old = scale
                            scale = (scale * zoom).coerceIn(1f, 5f)
                            val ratio = scale / old
                            val delta = centroid - Offset(size.width / 2f, size.height / 2f)
                            val next = shift * ratio + pan + delta * (1f - ratio)
                            val x = size.width * (scale - 1f) / 2f
                            val y = size.height * (scale - 1f) / 2f
                            shift = Offset(next.x.coerceIn(-x, x), next.y.coerceIn(-y, y))
                        }
                    }
                    .graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                        translationX = shift.x
                        translationY = shift.y
                    })
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center) {
                if (photos.size > 1) {
                    IconButton({ select(photos[(index + photos.size - 1) % photos.size]) }) {
                        Glyph(Symbol.Left, "Previous image", color = Color.White)
                    }
                    Text((index + 1).toString() + " / " + photos.size, color = Color.White)
                    IconButton({ select(photos[(index + 1) % photos.size]) }) {
                        Glyph(Symbol.Right, "Next image", color = Color.White)
                    }
                    Spacer(Modifier.weight(1f))
                }
                TextButton({ reset() }) { Text(if (scale == 1f) "Fit" else (scale * 100).toInt().toString() + "%", color = Color.White) }
                IconButton({ scale = (scale + .5f).coerceAtMost(5f) }) {
                    Glyph(Symbol.Zoom, "Zoom in", color = Color.White)
                }
            }
        }
    }
}
