package io.github.litao91.mdict

import java.io.File
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Test

class DictionaryTest {
    private val base = serverUrl(" http://192.168.31.3:5900/dict/reader ")
    private val api = DictionaryApi(base, "example_test_token")

    @Test fun endpointsKeepTheirPortAndPrefix() {
        assertEquals("http://192.168.31.3:5900/dict/reader/", base.toString())
        assertEquals("https://example.org/", serverUrl("https://EXAMPLE.org").toString())
        val url = api.lookupUrl(Term("ice cream + 梨", "En#中 & More"))
        assertEquals("/dict/reader/lookup", url.encodedPath)
        assertEquals("ice cream + 梨", url.queryParameter("word"))
        assertEquals("En#中 & More", url.queryParameter("dict"))
        assertEquals("reader", url.queryParameter("format"))
        assertNull(api.lookupUrl(Term("apple")).queryParameter("dict"))
        assertFalse(url.toString().contains("example_test_token"))
    }

    @Test fun customizedAllFollowsNamesAcrossCatalogChanges() {
        val sources = listOf(Source("A", 1), Source("B", 1), Source("C, & 中文", 2))
        val full = dictionaryChoices(sources, emptyList())
        assertTrue(lookupOrder(sources, full).isEmpty())
        assertEquals(listOf("C, & 中文", "B", "A"), lookupOrder(sources, full.reversed()))
        val custom = listOf(Choice("C, & 中文"), Choice("B", false), Choice("A"))
        assertEquals(custom, ReaderJson.order(ReaderJson.encodeOrder(custom)))
        assertEquals(custom, dictionaryChoices(sources, custom + custom))
        val changed = listOf(Source("New", 1), sources[1], sources[2])
        assertEquals(listOf("C, & 中文"), lookupOrder(changed, dictionaryChoices(changed, custom)))
        assertEquals(listOf("C, & 中文", "B", "New"),
            lookupOrder(changed, dictionaryChoices(changed, full.reversed())))
        assertEquals(listOf(Choice("B")), dictionaryChoices(listOf(sources[1]), custom))
    }

    @Test fun combinedRequestsPreserveOrderAndSingleLookupsOverrideIt() {
        val names = listOf("C, & 中文", "A")
        val term = Term("berry")
        assertEquals(names, api.lookupUrl(term, names).queryParameterValues("dict"))
        assertEquals(listOf("B"), api.lookupUrl(term.copy(dictionary = "B"), names).queryParameterValues("dict"))
        MockWebServer().use { http ->
            fun json(body: String) = MockResponse().addHeader("Content-Type", "application/json").setBody(body)
            http.enqueue(json("""{"ordered_lookup":true,"dictionaries":[{"name":"A"},{"name":"B"},{"name":"C, & 中文"}]}"""))
            http.enqueue(json("""{"words":["berry"],"previews":{"berry":{"dictionary":"C, & 中文","text":"A small fruit."}}}"""))
            http.enqueue(json("""[{"name":"C, & 中文","runs":[{"text":"one"}]},{"name":"A","runs":[{"text":"two"}]}]"""))
            val client = DictionaryApi(http.url("/"), "test")
            runBlocking {
                assertEquals(3, client.sources().size)
                assertEquals(listOf(Suggestion("berry", "C, & 中文", "A small fruit.")), client.suggestions("be", "", names))
                assertEquals(names, client.lookup(term, names).map { it.name })
            }
            assertEquals("/dicts", http.takeRequest().path)
            val request = http.takeRequest().requestUrl!!
            assertEquals(names, request.queryParameterValues("dict"))
            assertEquals("true", request.queryParameter("preview"))
            assertEquals(names, http.takeRequest().requestUrl!!.queryParameterValues("dict"))
        }
    }

    @Test fun olderServersReceiveOnlySelectedNamesAndMayMissAWord() {
        MockWebServer().use { http ->
            fun json(body: String) = MockResponse().addHeader("Content-Type", "application/json").setBody(body)
            http.enqueue(json("""{"words":["pear","peel"]}"""))
            http.enqueue(json("""{"words":["pear","peach"]}"""))
            http.enqueue(MockResponse().setResponseCode(404))
            http.enqueue(json("""[{"name":"A","runs":[{"text":"fruit"}]}]"""))
            val client = DictionaryApi(http.url("/"), "test")
            val order = listOf("C", "A")
            runBlocking {
                assertEquals(listOf("peach", "pear", "peel"), client.suggestions("pe", "", order).map(Suggestion::word))
                assertEquals("A", client.lookup(Term("pear"), order).single().name)
            }
            for (name in order + order) {
                assertEquals(listOf(name), http.takeRequest().requestUrl!!.queryParameterValues("dict"))
            }
        }
    }

