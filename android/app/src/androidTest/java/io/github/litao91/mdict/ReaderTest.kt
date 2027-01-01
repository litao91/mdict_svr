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
                    "/dicts" -> response.setBody("""{"ordered_lookup":true,"dictionaries":[{"name":"Fruit","entries":5},{"name":"Plants","entries":3},{"name":"English","entries":6}]}""")
                    "/suggest" -> {
                        val source = url.queryParameter("dict") ?: "Fruit"
                        response.setBody("""{"suggestions":["apple","apply"],"previews":{"apple":{"dictionary":"$source","text":"Preview from $source."}}}""")
                    }
                    "/lookup" -> when (url.queryParameter("word")) {
                        "apple" -> response.setBody("""[{"name":"Fruit","runs":[{"text":"A round fruit."}]}]""")
                        "pear" -> {
                            val names = url.queryParameterValues("dict").ifEmpty { listOf("Fruit", "Plants", "English") }
                            val longText = "Long definition. ".repeat(120)
                            response.setBody(names.joinToString(prefix = "[", postfix = "]") { name ->
                                """{"name":"$name","runs":[{"text":"$longText"}]}"""
                            })
                        }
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

    @Test fun autocompletePreviewsRespectOrderAndIncludeExactMatches() {
        val endpoint = server.url("/").toString()
        ui.runOnIdle { model.connect(endpoint, token, remember = false) }
        waitFor { it.page == Page.Search }
        ui.runOnIdle { model.customizeAll(model.state.choices.reversed()) }
        ui.onNode(hasSetTextAction()).performTextReplacement("app")
        waitFor { it.suggestions.firstOrNull()?.dictionary == "English" }
        ui.onNodeWithText("Preview from English.").assertIsDisplayed()
        ui.onNodeWithContentDescription("Use apple in search").performClick()
        waitFor { it.query == "apple" && !it.suggesting }
        ui.onNodeWithText("Preview from English.").assertIsDisplayed()
        ui.runOnIdle { model.selectDictionary("Plants") }
        waitFor { it.suggestions.firstOrNull()?.dictionary == "Plants" }
        ui.onNodeWithText("Preview from Plants.").assertIsDisplayed()
        ui.onNodeWithText("Preview from English.").assertDoesNotExist()
    }

    @Test fun orderSubsetAndPinnedWordSurviveScrollingAndReconnect() {
        val endpoint = server.url("/").toString()
        ui.runOnIdle { model.connect(endpoint, token, remember = false) }
        waitFor { it.page == Page.Search }
        ui.runOnIdle { model.open(Term("pear")) }
        waitFor { it.sections.size == 3 }
        ui.onNodeWithContentDescription("Choose dictionary").performClick()
        ui.onNodeWithText("Customize All").performClick()
        ui.onNodeWithText("Clear all").performClick()
        ui.onNodeWithText("Apply").assertIsNotEnabled()
        ui.onNodeWithText("Select all").performClick()
        ui.onNodeWithText("English").performClick()
        ui.onNodeWithContentDescription("Move Plants up").performClick()
        ui.onNodeWithText("Apply").performClick()
        val ordered = listOf("Plants", "Fruit")
        waitFor { it.sections.map(Section::name) == ordered }
        assertEquals(ordered, model.state.order)
        val word = ui.onNodeWithText("pear")
        val top = word.getUnclippedBoundsInRoot().top
        ui.onNode(hasScrollToIndexAction()).performScrollToIndex(1)
        ui.onNodeWithText("Fruit").assertIsDisplayed()
        word.assertIsDisplayed()
        assertEquals(top, word.getUnclippedBoundsInRoot().top)
        ui.onNodeWithContentDescription("Save word").assertIsDisplayed()
        assertTrue(store.order("https://other.example/").isEmpty())

        ui.runOnIdle { model.disconnect(); model.connect(endpoint, token, remember = false) }
        waitFor { it.page == Page.Search }
        assertEquals(ordered, model.state.order)
        ui.runOnIdle { model.open(Term("pear", "English")) }
        waitFor { it.sections.singleOrNull()?.name == "English" }
        ui.onNodeWithContentDescription("Choose dictionary").performClick()
        ui.onNodeWithText("Customize All").performClick()
        ui.onNodeWithText("Reset").performClick()
        ui.onNodeWithText("Cancel").performClick()
        assertEquals(ordered, model.state.order)
        ui.onNodeWithContentDescription("Choose dictionary").performClick()
        ui.onNodeWithText("Customize All").performClick()
        ui.onNodeWithText("Reset").performClick()
        ui.onNodeWithText("Apply").performClick()
        waitFor { it.sections.size == 3 }
        assertTrue(store.order(endpoint).isEmpty())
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
