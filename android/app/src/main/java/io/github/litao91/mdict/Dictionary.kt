package io.github.litao91.mdict

import com.google.gson.JsonArray
import com.google.gson.JsonObject
import com.google.gson.JsonParser
import java.text.BreakIterator
import java.util.Locale

data class Source(val name: String, val entries: Long)
data class Catalog(val sources: List<Source>, val orderedLookup: Boolean)
data class Suggestion(val word: String, val dictionary: String = "", val meaning: String = "")
data class Choice(val name: String, val enabled: Boolean = true)

fun dictionaryChoices(sources: List<Source>, saved: List<Choice>): List<Choice> {
    val remaining = sources.mapTo(linkedSetOf()) { it.name }
    val known = saved.filter { remaining.remove(it.name) }
    if (known.none { it.enabled }) return sources.map { Choice(it.name) }
    // Respect a chosen subset even when new books appear on this server.
    val includeNew = saved.all { it.enabled }
    return known + remaining.map { Choice(it, includeNew) }
}

fun lookupOrder(sources: List<Source>, choices: List<Choice>): List<String> {
    val selected = choices.filter { it.enabled }.map { it.name }
    return if (selected == sources.map { it.name }) emptyList() else selected
}

data class Term(val word: String, val dictionary: String = "") {
    val sourceName: String get() = dictionary.ifEmpty { "All dictionaries" }
}
data class Resource(val dictionary: String, val path: String, val label: String)
data class Run(val text: String, val bold: Boolean, val italic: Boolean, val link: String?)
data class Section(
    val name: String,
    val pronunciation: String,
    val part: String,
    val runs: List<Run>,
    val images: List<Resource>,
    val audio: List<Resource>,
) {
    val text get() = runs.joinToString("") { it.text }
}

object ReaderJson {
    private fun JsonObject.text(name: String) =
        get(name)?.takeIf { it.isJsonPrimitive }?.asString.orEmpty()

    private fun JsonObject.array(name: String) =
        get(name)?.takeIf { it.isJsonArray }?.asJsonArray ?: JsonArray()

    fun catalog(json: String): Catalog {
        val root = JsonParser.parseString(json).asJsonObject
        require(root["dictionaries"]?.isJsonArray == true)
        val sources = root.array("dictionaries").map {
            val d = it.asJsonObject
            Source(d.text("name"), d.text("entries").toLongOrNull() ?: 0)
        }.filter { it.name.isNotBlank() }.distinctBy { it.name }
        return Catalog(sources, root.text("ordered_lookup").toBoolean())
    }

    fun encodeOrder(choices: List<Choice>) = JsonArray().apply {
        choices.forEach { choice ->
            add(JsonObject().apply {
                addProperty("name", choice.name)
                addProperty("enabled", choice.enabled)
            })
        }
    }.toString()

    fun order(json: String): List<Choice> = JsonParser.parseString(json).asJsonArray.map {
        val choice = it.asJsonObject
        Choice(choice.text("name"), choice.text("enabled").toBooleanStrict())
    }

    fun suggestions(json: String): List<Suggestion> {
        val root = JsonParser.parseString(json).asJsonObject
        val key = if (root.has("suggestions")) "suggestions" else "words"
        require(root[key]?.isJsonArray == true)
        val previews = root["previews"]?.takeIf { it.isJsonObject }?.asJsonObject
        return root.array(key).map { it.asString }.filter { it.isNotBlank() }.distinct().map { word ->
            val preview = previews?.get(word)?.takeIf { it.isJsonObject }?.asJsonObject
            Suggestion(word, preview?.text("dictionary").orEmpty(), preview?.text("text")?.trim().orEmpty())
        }
    }

    fun sections(json: String): List<Section> = JsonParser.parseString(json).asJsonArray.map {
        val section = it.asJsonObject
        val name = section.text("name")
        fun resources(key: String) = section.array(key).map { item ->
            val media = item.asJsonObject
            Resource(name, media.text("path"), media.text("label").trim())
        }.filter { it.path.isNotBlank() }.distinctBy { it.path }

        val runs = section.array("runs").map { item ->
            val r = item.asJsonObject
            Run(r.text("text"), r.text("bold").toBoolean(), r.text("italic").toBoolean(),
                r.text("link").takeIf(String::isNotBlank))
        }.filter { it.text.isNotEmpty() }
        Section(name, section.text("pronunciation").trim(), section.text("part").trim(),
            runs, resources("images"), resources("audio"))
    }.filter { it.name.isNotBlank() && (it.runs.isNotEmpty() || it.audio.isNotEmpty() || it.images.isNotEmpty()) }

    // Stable field names also make collections readable after an app update.
    fun encodeTerms(terms: List<Term>) = JsonArray().apply {
        terms.forEach { term ->
            add(JsonObject().apply {
                addProperty("word", term.word)
                addProperty("dictionary", term.dictionary)
            })
        }
    }.toString()

    fun terms(json: String): List<Term> = JsonParser.parseString(json).asJsonArray.map {
        val entry = it.asJsonObject
        Term(entry.text("word"), entry.text("dictionary"))
    }.filter { it.word.isNotBlank() }.distinct()
}

fun recordingLabels(audio: List<Resource>): List<String> {
    val counts = mutableMapOf<String, Int>()
    return audio.mapIndexed { i, clip ->
        val file = clip.path.lowercase(Locale.ROOT)
        val words = file.split('/', '.', '_', '-')
        val cambridge = clip.dictionary == "CALD4" && file.endsWith(".spx")
        val region = when {
            "uk" in words || "gb" in words || (cambridge && file.startsWith("uk")) -> "UK"
            "us" in words || cambridge -> "US"
            else -> null
        }
        if (region == null) {
            clip.label.takeUnless { it.isBlank() || it.equals("audio", true) }
                ?: if (audio.size == 1) "Play" else "Clip " + (i + 1)
        } else {
            val index = counts.getOrDefault(region, 0) + 1
            counts[region] = index
            if (index == 1) region else "$region $index"
        }
    }
}

fun wordAt(text: String, offset: Int): String? {
    if (offset !in text.indices) return null
    val boundary = BreakIterator.getWordInstance(Locale.getDefault())
    boundary.setText(text)
    val start = boundary.preceding(offset + 1)
    val end = boundary.following(offset)
    if (start < 0 || end <= start) return null
    return text.substring(start, end).takeIf { word -> word.any { it.isLetterOrDigit() } }
}

fun plainDefinition(term: Term, sections: List<Section>): String = buildString {
    append(term.word)
    sections.filter { it.runs.isNotEmpty() }.forEach { section ->
        append("\n\n").append(section.name)
        if (section.pronunciation.isNotBlank()) append(" /").append(section.pronunciation).append('/')
        if (section.part.isNotBlank()) append("  ").append(section.part)
        append('\n').append(section.text.trim())
    }
}

fun List<Term>.withRecent(term: Term): List<Term> =
    (listOf(term) + filterNot { it == term }).take(40)
