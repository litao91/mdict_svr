package io.github.litao91.mdict

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun DefinitionScreen(state: ReaderState, model: ReaderModel) {
    val term = state.term ?: return
    val clipboard = LocalClipboardManager.current
    var options by remember { mutableStateOf(false) }
    val photos = remember(state.sections) { state.sections.flatMap { it.images } }
    var photo by remember(term) { mutableStateOf<Resource?>(null) }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Action(Symbol.Back, "Back", action = model::back)
            if (state.canGoForward) Action(Symbol.Next, "Forward", action = model::forward)
            Box(Modifier.weight(1f)) { SourcePicker(state, model::selectDictionary, model::customizeAll) }
            Action(Symbol.Search, "Search") { model.navigate(Page.Search, focusSearch = true) }
            Box {
                Action(Symbol.More, "Reading options") { options = true }
                DropdownMenu(expanded = options, onDismissRequest = { options = false },
                    containerColor = tones.surface, shape = RoundedCornerShape(16.dp)) {
                    Row(Modifier.padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("Text size", fontSize = 15.sp)
                        Spacer(Modifier.width(12.dp))
                        ReadingSize(state.textSize, model::resize)
                    }
                    HorizontalDivider(color = tones.outlineVariant)
                    DropdownMenuItem(
                        text = { Text("Copy definition") },
                        leadingIcon = { Glyph(Symbol.Copy) },
                        enabled = state.sections.any { it.runs.isNotEmpty() },
                        onClick = {
                            options = false
                            clipboard.setText(AnnotatedString(plainDefinition(term, state.sections)))
                        }
                    )
                }
            }
        }
        // Keep the active word and bookmark in view while only the cards scroll.
        val compact = LocalConfiguration.current.screenHeightDp < 500
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 16.dp, bottom = if (compact) 6.dp else 14.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(term.word, Modifier.semantics { heading() },
                    fontFamily = FontFamily.Serif, fontWeight = FontWeight.Bold,
                    fontSize = if (compact) 26.sp else 38.sp,
                    lineHeight = if (compact) 32.sp else 46.sp, letterSpacing = (-.6).sp,
                    maxLines = if (compact) 1 else 2, overflow = TextOverflow.Ellipsis)
                if (!compact && state.sections.size > 1) {
                    Text(state.sections.size.toString() + " dictionaries",
                        color = tones.onSurfaceVariant, fontSize = 14.sp)
                }
            }
            Spacer(Modifier.width(8.dp))
            val saved = term in state.saved
            IconButton(
                onClick = { model.toggleSaved(term) },
                colors = IconButtonDefaults.iconButtonColors(
                    containerColor = if (saved) tones.primaryContainer else tones.surface,
                    contentColor = tones.primary
                )
            ) {
                Glyph(Symbol.Saved, if (saved) "Remove saved word" else "Save word", filled = saved)
            }
        }
        key(term, state.choices) {
            LazyColumn(
                modifier = Modifier.fillMaxWidth().weight(1f),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 28.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                if (state.lookingUp) item { Loading("Looking up the word…") }
                state.lookupError?.let { message ->
                    item {
                        Surface(shape = RoundedCornerShape(18.dp)) {
                            Column(Modifier.fillMaxWidth().padding(22.dp)) {
                                Text(message, color = tones.onSurfaceVariant)
                                Spacer(Modifier.height(16.dp))
                                if (state.missing && term.dictionary.isNotEmpty()) {
                                    Button({ model.selectDictionary("") }) {
                                        Text(if (state.choices.all { it.enabled }) "Look up in all dictionaries" else "Look up in All")
                                    }
                                } else if (state.missing) {
                                    Button({ model.navigate(Page.Search) }) { Text("Back to search") }
                                } else {
                                    Button({ model.open(term) }) { Text("Retry") }
                                }
                            }
                        }
                    }
                }
                itemsIndexed(state.sections) { _, section ->
                    DefinitionCard(section, state, model, { photo = it }) { word ->
                        if (word != term.word) model.open(Term(word, term.dictionary))
                    }
                }
            }
        }
    }
    photo?.let { current ->
        if (current in photos) {
            Gallery(photos, current, term.word, model, { photo = it }, { photo = null })
        }
    }
}

