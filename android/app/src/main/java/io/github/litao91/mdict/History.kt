package io.github.litao91.mdict

/** A lookup reached from a definition can return to its original term and source. */
class History {
    private val items = mutableListOf<Term>()
    private var cursor = -1
    val current: Term? get() = items.getOrNull(cursor)
    val hasPrevious: Boolean get() = cursor > 0
    val hasNext: Boolean get() = cursor + 1 < items.size

    fun clear() {
        items.clear()
        cursor = -1
    }

    fun open(term: Term) {
        if (current == term) return
        items.subList(cursor + 1, items.size).clear()
        items.add(term)
        if (items.size > 60) items.removeAt(0)
        cursor = items.lastIndex
    }

    fun previous(): Term? = if (hasPrevious) items[--cursor] else null
    fun next(): Term? = if (hasNext) items[++cursor] else null
}
