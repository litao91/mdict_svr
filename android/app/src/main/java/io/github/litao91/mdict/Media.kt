package io.github.litao91.mdict

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioAttributes
import android.media.MediaDataSource
import android.media.MediaPlayer
import android.util.LruCache
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.IOException

/** Never persist protected dictionary material on shared storage. */
class Illustrations {
    private val cache = object : LruCache<Pair<Resource, Boolean>, Bitmap>(16 * 1024 * 1024) {
        override fun sizeOf(key: Pair<Resource, Boolean>, value: Bitmap) = value.allocationByteCount
    }

    suspend fun load(api: DictionaryApi, image: Resource, fullSize: Boolean): Bitmap {
        val key = image to fullSize
        cache.get(key)?.let { return it }
        val bytes = api.image(image)
        val bitmap = withContext(Dispatchers.Default) {
            val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
            val longest = maxOf(options.outWidth, options.outHeight)
            if (longest <= 0) throw IOException("Unreadable picture")
            val limit = if (fullSize) 2048 else 512
            while (longest / options.inSampleSize.coerceAtLeast(1) > limit) {
                options.inSampleSize = options.inSampleSize.coerceAtLeast(1) * 2
            }
            options.inJustDecodeBounds = false
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
                ?: throw IOException("Unreadable picture")
        }
        cache.put(key, bitmap)
        return bitmap
    }

    fun clear() = cache.evictAll()
}

private class Clip(private val bytes: ByteArray) : MediaDataSource() {
    override fun getSize() = bytes.size.toLong()
    override fun close() = Unit

    override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
        if (position < 0 || position >= bytes.size) return -1
        val start = position.toInt()
        val count = minOf(bytes.size - start, size)
        bytes.copyInto(buffer, offset, start, start + count)
        return count
    }
}

/** Decode from memory so media players never receive an endpoint or bearer token. */
class PronunciationPlayer {
    private var current: MediaPlayer? = null

    fun stop() {
        val player = current
        current = null
        player?.release()
    }

    fun play(bytes: ByteArray, started: () -> Unit, finished: () -> Unit, failed: () -> Unit) {
        stop()
        val player = MediaPlayer()
        current = player

        fun onFailure() {
            if (current === player) {
                stop()
                failed()
            }
        }

        try {
            player.setAudioAttributes(AudioAttributes.Builder()
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .setUsage(AudioAttributes.USAGE_MEDIA).build())
            player.setOnErrorListener { _, _, _ -> onFailure(); true }
            player.setOnCompletionListener {
                if (it === current) {
                    stop()
                    finished()
                }
            }
            player.setOnPreparedListener {
                if (it === current) {
                    try {
                        it.start()
                        started()
                    } catch (_: IllegalStateException) {
                        onFailure()
                    }
                }
            }
            player.setDataSource(Clip(bytes))
            player.prepareAsync()
        } catch (_: Exception) {
            onFailure()
        }
    }
}
