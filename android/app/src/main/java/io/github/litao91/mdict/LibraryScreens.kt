package io.github.litao91.mdict

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.NumberFormat

@Composable
private fun PageHeading(title: String, action: (@Composable () -> Unit)? = null) {
    Row(Modifier.fillMaxWidth().heightIn(min = 76.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, Modifier.weight(1f), style = MaterialTheme.typography.headlineMedium,
            fontWeight = FontWeight.Bold, letterSpacing = (-.5).sp)
        action?.invoke()
    }
}

@Composable
private fun SearchBox(
    text: String, placeholder: String, onText: (String) -> Unit,
    modifier: Modifier = Modifier, submit: () -> Unit = {}
) {
    val focus = LocalFocusManager.current
    val shape = RoundedCornerShape(16.dp)
    TextField(
        value = text, onValueChange = onText, singleLine = true,
        modifier = modifier.fillMaxWidth().border(1.dp, tones.outlineVariant, shape), shape = shape,
        placeholder = { Text(placeholder, color = tones.onSurfaceVariant, maxLines = 1) },
        leadingIcon = { Glyph(Symbol.Search, color = tones.onSurfaceVariant) },
        trailingIcon = if (text.isNotEmpty()) {
            { Action(Symbol.Close, "Clear search") { onText("") } }
        } else null,
        keyboardOptions = KeyboardOptions(
            capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, imeAction = ImeAction.Search
        ),
        keyboardActions = KeyboardActions(onSearch = { focus.clearFocus(); submit() }),
        colors = TextFieldDefaults.colors(
            unfocusedContainerColor = tones.surface, focusedContainerColor = tones.surface,
            focusedIndicatorColor = Color.Transparent, unfocusedIndicatorColor = Color.Transparent
        )
    )
}

