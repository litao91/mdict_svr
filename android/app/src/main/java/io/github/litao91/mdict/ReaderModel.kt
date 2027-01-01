package io.github.litao91.mdict

import android.app.Application
import android.graphics.Bitmap
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.IOException
import java.net.SocketTimeoutException
import javax.net.ssl.SSLException

enum class Page { Connect, Search, Definition, Saved, Settings }

data class ReaderState(
    val endpoint: String,
    val page: Page = Page.Connect,
    val remembered: Boolean = false,
    val connecting: Boolean = false,
    val connectionError: String? = null,
    val sources: List<Source> = emptyList(),
    val choices: List<Choice> = emptyList(),
    val dictionary: String = "",
    val query: String = "",
    val focusSearch: Boolean = false,
    val suggestions: List<Suggestion> = emptyList(),
    val suggesting: Boolean = false,
    val suggestionError: String? = null,
    val recent: List<Term> = emptyList(),
    val saved: List<Term> = emptyList(),
    val term: Term? = null,
    val sections: List<Section> = emptyList(),
    val lookingUp: Boolean = false,
    val missing: Boolean = false,
    val lookupError: String? = null,
    val canGoForward: Boolean = false,
    val audio: Resource? = null,
    val preparingAudio: Boolean = false,
    val textSize: Int = 18,
    val notice: String? = null,
) {
    val order get() = lookupOrder(sources, choices)
    val allLabel: String get() {
        val count = choices.count { it.enabled }
        return if (count in 1 until sources.size) "All · $count/${sources.size}" else "All dictionaries"
    }
}

private val Exception.denied: Boolean
    get() = this is DictionaryError && (status == 401 || status == 403)

private fun Exception.explain() = when (this) {
    is DictionaryError -> message
    is SocketTimeoutException -> "The server took too long to respond. Try again."
    is SSLException -> "Could not establish a secure connection. Check the server address and certificate."
    is IOException -> "Could not reach the server. Check the address and your network."
    else -> "Could not complete the request. Try again."
}

class ReaderModel(app: Application, private val store: LibraryStore) : AndroidViewModel(app) {
    constructor(app: Application) : this(app, LibraryStore(app))

    private val player = PronunciationPlayer()
    private val pictures = Illustrations()
    private val history = History()
    private var server: DictionaryApi? = null
    private var login: Job? = null
    private var suggest: Job? = null
    private var lookup: Job? = null
    private var playback: Job? = null
    private var origin = Page.Search
    private var sharedWord: String? = null

    var state by mutableStateOf(ReaderState(store.endpoint, remembered = store.hasToken, textSize = store.textSize))
        private set

    init {
        if (store.hasToken) reconnect()
    }

    fun reconnect() = connect(store.endpoint, null, true)

