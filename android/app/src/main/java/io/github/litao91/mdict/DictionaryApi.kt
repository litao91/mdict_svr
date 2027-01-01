package io.github.litao91.mdict

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import okhttp3.Call
import okhttp3.Callback
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

class DictionaryError(val status: Int, override val message: String) : IOException(message)

fun serverUrl(input: String): HttpUrl {
    val raw = input.trim()
    val url = raw.toHttpUrlOrNull()
    require(url != null && url.username.isEmpty() && url.password.isEmpty() &&
        url.query == null && url.fragment == null && '\\' !in raw &&
        raw.none { it.isWhitespace() || it.isISOControl() }) {
        "Enter an HTTP or HTTPS server address without credentials or query parameters."
    }
    return if (url.encodedPath.endsWith('/')) url else url.newBuilder().addPathSegment("").build()
}

class DictionaryApi(val base: HttpUrl, private val token: String) {
    companion object {
        private val client = OkHttpClient.Builder()
            .connectTimeout(7, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .callTimeout(40, TimeUnit.SECONDS)
            .followRedirects(false).followSslRedirects(false).build()
    }

    init {
        require(token.length in 1..1024 && token.all { it.code in 33..126 }) {
            "Enter the access token from the server."
        }
    }

    private fun route(name: String) = base.newBuilder().addPathSegment(name)

    private var orderedLookup = false

    private fun HttpUrl.Builder.dictionary(name: String, order: List<String> = emptyList()) = apply {
        if (name.isNotEmpty()) addQueryParameter("dict", name)
        else order.forEach { addQueryParameter("dict", it) }
    }

    internal fun lookupUrl(term: Term, order: List<String> = emptyList()): HttpUrl = route("lookup")
        .addQueryParameter("word", term.word).dictionary(term.dictionary, order)
        .addQueryParameter("format", "reader").build()

    internal fun resourceUrl(media: Resource, transcode: Boolean = false): HttpUrl {
        val segments = media.path.replace('\\', '/').trimStart('/').split('/')
        if (media.dictionary.isBlank() || media.dictionary in setOf(".", "..") ||
            segments.any { it.isBlank() || it == "." || it == ".." }) {
            throw DictionaryError(400, "Invalid dictionary resource path.")
        }
        // Treat dictionary paths as data. They never determine the origin of a request.
        val url = if (transcode) route("transcode").dictionary(media.dictionary)
        else route("res").addPathSegment(media.dictionary)
        segments.forEach { url.addPathSegment(it) }
        return url.build()
    }

    private suspend fun get(url: HttpUrl, accept: String, limit: Long): ByteArray =
        suspendCancellableCoroutine { continuation ->
            val request = Request.Builder().url(url)
                .header("Authorization", "Bearer $token")
                .header("Accept", accept)
                .build()
            val call = client.newCall(request)
            continuation.invokeOnCancellation { call.cancel() }
            call.enqueue(object : Callback {
                override fun onFailure(call: Call, e: IOException) {
                    continuation.resumeWithException(e)
                }

                override fun onResponse(call: Call, response: Response) {
                    try {
                        val bytes = response.use { r ->
                            if (!r.isSuccessful) {
                                val reason = when (r.code) {
                                    401, 403 -> "The server rejected this token. Check it and try again."
                                    in 300..399 -> "Enter the final server address directly. Redirects are disabled."
                                    404 -> "The requested entry or resource was not found."
                                    501 -> "Audio conversion is unavailable on this server."
                                    503 -> "The server is unavailable. Try again shortly."
                                    else -> "The server returned HTTP " + r.code + "."
                                }
                                throw DictionaryError(r.code, reason)
                            }
                            val body = r.body ?: throw DictionaryError(0, "The server sent an empty response.")
                            val kind = body.contentType()
                            val valid = when (accept) {
                                "application/json" -> kind?.subtype == "json"
                                "audio/*" -> kind?.type == "audio" || kind?.subtype == "ogg"
                                else -> kind?.type == "image"
                            }
                            if (!valid) throw DictionaryError(0, "Unexpected response from the dictionary server.")
                            val source = body.source()
                            if (body.contentLength() > limit || source.request(limit + 1)) {
                                throw DictionaryError(0, "This dictionary response is too large.")
                            }
                            source.readByteArray()
                        }
                        continuation.resume(bytes)
                    } catch (e: Exception) {
                        continuation.resumeWithException(e)
                    }
                }
            })
        }

    private suspend fun <T> json(url: HttpUrl, parse: (String) -> T): T {
        val bytes = get(url, "application/json", 8L * 1024 * 1024)
        return withContext(Dispatchers.Default) {
            try {
                parse(bytes.toString(Charsets.UTF_8))
            } catch (_: RuntimeException) {
                throw DictionaryError(0, "This server did not return a valid MDict response.")
            }
        }
    }

    suspend fun sources(): List<Source> {
        val catalog = json(route("dicts").build(), ReaderJson::catalog)
        orderedLookup = catalog.orderedLookup
        return catalog.sources
    }

    suspend fun suggestions(prefix: String, dictionary: String, order: List<String> = emptyList()): List<Suggestion> {
        // Older servers accept only one dict parameter per request.
        if (!orderedLookup && dictionary.isEmpty() && order.size > 1) {
            val words = linkedMapOf<String, Suggestion>()
            for (name in order) {
                for (item in suggestions(prefix, name)) words.getOrPut(item.word) { item }
                if (words.size >= 30) break
            }
            val result = words.values.take(30)
            return if ('*' in prefix || '?' in prefix) result else result.sortedBy { it.word }
        }
        return json(
            route("suggest").addQueryParameter("q", prefix).dictionary(dictionary, order)
                .addQueryParameter("limit", "30").addQueryParameter("preview", "true").build(), ReaderJson::suggestions
        )
    }

    suspend fun lookup(term: Term, order: List<String> = emptyList()): List<Section> {
        if (!orderedLookup && term.dictionary.isEmpty() && order.size > 1) {
            return order.flatMap { name ->
                try {
                    lookup(term.copy(dictionary = name))
                } catch (e: DictionaryError) {
                    if (e.status != 404) throw e
                    emptyList()
                }
            }
        }
        return json(lookupUrl(term, order), ReaderJson::sections)
    }
    suspend fun image(media: Resource) = get(resourceUrl(media), "image/*", 12L * 1024 * 1024)
    suspend fun recording(media: Resource, transcode: Boolean = false) =
        get(resourceUrl(media, transcode), "audio/*", 16L * 1024 * 1024)
}