    @Test fun rejectCredentialsAndAmbiguousServerUrls() {
        for (endpoint in listOf("foo", "ftp://host", "http://user:pass@host/", "http://host?p=1",
            "https://host/#fragment", "http://host:90000/", "https://host\\other")) {
            assertThrows(IllegalArgumentException::class.java) { serverUrl(endpoint) }
        }
        assertThrows(IllegalArgumentException::class.java) { DictionaryApi(base, "bad\ntoken") }
    }

    @Test fun resourcesAlwaysStayOnThisServer() {
        val media = Resource("Oxford 英汉", "images/one two+three#4.jpg", "")
        val url = api.resourceUrl(media)
        assertEquals(listOf("dict","reader","res","Oxford 英汉","images","one two+three#4.jpg"), url.pathSegments)
        assertEquals(base.host, url.host)
        assertNull(url.fragment)
        val absolute = api.resourceUrl(media.copy(path = "//another.host/now.mp3"))
        assertEquals(base.host, absolute.host)
        assertEquals("another.host", absolute.pathSegments[4])
        val transcode = api.resourceUrl(media.copy(path = "uk\\clip.spx"), true)
        assertEquals("/dict/reader/transcode/uk/clip.spx", transcode.encodedPath)
        assertEquals(media.dictionary, transcode.queryParameter("dict"))
        listOf("../private", "images/./word", "a/../b", "bad//name", "/").forEach {
            assertThrows(DictionaryError::class.java) { api.resourceUrl(media.copy(path = it)) }
        }
    }

    @Test fun readerPreservesStyleAndMediaOnlyResults() {
        val sections = ReaderJson.sections("""[
          {"name":"CALD4","part":"noun","pronunciation":"ɛ",
           "runs":[{"text":"a "},{"text":"pear\n","bold":true,"link":"pear"},{"text":"example","italic":true,"link":null}],
           "images":[{"path":"fig.png","label":"pear"}]},
          {"name":"Sound","audio":[{"path":"clip.spx","label":"audio"}],"runs":[]}
        ]""")
        assertEquals(2, sections.size)
        assertEquals("a pear\nexample", sections[0].text)
        assertTrue(sections[0].runs[1].bold)
        assertEquals("pear", sections[0].runs[1].link)
        assertTrue(sections[0].runs.last().italic)
        assertNull(sections[0].runs.last().link)
        assertEquals("CALD4", sections[0].images.single().dictionary)
        assertEquals("apple\n\nCALD4 /ɛ/  noun\na pear\nexample", plainDefinition(Term("apple"), sections))
        assertEquals("clip.spx", sections[1].audio.single().path)
    }

    @Test fun recognizesRegionsAndRepeatedRecordings() {
        fun clip(path: String) = Resource("CALD4", path, "audio")
        val clips = listOf("ukappen014.spx", "apple.spx", "uk/some_gb.mp3", "word_us.mp3").map(::clip)
        assertEquals(listOf("UK", "US", "UK 2", "US 2"), recordingLabels(clips))
        assertEquals(listOf("Play"), recordingLabels(listOf(clip("word.mp3"))))
    }

    @Test fun parsesOldAndCurrentSuggestions() {
        assertEquals(listOf(Suggestion("a"), Suggestion("ab")), ReaderJson.suggestions("""{"words":["a","ab","a"]}"""))
        assertEquals(listOf(Suggestion("apple")), ReaderJson.suggestions("""{"suggestions":["apple"],"words":["wrong"]}"""))
        val previews = ReaderJson.suggestions("""{"words":["梨","pear"],"previews":{"pear":null,"梨":{"dictionary":"中文","text":"梨树的果实"}}}""")
        assertEquals(listOf(Suggestion("梨", "中文", "梨树的果实"), Suggestion("pear")), previews)
        val dicts = ReaderJson.catalog("""{"dictionaries":[{"name":"One","entries":3294967300}]}""").sources
        assertEquals(3294967300L, dicts.single().entries)
    }

    @Test fun historyFollowsTheSourceAndDropsAbandonedForwardNavigation() {
        val history = History()
        val all = Term("apple")
        val cald = all.copy(dictionary = "CALD4")
        val oald = all.copy(dictionary = "OALD9")
        history.open(all)
        history.open(cald)
        history.open(cald)
        assertEquals(all, history.previous())
        assertNull(history.previous())
        assertEquals(cald, history.next())
        history.previous()
        history.open(oald)
        assertFalse(history.hasNext)
        assertEquals(all, history.previous())
        history.clear()
        assertNull(history.current)
        assertFalse(history.hasPrevious)
    }