    fun connect(address: String, supplied: String?, remember: Boolean) {
        if (state.connecting || server != null) return
        val endpoint = try {
            serverUrl(address)
        } catch (e: IllegalArgumentException) {
            state = state.copy(connectionError = e.message)
            return
        }
        val url = endpoint.toString()
        state = state.copy(connecting = true, connectionError = null, endpoint = url)
        login = viewModelScope.launch {
            val token = supplied?.trim() ?: try {
                withContext(Dispatchers.IO) { store.restore(url) }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                disconnect("Enter your token again. The saved credential could not be opened.")
                return@launch
            }
            val api = try {
                DictionaryApi(endpoint, token)
            } catch (e: IllegalArgumentException) {
                state = state.copy(connecting = false, connectionError = e.message)
                return@launch
            }
            val sources = try {
                api.sources().also {
                    if (it.isEmpty()) throw DictionaryError(503, "This server has no dictionaries.")
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (e.denied) store.forget()
                state = state.copy(connecting = false, remembered = store.hasToken, connectionError = e.explain())
                return@launch
            }

            var warning: String? = null
            if (supplied != null) {
                val sealed = if (remember) try {
                    withContext(Dispatchers.IO) { store.encrypt(url, token) }
                } catch (e: CancellationException) {
                    throw e
                } catch (_: Exception) {
                    warning = "Connected for this session. Android could not save the token."
                    null
                } else null
                store.setConnection(url, sealed)
            }
            val last = store.dictionary(url)
            val dictionary = sources.firstOrNull { it.name == last }?.name.orEmpty()
            server = api
            state = ReaderState(
                url, Page.Search, remembered = store.hasToken, sources = sources,
                choices = dictionaryChoices(sources, store.order(url)),
                dictionary = dictionary, textSize = store.textSize, saved = store.saved(url), notice = warning
            )
            sharedWord?.let {
                sharedWord = null
                open(Term(it, state.dictionary))
            }
        }
    }

    fun disconnect(reason: String? = null) {
        login?.cancel()
        suggest?.cancel()
        lookup?.cancel()
        stopAudio()
        store.forget()
        server = null
        history.clear()
        pictures.clear()
        if (reason == null) sharedWord = null
        state = ReaderState(store.endpoint, textSize = store.textSize, connectionError = reason)
    }

    private fun expired() {
        sharedWord = state.term?.word
        disconnect("Your token is no longer valid. Enter a new token to reconnect.")
    }

    fun receive(text: String?) {
        val word = text?.trim()?.takeIf { it.length in 1..160 && '\n' !in it } ?: return
        if (server == null) sharedWord = word else open(Term(word, state.dictionary))
    }

    fun navigate(page: Page, focusSearch: Boolean = false) {
        if (server == null || page == Page.Connect || page == Page.Definition) return
        stopAudio()
        lookup?.cancel()
        suggest?.cancel()
        state = state.copy(page = page, focusSearch = focusSearch, term = null, sections = emptyList(), lookupError = null,
            lookingUp = false, canGoForward = false, suggesting = false)
        if (page == Page.Search && state.query.isNotBlank()) search(state.query)
    }

    fun searchFocused() { state = state.copy(focusSearch = false) }

    fun search(raw: String) {
        val api = server ?: return
        val query = raw.take(160)
        val prefix = query.trim()
        val dict = state.dictionary
        val order = state.order
        suggest?.cancel()
        state = state.copy(query = query, suggestions = emptyList(), suggestionError = null,
            suggesting = prefix.isNotEmpty())
        if (prefix.isEmpty()) return
        suggest = viewModelScope.launch {
            delay(180)
            try {
                val matches = api.suggestions(prefix, dict, order)
                state = state.copy(suggestions = matches, suggesting = false)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (e.denied) expired()
                else state = state.copy(suggesting = false, suggestionError = e.explain())
            }
        }
    }

    fun selectDictionary(name: String) {
        if (name == state.dictionary) return
        val term = state.term
        if (term != null) {
            open(term.copy(dictionary = name))
        } else {
            store.setDictionary(state.endpoint, name)
            state = state.copy(dictionary = name)
            search(state.query)
        }
    }

    fun customizeAll(draft: List<Choice>) {
        if (server == null || draft.none { it.enabled }) return
        val choices = dictionaryChoices(state.sources, draft)
        val order = lookupOrder(state.sources, choices)
        store.setOrder(state.endpoint, if (order.isEmpty()) emptyList() else choices)
        state = state.copy(choices = choices)
        if (state.page == Page.Settings) return
        val term = state.term
        if (term != null) {
            open(term.copy(dictionary = ""))
        } else {
            store.setDictionary(state.endpoint, "")
            state = state.copy(dictionary = "")
            search(state.query)
        }
    }

    fun open(term: Term) {
        val word = term.word.trim()
        if (word.isEmpty() || server == null) return
        if (state.page != Page.Definition) {
            origin = if (state.page == Page.Saved) Page.Saved else Page.Search
            history.clear()
        }
        val target = term.copy(word = word)
        history.open(target)
        load(target)
    }

    private fun load(term: Term) {
        val api = server ?: return
        suggest?.cancel()
        lookup?.cancel()
        stopAudio()
        store.setDictionary(state.endpoint, term.dictionary)
        state = state.copy(page = Page.Definition, term = term, dictionary = term.dictionary,
            suggesting = false, sections = emptyList(), lookupError = null, missing = false,
            lookingUp = true, canGoForward = history.hasNext)
        lookup = viewModelScope.launch {
            try {
                val result = api.lookup(term, state.order)
                if (result.isEmpty()) throw DictionaryError(404, "No definition found.")
                state = state.copy(sections = result, recent = state.recent.withRecent(term), lookingUp = false)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (e.denied) expired()
                else {
                    val missing = e is DictionaryError && e.status == 404
                    state = state.copy(lookingUp = false, missing = missing,
                        lookupError = if (missing) "No entry found in " + term.sourceName + "." else e.explain())
                }
            }
        }
    }

    fun back() {
        if (state.page == Page.Definition) history.previous()?.let { load(it) } ?: navigate(origin)
        else if (state.page == Page.Search) search("")
        else navigate(Page.Search)
    }

    fun forward() { history.next()?.let { load(it) } }

    fun toggleSaved(term: Term) {
        val words = if (term in state.saved) state.saved - term else listOf(term) + state.saved
        store.setSaved(state.endpoint, words)
        state = state.copy(saved = words)
    }

    fun clearRecent() { state = state.copy(recent = emptyList()) }
    fun clearNotice() { state = state.copy(notice = null) }
    fun resize(size: Int) {
        store.textSize = size.coerceIn(14, 26)
        state = state.copy(textSize = store.textSize)
    }

    suspend fun image(item: Resource, large: Boolean): Bitmap? {
        val api = server ?: return null
        return try {
            pictures.load(api, item, large)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            if (e.denied && api === server) expired()
            null
        }
    }

    fun stopAudio() {
        playback?.cancel()
        player.stop()
        state = state.copy(audio = null, preparingAudio = false)
    }

    fun listen(item: Resource) {
        val active = state.audio == item
        stopAudio()
        if (!active) play(item, false)
    }

    private fun play(item: Resource, transcode: Boolean) {
        val api = server ?: return
        state = state.copy(audio = item, preparingAudio = true)
        playback = viewModelScope.launch {
            try {
                val bytes = api.recording(item, transcode)
                player.play(bytes,
                    started = { state = state.copy(preparingAudio = false) },
                    finished = { stopAudio() },
                    failed = {
                        if (transcode) audioError("This recording could not be played.")
                        else play(item, true)
                    })
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (e.denied) expired() else audioError(e.explain())
            }
        }
    }

    private fun audioError(message: String) {
        stopAudio()
        state = state.copy(notice = message)
    }

    override fun onCleared() {
        player.stop()
        pictures.clear()
    }
}