@Composable
private fun SourceRow(source: Source, selected: Boolean, label: String = source.name, choose: () -> Unit) {
    val accent = if (selected) tones.primary else tones.onSurfaceVariant
    Row(Modifier.fillMaxWidth().clickable(onClick = choose)
        .padding(horizontal = 16.dp, vertical = 13.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(40.dp).background(
            if (selected) tones.primaryContainer else tones.surfaceVariant, RoundedCornerShape(12.dp)
        ), contentAlignment = Alignment.Center) {
            Glyph(if (source.name.isEmpty()) Symbol.Stack else Symbol.Book, color = accent, size = 21.dp)
        }
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            Text(label, fontWeight = FontWeight.Medium, fontSize = 16.sp,
                lineHeight = 21.sp, maxLines = 2, overflow = TextOverflow.Ellipsis,
                color = if (selected) tones.primary else tones.onSurface)
            Spacer(Modifier.height(2.dp))
            Text(NumberFormat.getIntegerInstance().format(source.entries) + " entries",
                fontSize = 13.sp, lineHeight = 17.sp, color = tones.onSurfaceVariant)
        }
        Spacer(Modifier.width(6.dp))
        Glyph(if (selected) Symbol.Check else Symbol.Right, if (selected) "Selected" else null,
            size = 19.dp, color = accent)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SourcePicker(state: ReaderState, select: (String) -> Unit, customize: (List<Choice>) -> Unit, compact: Boolean = false) {
    var visible by remember { mutableStateOf(false) }
    var editing by rememberSaveable { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    Surface(
        onClick = { focus.clearFocus(); visible = true },
        shape = RoundedCornerShape(14.dp), color = tones.primaryContainer,
        contentColor = tones.onPrimaryContainer
    ) {
        if (compact) {
            Box(Modifier.size(52.dp), contentAlignment = Alignment.Center) {
                Glyph(Symbol.Stack, "Choose dictionary")
            }
        } else Row(Modifier.widthIn(max = 244.dp).heightIn(min = 42.dp).padding(horizontal = 12.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Glyph(Symbol.Stack, "Choose dictionary", size = 18.dp)
            Spacer(Modifier.width(8.dp))
            Text(state.dictionary.ifEmpty { state.allLabel }, Modifier.weight(1f, fill = false),
                fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Spacer(Modifier.width(6.dp))
            Glyph(Symbol.Down, size = 16.dp)
        }
    }

    if (editing) {
        DictionaryOrderSheet(state, customize) { editing = false }
    } else if (visible) {
        var filter by remember { mutableStateOf("") }
        val all = remember(state.sources, state.choices) {
            val selected = state.choices.filter { it.enabled }.map { it.name }.toSet()
            listOf(Source("", state.sources.filter { it.name in selected }.sumOf { it.entries })) + state.sources
        }
        val shown = all.filter { it.name.ifEmpty { "All dictionaries" }.contains(filter.trim(), true) }
        fun choose(name: String) {
            visible = false
            select(name)
        }
        ModalBottomSheet(onDismissRequest = { visible = false },
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = tones.surface) {
            Column(Modifier.fillMaxWidth().fillMaxHeight(.87f).imePadding()) {
                Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    Text("Dictionaries", Modifier.weight(1f), fontSize = 21.sp, fontWeight = FontWeight.SemiBold)
                    TextButton(onClick = { visible = false; editing = true }) { Text("Customize All") }
                    Action(Symbol.Close, "Close dictionaries") { visible = false }
                }
                SearchBox(filter, "Filter dictionaries", { filter = it },
                    Modifier.padding(horizontal = 16.dp, vertical = 10.dp)) {
                    shown.firstOrNull()?.let { choose(it.name) }
                }
                LazyColumn(Modifier.fillMaxWidth().weight(1f)) {
                    if (shown.isEmpty()) item {
                        Text("No matching dictionaries", Modifier.padding(22.dp), color = tones.onSurfaceVariant)
                    }
                    items(shown, key = { it.name }) { source ->
                        SourceRow(source, source.name == state.dictionary, source.name.ifEmpty { state.allLabel }) {
                            choose(source.name)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun WordRow(term: Term, saved: Boolean, open: () -> Unit, toggle: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(onClick = open)
        .padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically) {
        if (!saved) {
            Glyph(Symbol.History, color = tones.onSurfaceVariant, size = 20.dp)
            Spacer(Modifier.width(14.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(term.word, fontSize = 17.sp, fontWeight = FontWeight.Medium,
                maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(term.sourceName, fontSize = 13.sp, lineHeight = 19.sp, color = tones.onSurfaceVariant,
                maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Action(Symbol.Saved, (if (saved) "Remove " else "Save ") + term.word +
            " from " + term.sourceName, saved, toggle)
    }
}

@Composable
fun SearchScreen(state: ReaderState, model: ReaderModel) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        SearchContent(state, model, compact = maxHeight < 440.dp)
    }
}

@Composable
private fun SuggestionText(
    match: Suggestion?, showSource: Boolean, modifier: Modifier,
    title: @Composable RowScope.() -> Unit
) {
    val preview = match?.takeIf { it.meaning.isNotBlank() }
    val secondary = LocalContentColor.current.copy(alpha = .76f)
    Column(modifier.padding(vertical = if (preview == null) 0.dp else 9.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            title()
            if (showSource && preview != null && preview.dictionary.isNotBlank()) {
                Text(preview.dictionary, Modifier.padding(start = 8.dp).widthIn(max = 96.dp),
                    maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 12.sp, color = secondary)
            }
        }
        if (preview != null) {
            Text(preview.meaning, Modifier.padding(top = 3.dp), maxLines = 2, overflow = TextOverflow.Ellipsis,
                fontSize = 14.sp, lineHeight = 18.sp, color = secondary)
        }
    }
}

@Composable
private fun SearchContent(state: ReaderState, model: ReaderModel, compact: Boolean) {
    val list = rememberLazyListState()
    val focus = remember { FocusRequester() }
    val keyboard = LocalFocusManager.current
    val prefix = state.query.trim()
    LaunchedEffect(prefix, state.dictionary, state.choices) { list.scrollToItem(0) }
    LaunchedEffect(state.focusSearch) {
        if (state.focusSearch) {
            focus.requestFocus()
            model.searchFocused()
        }
    }
    fun open(word: String) {
        keyboard.clearFocus()
        model.open(Term(word, state.dictionary))
    }
    fun select(name: String) {
        model.selectDictionary(name)
        focus.requestFocus()
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 18.dp)) {
        // Keep the text field and picker mounted when the keyboard changes the available height.
        Box(Modifier.fillMaxWidth().padding(top = if (compact) 4.dp else 0.dp)) {
            Row(Modifier.fillMaxWidth().heightIn(min = if (compact) 56.dp else 76.dp),
                verticalAlignment = Alignment.CenterVertically) {
                if (!compact) {
                    Logo(34.dp)
                    Spacer(Modifier.width(10.dp))
                    Text("MDict", fontWeight = FontWeight.Bold, fontSize = 23.sp, letterSpacing = (-.6).sp)
                    Spacer(Modifier.width(10.dp))
                }
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                    SourcePicker(state, ::select, model::customizeAll, compact)
                }
            }
            val hint = if (compact) state.dictionary.ifEmpty { state.allLabel } else "Search for a word"
            val field = Modifier.padding(top = if (compact) 0.dp else 76.dp, end = if (compact) 62.dp else 0.dp)
            SearchBox(state.query, hint, model::search, field.focusRequester(focus)) {
                if (prefix.isNotEmpty()) open(prefix)
            }
        }
        Spacer(Modifier.height(if (compact) 5.dp else 8.dp))
        LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = PaddingValues(bottom = 24.dp)) {
            if (prefix.isEmpty()) {
                if (state.recent.isNotEmpty()) {
                    item {
                        GroupTitle("Recent searches") {
                            TextButton(onClick = model::clearRecent) { Text("Clear") }
                        }
                    }
                    val recent = state.recent.take(6)
                    itemsIndexed(recent) { index, term ->
                        ListTile(index, recent.size) {
                            WordRow(term, term in state.saved, { model.open(term) }) { model.toggleSaved(term) }
                        }
                    }
                }
                item { GroupTitle("Dictionaries  ·  " + state.sources.size) }
                itemsIndexed(state.sources) { i, source ->
                    ListTile(i, state.sources.size) {
                        SourceRow(source, source.name == state.dictionary) { select(source.name) }
                    }
                }
            } else {
                val exact = state.suggestions.firstOrNull { it.word.equals(prefix, ignoreCase = true) }
                val showSource = state.dictionary.isEmpty()
                item {
                    Surface(onClick = { open(prefix) }, shape = RoundedCornerShape(14.dp),
                        color = tones.primaryContainer, contentColor = tones.onPrimaryContainer) {
                        Row(Modifier.fillMaxWidth().heightIn(min = if (compact) 48.dp else 54.dp).padding(horizontal = 16.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            val action = if (compact) "“$prefix” in " + state.dictionary.ifEmpty { state.allLabel }
                                else "Look up “$prefix”"
                            SuggestionText(exact, showSource, Modifier.weight(1f)) {
                                Text(action, Modifier.weight(1f), maxLines = if (compact) 1 else 2,
                                    overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.SemiBold)
                            }
                            Spacer(Modifier.width(12.dp))
                            Glyph(Symbol.Next)
                        }
                    }
                }
                val matches = state.suggestions.filterNot { it.word.equals(prefix, ignoreCase = true) }
                when {
                    state.suggesting -> item { Loading("Finding matches…") }
                    state.suggestionError != null -> item {
                        Text(state.suggestionError, Modifier.padding(top = 24.dp), color = tones.error)
                        TextButton({ model.search(state.query) }) { Text("Retry") }
                    }
                    matches.isNotEmpty() -> {
                        item { if (compact) Spacer(Modifier.height(6.dp)) else GroupTitle("Suggestions") }
                        itemsIndexed(matches, key = { _, item -> item.word }) { index, match ->
                            val word = match.word
                            ListTile(index, matches.size) {
                                Row(Modifier.fillMaxWidth().clickable { open(word) }.padding(start = 16.dp),
                                    verticalAlignment = Alignment.CenterVertically) {
                                    SuggestionText(match, showSource, Modifier.weight(1f)) {
                                        Text(buildAnnotatedString {
                                            if (word.startsWith(prefix, true)) {
                                                withStyle(SpanStyle(tones.primary, fontWeight = FontWeight.SemiBold)) {
                                                    append(word.take(prefix.length))
                                                }
                                                append(word.drop(prefix.length))
                                            } else append(word)
                                        }, Modifier.weight(1f), fontSize = 17.sp)
                                    }
                                    IconButton({ model.search(word) }) {
                                        Glyph(Symbol.FillSearch, "Use $word in search", 18.dp, tones.onSurfaceVariant)
                                    }
                                }
                            }
                        }
                    }
                    state.suggestions.isEmpty() -> item {
                        Text("No suggestions. Try the exact spelling above.", Modifier.padding(top = 22.dp),
                            color = tones.onSurfaceVariant, fontSize = 14.sp)
                    }
                }
            }
        }
    }
}

@Composable
private fun ListTile(index: Int, count: Int, content: @Composable () -> Unit) {
    val top = if (index == 0) 17.dp else 0.dp
    val bottom = if (index + 1 == count) 17.dp else 0.dp
    Surface(shape = RoundedCornerShape(top, top, bottom, bottom), color = tones.surface) {
        Column {
            content()
            if (index + 1 < count) HorizontalDivider(Modifier.padding(start = 16.dp), color = tones.outlineVariant)
        }
    }
}

@Composable
fun SavedScreen(state: ReaderState, model: ReaderModel) {
    var filter by rememberSaveable { mutableStateOf("") }
    val words = state.saved.filter {
        filter.trim().let { needle -> it.word.contains(needle, true) || it.sourceName.contains(needle, true) }
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 18.dp)) {
        PageHeading("Saved words") { Text(state.saved.size.toString(), color = tones.onSurfaceVariant) }
        if (state.saved.isEmpty()) {
            Column(Modifier.fillMaxWidth().weight(1f).padding(horizontal = 22.dp),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Box(Modifier.size(76.dp).background(tones.primaryContainer, RoundedCornerShape(24.dp)),
                    contentAlignment = Alignment.Center) {
                    Glyph(Symbol.Saved, size = 34.dp, color = tones.primary)
                }
                Spacer(Modifier.height(20.dp))
                Text("Your word list is empty", fontWeight = FontWeight.SemiBold, fontSize = 20.sp)
                Spacer(Modifier.height(8.dp))
                Text("Tap the bookmark beside a word to keep it here with its dictionary.",
                    textAlign = TextAlign.Center, color = tones.onSurfaceVariant)
                Spacer(Modifier.height(16.dp))
                FilledTonalButton(onClick = { model.navigate(Page.Search) }) { Text("Search dictionaries") }
            }
        } else {
            SearchBox(filter, "Filter by word or dictionary", { filter = it }) {
                words.firstOrNull()?.let(model::open)
            }
            LazyColumn(contentPadding = PaddingValues(vertical = 16.dp)) {
                if (words.isEmpty()) item { Text("No matching saved words.", color = tones.onSurfaceVariant) }
                itemsIndexed(words) { i, term ->
                    ListTile(i, words.size) {
                        WordRow(term, true, { model.open(term) }) { model.toggleSaved(term) }
                    }
                }
            }
        }
    }
}

@Composable
fun SettingsScreen(state: ReaderState, model: ReaderModel) {
    var confirm by remember { mutableStateOf(false) }
    var editing by rememberSaveable { mutableStateOf(false) }
    if (editing) DictionaryOrderSheet(state, model::customizeAll) { editing = false }
    LazyColumn(Modifier.fillMaxSize().padding(horizontal = 18.dp), contentPadding = PaddingValues(bottom = 28.dp)) {
        item {
            PageHeading("Settings")
            Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(18.dp)) {
                Column(Modifier.padding(18.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Logo(44.dp)
                        Spacer(Modifier.width(14.dp))
                        Column {
                            Text("Dictionary server", fontWeight = FontWeight.SemiBold, fontSize = 17.sp)
                            Text(state.endpoint, fontSize = 14.sp, color = tones.onSurfaceVariant)
                        }
                    }
                    Spacer(Modifier.height(18.dp))
                    Text(state.sources.size.toString() + " dictionaries  ·  " +
                        if (state.remembered) "Token remembered" else "Session only",
                        color = tones.onSurfaceVariant, fontSize = 14.sp)
                    Spacer(Modifier.height(14.dp))
                    OutlinedButton(onClick = { confirm = true }, shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth(), border = BorderStroke(1.dp, tones.outlineVariant)) {
                        Glyph(Symbol.Exit, size = 18.dp)
                        Spacer(Modifier.width(8.dp))
                        Text("Disconnect and forget")
                    }
                }
            }
            GroupTitle("Reading")
            Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(18.dp)) {
                Column(Modifier.padding(horizontal = 18.dp, vertical = 12.dp)) {
                    Row(Modifier.fillMaxWidth().clickable { editing = true }.heightIn(min = 52.dp),
                        verticalAlignment = Alignment.CenterVertically) {
                        Text("Customize All", Modifier.weight(1f), fontWeight = FontWeight.Medium)
                        Text(state.choices.count { it.enabled }.toString() + " of " + state.sources.size,
                            color = tones.onSurfaceVariant, fontSize = 14.sp)
                        Spacer(Modifier.width(8.dp))
                        Glyph(Symbol.Right, size = 18.dp)
                    }
                    HorizontalDivider(color = tones.outlineVariant)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Definition size", Modifier.weight(1f), fontWeight = FontWeight.Medium)
                        ReadingSize(state.textSize, model::resize)
                    }
                    HorizontalDivider(color = tones.outlineVariant)
                    Text("Tap a word in a definition to look it up.", Modifier.padding(vertical = 12.dp),
                        fontSize = state.textSize.sp, lineHeight = (state.textSize * 1.5f).sp)
                }
            }
            GroupTitle("From other apps")
            Text("Select a word in another app and choose MDict in the text menu, or share the word to MDict.",
                color = tones.onSurfaceVariant, fontSize = 15.sp, lineHeight = 22.sp)
            if (state.recent.isNotEmpty()) {
                TextButton(onClick = model::clearRecent) { Text("Clear recent searches") }
            }
        }
    }

    if (confirm) {
        AlertDialog(
            onDismissRequest = { confirm = false }, title = { Text("Disconnect from this server?") },
            text = { Text("This removes the token from this device. Your saved words will still be here when you reconnect.") },
            confirmButton = { TextButton({ model.disconnect() }) { Text("Disconnect") } },
            dismissButton = { TextButton({ confirm = false }) { Text("Cancel") } }
        )
    }
}
