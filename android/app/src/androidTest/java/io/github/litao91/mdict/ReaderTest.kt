package io.github.litao91.mdict

import android.app.Application
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.net.InetAddress

@RunWith(AndroidJUnit4::class)
class ReaderTest {
    @get:Rule val ui = createComposeRule()
    private val app get() = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Application
    private val server = MockWebServer()
    private lateinit var store: LibraryStore
    private lateinit var model: ReaderModel
    private val storeName = "mdict.instrumentation"
    private val token = "test-device-only"
    @Volatile private var rejectRequests = false

    @Before fun prepare() {
        app.deleteSharedPreferences(storeName)
        store = LibraryStore(app, storeName)
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val response = MockResponse().addHeader("Content-Type", "application/json")
                if (rejectRequests || request.getHeader("Authorization") != "Bearer $token") {
                    return response.setResponseCode(401)
                }
                val url = request.requestUrl!!
                return when (url.encodedPath) {
                    "/dicts" -> response.setBody("""{"dictionaries":[{"name":"Fruit","entries":5}]}""")
                    "/suggest" -> response.setBody("""{"suggestions":["apple","apply"]}""")
                    "/lookup" -> when (url.queryParameter("word")) {
                        "apple" -> response.setBody("""[{"name":"Fruit","runs":[{"text":"A round fruit."}]}]""")
                        else -> response.setResponseCode(404)
                    }
                    else -> response.setResponseCode(404)
                }
            }
        }
        server.start(InetAddress.getByName("127.0.0.1"), 0)
        model = ReaderModel(app, store)
        ui.setContent { MDictTheme { DictionaryApp(model) } }
    }

    @After fun cleanup() {
        ui.runOnIdle { model.disconnect() }
        app.deleteSharedPreferences(storeName)
        server.shutdown()
    }

    private fun waitFor(condition: (ReaderState) -> Boolean) {
        ui.waitUntil(30_000) { condition(model.state) }
    }

    @Test fun signInLookupSaveAndDisconnect() {
        val fields = ui.onAllNodes(hasSetTextAction())
        fields[0].performTextReplacement(server.url("/").toString())
        fields[1].performTextReplacement("invalid")
        ui.onNodeWithText("Connect").performClick()
        waitFor { it.connectionError != null }
        assertFalse(store.hasToken)
        fields[1].performTextReplacement(token)
        ui.onNodeWithText("Connect").performClick()
        waitFor { it.page == Page.Search }
        assertEquals(token, store.restore(store.endpoint))
        assertFalse(app.getSharedPreferences(storeName, 0).all.values.any { it.toString().contains(token) })

        ui.onNodeWithText("Fruit").performClick()
        ui.onNode(hasSetTextAction()).performTextReplacement("app")
        waitFor { it.suggestions.isNotEmpty() }
        ui.onNodeWithText("apple").performClick()
        waitFor { it.sections.isNotEmpty() }
        ui.onNodeWithText("A round fruit.").assertExists()
        ui.onNodeWithContentDescription("Save word").performClick()
        ui.onNodeWithContentDescription("Back").performClick()
        ui.onNodeWithText("Saved").performClick()
        ui.onNodeWithText("apple").assertExists()
        assertEquals(listOf(Term("apple", "Fruit")), store.saved(store.endpoint))

        ui.onNodeWithText("Settings").performClick()
        ui.onNodeWithText("Disconnect and forget").performClick()
        ui.onNodeWithText("Disconnect").performClick()
        waitFor { it.page == Page.Connect }
        assertFalse(store.hasToken)
        assertEquals(listOf(Term("apple", "Fruit")), store.saved(store.endpoint))
    }

    @Test fun temporaryLoginAndSourceScopedStorage() {
        val endpoint = server.url("/").toString()
        ui.runOnIdle { model.connect(endpoint, token, remember = false) }
        waitFor { it.page == Page.Search }
        assertFalse(store.hasToken)
        ui.runOnIdle { model.open(Term("missing", "Fruit")) }
        waitFor { it.missing }
        ui.onNodeWithText("Look up in all dictionaries").performClick()
        waitFor { it.dictionary.isEmpty() && it.missing }
        ui.runOnIdle { model.receive("apple") }
        waitFor { it.sections.isNotEmpty() }
        ui.runOnIdle { model.toggleSaved(Term("apple")) }
        assertTrue(store.saved("https://different.example/").isEmpty())
        val sealed = store.encrypt(endpoint, token)
        store.setConnection(endpoint, sealed)
        assertTrue(runCatching { store.restore(endpoint + "different/") }.isFailure)
    }

    @Test fun rejectedCredentialIsForgottenAndReauthenticationResumesTheWord() {
        val endpoint = server.url("/").toString()
        val term = Term("apple", "Fruit")
        ui.runOnIdle { model.connect(endpoint, token, remember = true) }
        waitFor { it.page == Page.Search }
        assertTrue(store.hasToken)
        rejectRequests = true
        ui.runOnIdle { model.open(term) }
        waitFor { it.page == Page.Connect && it.connectionError != null }
        assertFalse(store.hasToken)
        assertFalse(model.state.remembered)
        assertTrue(model.state.sections.isEmpty())

        rejectRequests = false
        ui.runOnIdle { model.connect(endpoint, token, remember = false) }
        waitFor { it.sections.isNotEmpty() }
        assertEquals(term, model.state.term)
        assertFalse(store.hasToken)
    }
}
