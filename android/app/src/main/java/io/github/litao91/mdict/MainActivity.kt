package io.github.litao91.mdict

import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp

class MainActivity : ComponentActivity() {
    private val model by viewModels<ReaderModel>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) handleSelection(intent)
        setContent { MDictTheme { DictionaryApp(model) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleSelection(intent)
    }

    private fun handleSelection(intent: Intent) {
        if (intent.type != "text/plain") return
        val key = when (intent.action) {
            Intent.ACTION_PROCESS_TEXT -> Intent.EXTRA_PROCESS_TEXT
            Intent.ACTION_SEND -> Intent.EXTRA_TEXT
            else -> return
        }
        model.receive(intent.getCharSequenceExtra(key)?.toString())
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if (event.isCtrlPressed && model.state.page != Page.Connect) {
            when (keyCode) {
                KeyEvent.KEYCODE_K -> model.navigate(Page.Search, focusSearch = true)
                KeyEvent.KEYCODE_D -> model.state.term?.let(model::toggleSaved)
                KeyEvent.KEYCODE_B -> model.navigate(Page.Saved)
                else -> return super.onKeyDown(keyCode, event)
            }
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    override fun onStop() {
        model.stopAudio()
        super.onStop()
    }
}

@Composable
fun DictionaryApp(model: ReaderModel) {
    val state = model.state
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(state.notice) {
        state.notice?.let {
            snackbar.showSnackbar(it)
            model.clearNotice()
        }
    }
    val imeOpen = WindowInsets.ime.getBottom(LocalDensity.current) > 0
    val menuPages = listOf(Page.Search, Page.Saved, Page.Settings)
    BackHandler(enabled = state.page != Page.Connect &&
        (state.page != Page.Search || state.query.isNotEmpty())) { model.back() }

    Scaffold(
        modifier = Modifier.background(tones.background).safeDrawingPadding(),
        contentWindowInsets = WindowInsets(0, 0, 0, 0),
        containerColor = tones.background,
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            if (state.page in menuPages && !imeOpen) {
                Column(Modifier.background(tones.surface), horizontalAlignment = Alignment.CenterHorizontally) {
                    HorizontalDivider(color = tones.outlineVariant)
                    NavigationBar(
                        modifier = Modifier.widthIn(max = 680.dp),
                        containerColor = tones.surface,
                        windowInsets = WindowInsets(0, 0, 0, 0)
                    ) {
                        menuPages.forEach { destination ->
                            val icon = when (destination) {
                                Page.Search -> Symbol.Search
                                Page.Saved -> Symbol.Saved
                                else -> Symbol.Settings
                            }
                            NavigationBarItem(
                                selected = state.page == destination,
                                onClick = { if (state.page != destination) model.navigate(destination) },
                                icon = { Glyph(icon) }, label = { Text(destination.name) },
                                colors = NavigationBarItemDefaults.colors(
                                    indicatorColor = tones.primaryContainer, selectedIconColor = tones.primary,
                                    selectedTextColor = tones.primary, unselectedIconColor = tones.onSurfaceVariant
                                )
                            )
                        }
                    }
                }
            }
        }
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding), contentAlignment = Alignment.TopCenter) {
            Box(Modifier.widthIn(max = 760.dp).fillMaxSize()) {
                when (state.page) {
                    Page.Connect -> ConnectScreen(state, model)
                    Page.Search -> SearchScreen(state, model)
                    Page.Definition -> DefinitionScreen(state, model)
                    Page.Saved -> SavedScreen(state, model)
                    Page.Settings -> SettingsScreen(state, model)
                }
            }
        }
    }
}
