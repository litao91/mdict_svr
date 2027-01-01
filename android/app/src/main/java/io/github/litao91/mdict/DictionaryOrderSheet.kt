package io.github.litao91.mdict

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import java.util.Collections

private val draftSaver = Saver<List<Choice>, String>(
    save = { ReaderJson.encodeOrder(it) },
    restore = ReaderJson::order
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DictionaryOrderSheet(state: ReaderState, apply: (List<Choice>) -> Unit, dismiss: () -> Unit) {
    var draft by rememberSaveable(state.endpoint, stateSaver = draftSaver) { mutableStateOf(state.choices) }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val count = draft.count { it.enabled }
    val compact = LocalConfiguration.current.screenHeightDp < 500

    fun move(index: Int, delta: Int) {
        val next = index + delta
        if (next !in draft.indices) return
        val first = list.firstVisibleItemIndex
        val last = list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: first
        draft = draft.toMutableList().also { Collections.swap(it, index, next) }
        // Keep the moved row visible when it crosses a viewport edge.
        if (next <= first || next >= last || index == first) {
            val target = if (next >= last) minOf(first + 1, next) else minOf(first, next)
            scope.launch { list.scrollToItem(target) }
        }
    }

    ModalBottomSheet(
        onDismissRequest = dismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = tones.surface
    ) {
        Column(Modifier.fillMaxWidth().fillMaxHeight(if (compact) 1f else .87f)) {
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("Customize All", Modifier.weight(1f), fontSize = 21.sp, fontWeight = FontWeight.SemiBold)
                Action(Symbol.Close, "Close customization", action = dismiss)
            }
            if (!compact) {
                Text("Choose dictionaries and arrange their results from top to bottom.",
                    Modifier.padding(horizontal = 20.dp), color = tones.onSurfaceVariant, fontSize = 14.sp)
            }
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(if (count == 0) "Choose at least one" else "$count of ${draft.size} selected",
                    Modifier.weight(1f), color = tones.onSurfaceVariant, fontSize = 13.sp)
                TextButton(onClick = { draft = draft.map { it.copy(enabled = count != draft.size) } }) {
                    Text(if (count == draft.size) "Clear all" else "Select all")
                }
                TextButton(onClick = {
                    draft = dictionaryChoices(state.sources, emptyList())
                    scope.launch { list.scrollToItem(0) }
                }) { Text("Reset") }
            }
            HorizontalDivider(color = tones.outlineVariant)
            LazyColumn(Modifier.fillMaxWidth().weight(1f), state = list) {
                itemsIndexed(draft, key = { _, choice -> choice.name }) { index, choice ->
                    Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Row(Modifier.weight(1f).toggleable(choice.enabled, role = Role.Checkbox) { enabled ->
                            draft = draft.toMutableList().also { it[index] = choice.copy(enabled = enabled) }
                        }.heightIn(min = 56.dp).padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            Checkbox(checked = choice.enabled, onCheckedChange = null)
                            Spacer(Modifier.width(14.dp))
                            Text(choice.name, fontWeight = FontWeight.Medium, fontSize = 15.sp, lineHeight = 20.sp,
                                color = if (choice.enabled) tones.onSurface else tones.onSurfaceVariant,
                                maxLines = 3, overflow = TextOverflow.Ellipsis)
                        }
                        IconButton(enabled = index > 0, onClick = { move(index, -1) }) {
                            Glyph(Symbol.Up, "Move ${choice.name} up")
                        }
                        IconButton(enabled = index < draft.lastIndex, onClick = { move(index, 1) }) {
                            Glyph(Symbol.Down, "Move ${choice.name} down")
                        }
                    }
                }
            }
            HorizontalDivider(color = tones.outlineVariant)
            Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = if (compact) 4.dp else 12.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedButton(onClick = dismiss, modifier = Modifier.weight(1f)) { Text("Cancel") }
                Button(onClick = { apply(draft); dismiss() }, enabled = count > 0, modifier = Modifier.weight(1f)) {
                    Text("Apply")
                }
            }
        }
    }
}