    @Test fun savedAndRecentListsRespectDifferentDictionaries() {
        val items = listOf(Term("apple"), Term("apple", "OALD9"), Term("梨", "词典"))
        assertEquals(items, ReaderJson.terms(ReaderJson.encodeTerms(items)))
        assertEquals(listOf(items[1], items[0], items[2]), items.withRecent(items[1]))
        assertEquals(40, (0..59).map { Term(it.toString()) }.withRecent(items[0]).size)
        assertEquals("café", wordAt("a café table.", 5))
        assertNull(wordAt("a café table.", 6))
        assertNull(wordAt("x", 1))
    }

    @Test fun realHttpClientSendsBearerAndNeverFollowsRedirects() {
        MockWebServer().use { http ->
            http.start()
            val url = http.url("/")
            http.enqueue(MockResponse().setHeader("Content-Type", "application/json")
                .setBody("""{"dictionaries":[{"name":"Test","entries":3}]}"""))
            http.enqueue(MockResponse().setResponseCode(401))
            http.enqueue(MockResponse().setResponseCode(302).setHeader("Location", "/other"))
            http.enqueue(MockResponse().setResponseCode(404))
            val valid = DictionaryApi(url, "test")
            assertEquals("Test", runBlocking { valid.sources().single().name })
            val first = http.takeRequest()
            assertEquals("/dicts", first.path)
            assertEquals("Bearer test", first.getHeader("Authorization"))
            assertEquals(401, assertThrows(DictionaryError::class.java) {
                runBlocking { DictionaryApi(url, "wrong").sources() }
            }.status)
            assertEquals(302, assertThrows(DictionaryError::class.java) {
                runBlocking { valid.lookup(Term("test")) }
            }.status)
            assertEquals(3, http.requestCount)
        }
    }

    @Test fun mediaRequestsUseTheSameTokenAndRejectLoginPagesAndOversizedFiles() {
        MockWebServer().use { http ->
            http.start()
            val client = DictionaryApi(http.url("/private/"), "test")
            val item = Resource("Fruit", "illustrations/apple.jpg", "apple")
            http.enqueue(MockResponse().setHeader("Content-Type", "text/html").setBody("Sign in"))
            val html = assertThrows(DictionaryError::class.java) { runBlocking { client.image(item) } }
            assertTrue(html.message.contains("Unexpected response"))
            val picture = http.takeRequest()
            assertEquals("Bearer test", picture.getHeader("Authorization"))
            assertEquals("/private/res/Fruit/illustrations/apple.jpg", picture.path)

            http.enqueue(MockResponse().setHeader("Content-Type", "audio/wav")
                .setHeader("Content-Length", 32L * 1024 * 1024))
            val audio = assertThrows(DictionaryError::class.java) {
                runBlocking { client.recording(item.copy(path = "uk/clip.spx"), transcode = true) }
            }
            assertTrue(audio.message.contains("too large"))
            val clip = http.takeRequest()
            assertEquals("Bearer test", clip.getHeader("Authorization"))
            assertEquals("/private/transcode/uk/clip.spx?dict=Fruit", clip.path)
        }
    }

    @Test fun liveDictionaryWithPicturesAndRecordings() {
        val endpoint = System.getenv("MDICT_TEST_ENDPOINT")
        val tokenFile = System.getenv("MDICT_TEST_TOKEN_FILE")
        assumeTrue(!endpoint.isNullOrBlank() && !tokenFile.isNullOrBlank())
        val real = DictionaryApi(serverUrl(endpoint!!), File(tokenFile!!).readText().trim())
        runBlocking {
            assertTrue(real.sources().any { it.name == "CALD4" })
            val suggestion = real.suggestions("appl", "CALD4").first { it.word == "apple" }
            assertEquals("CALD4", suggestion.dictionary)
            assertTrue(suggestion.meaning.contains("fruit"))
            val apple = real.lookup(Term("apple", "CALD4")).single()
            assertTrue(apple.text.contains("fruit"))
            assertTrue(real.image(apple.images.first()).size > 1000)
            assertTrue(real.recording(apple.audio.first()).size > 500)
            val all = real.lookup(Term("apple"))
            assertTrue(all.size > 1)
            val reversed = all.take(2).map { it.name }.reversed()
            assertEquals(reversed, real.lookup(Term("apple"), reversed).map { it.name })
            val first = real.suggestions("appl", "", reversed).first { it.word == "apple" }
            assertEquals(reversed.first(), first.dictionary)
            assertTrue(first.meaning.isNotBlank())
        }
    }
}