@Composable
private fun DefinitionCard(
    section: Section, state: ReaderState, model: ReaderModel,
    view: (Resource) -> Unit, follow: (String) -> Unit
) {
    var expanded by remember(section) { mutableStateOf(true) }
    val multiple = state.sections.size > 1
    Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(20.dp), color = tones.surface) {
        Column {
            val toggle = if (multiple) Modifier.clickable(
                onClickLabel = if (expanded) "Collapse definition" else "Expand definition"
            ) { expanded = !expanded } else Modifier
            Row(Modifier.fillMaxWidth().then(toggle).padding(horizontal = 18.dp, vertical = 16.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Glyph(Symbol.Book, color = tones.primary, size = 19.dp)
                Spacer(Modifier.width(9.dp))
                Text(section.name, Modifier.weight(1f), fontSize = 15.sp, lineHeight = 21.sp,
                    color = tones.primary, fontWeight = FontWeight.SemiBold)
                if (multiple) Glyph(if (expanded) Symbol.Up else Symbol.Down, size = 18.dp, color = tones.onSurfaceVariant)
            }
            if (expanded) {
                Column(Modifier.padding(start = 18.dp, end = 18.dp, bottom = 20.dp),
                    verticalArrangement = Arrangement.spacedBy(13.dp)) {
                    if (section.pronunciation.isNotBlank() || section.part.isNotBlank()) {
                        Pronunciation(section)
                    }
                    if (section.audio.isNotEmpty()) Recordings(section, state, model::listen)
                    if (section.images.isNotEmpty()) {
                        val word = state.term?.word.orEmpty()
                        if (section.images.size == 1) {
                            Thumbnail(section.images.first(), word, model, view,
                                Modifier.fillMaxWidth().height(162.dp))
                        } else {
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                itemsIndexed(section.images) { _, image ->
                                    Thumbnail(image, word, model, view, Modifier.size(148.dp, 124.dp))
                                }
                            }
                        }
                    }
                    if (section.runs.isNotEmpty()) DefinitionText(section.runs, state.textSize, follow)
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Pronunciation(section: Section) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (section.pronunciation.isNotBlank()) {
            Text("/" + section.pronunciation.trim('/') + "/", color = tones.onSurfaceVariant,
                fontSize = 18.sp, lineHeight = 26.sp)
        }
        if (section.part.isNotBlank()) {
            Text(section.part,
                Modifier.background(tones.secondaryContainer, RoundedCornerShape(8.dp))
                    .padding(horizontal = 9.dp, vertical = 3.dp),
                fontSize = 14.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium,
                color = tones.onSecondaryContainer)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Recordings(section: Section, state: ReaderState, play: (Resource) -> Unit) {
    var showAll by remember(section) { mutableStateOf(false) }
    val names = remember(section) { recordingLabels(section.audio) }
    val extra = section.audio.size - 2
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val clips = if (showAll) section.audio else section.audio.take(2)
        clips.forEachIndexed { i, item ->
            val active = item == state.audio
            Surface(onClick = { play(item) }, shape = RoundedCornerShape(13.dp),
                color = if (active) tones.primary else tones.primaryContainer,
                contentColor = if (active) tones.onPrimary else tones.onPrimaryContainer) {
                Row(Modifier.heightIn(min = 42.dp).padding(horizontal = 14.dp, vertical = 5.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    if (active && state.preparingAudio) {
                        CircularProgressIndicator(Modifier.size(18.dp), color = tones.onPrimary, strokeWidth = 2.dp)
                    } else {
                        Glyph(if (active) Symbol.Stop else Symbol.Sound,
                            if (active) "Stop pronunciation" else "Play pronunciation", 19.dp, filled = active)
                    }
                    Spacer(Modifier.width(7.dp))
                    Text(names[i], fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
        if (extra > 0) {
            TextButton({ showAll = !showAll }) { Text(if (showAll) "Fewer" else "+$extra more") }
        }
    }
}

@Composable
private fun DefinitionText(runs: List<Run>, font: Int, follow: (String) -> Unit) {
    val blue = tones.primary
    val formatted = remember(runs, blue) {
        buildAnnotatedString {
            runs.forEach { run ->
                if (run.link != null) pushStringAnnotation("word", run.link)
                withStyle(SpanStyle(
                    color = if (run.link != null) blue else androidx.compose.ui.graphics.Color.Unspecified,
                    fontWeight = if (run.bold) FontWeight.Bold else null,
                    fontStyle = if (run.italic) FontStyle.Italic else null,
                    textDecoration = if (run.link != null) TextDecoration.Underline else null
                )) { append(run.text) }
                if (run.link != null) pop()
            }
        }
    }
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    val onWord by rememberUpdatedState(follow)
    Text(
        formatted, fontSize = font.sp, lineHeight = (font * 1.52f).sp,
        color = tones.onSurface, onTextLayout = { layout = it },
        modifier = Modifier.fillMaxWidth().pointerInput(formatted) {
            detectTapGestures { position ->
                val result = layout ?: return@detectTapGestures
                val nearest = result.getOffsetForPosition(position)
                // Android's caret can fall just to the right of the tapped character.
                val offset = listOf(nearest, nearest - 1).firstOrNull {
                    it in formatted.indices && result.getBoundingBox(it).contains(position)
                } ?: return@detectTapGestures
                val link = formatted.getStringAnnotations("word", offset, offset + 1).firstOrNull()?.item
                (link ?: wordAt(formatted.text, offset))?.let(onWord)
            }
        }
    )
}

@Composable
private fun Thumbnail(
    item: Resource, word: String, model: ReaderModel, view: (Resource) -> Unit, modifier: Modifier
) {
    Box(modifier.clip(RoundedCornerShape(13.dp)).background(tones.surfaceVariant)) {
        Picture(item, word, model, large = false, Modifier.fillMaxSize()) { bitmap ->
            Box(Modifier.fillMaxSize().clickable(onClickLabel = "Enlarge illustration") { view(item) }) {
                androidx.compose.foundation.Image(bitmap, "Illustration of $word",
                    Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.White))
                Box(Modifier.align(Alignment.BottomEnd).padding(8.dp)
                    .background(tones.surfaceVariant.copy(alpha = .92f), RoundedCornerShape(9.dp)).padding(7.dp)) {
                    Glyph(Symbol.Expand, size = 17.dp, color = tones.onSurfaceVariant)
                }
            }
        }
    }
}
