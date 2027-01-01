package io.github.litao91.mdict

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Only the last successful connection may be restored. Libraries are per server. */
class LibraryStore(context: Context, file: String = "library") {
    private val prefs = context.getSharedPreferences(file, Context.MODE_PRIVATE)
    val endpoint get() = prefs.getString("endpoint", null) ?: "http://192.168.31.3:5900/"
    val hasToken get() = prefs.contains("credential")
    var textSize: Int
        get() = prefs.getInt("textSize", 18).coerceIn(14, 26)
        set(value) = prefs.edit().putInt("textSize", value).apply()

    fun dictionary(server: String) = prefs.getString("dictionary:$server", "").orEmpty()
    fun setDictionary(server: String, name: String) =
        prefs.edit().putString("dictionary:$server", name).apply()

    fun order(server: String) = try {
        ReaderJson.order(prefs.getString("order:$server", null) ?: "[]")
    } catch (_: RuntimeException) {
        emptyList()
    }

    fun setOrder(server: String, choices: List<Choice>) {
        val value = if (choices.isEmpty()) null else ReaderJson.encodeOrder(choices)
        prefs.edit().putString("order:$server", value).apply()
    }

    fun saved(server: String) = try {
        ReaderJson.terms(prefs.getString("saved:$server", null) ?: "[]")
    } catch (_: RuntimeException) {
        emptyList()
    }

    fun setSaved(server: String, words: List<Term>) =
        prefs.edit().putString("saved:$server", ReaderJson.encodeTerms(words)).apply()

    fun forget() {
        prefs.edit().remove("credential").apply()
    }

    private fun key(create: Boolean): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val alias = "mdict.connection.v1"
        (store.getKey(alias, null) as? SecretKey)?.let { return it }
        check(create)
        val spec = KeyGenParameterSpec.Builder(
            alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        ).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            .apply { init(spec) }.generateKey()
    }

    // Keystore operations run on the IO dispatcher. Include the exact server URL
    // as authenticated data so a changed address can never receive a saved token.
    fun encrypt(server: String, token: String): String {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key(create = true))
        cipher.updateAAD(server.toByteArray())
        val sealed = cipher.doFinal(token.toByteArray())
        return Base64.encodeToString(cipher.iv + sealed, Base64.NO_WRAP)
    }

    fun restore(server: String): String {
        val data = Base64.decode(checkNotNull(prefs.getString("credential", null)), Base64.NO_WRAP)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key(create = false), GCMParameterSpec(128, data, 0, 12))
        cipher.updateAAD(server.toByteArray())
        return cipher.doFinal(data, 12, data.size - 12).toString(Charsets.UTF_8)
    }

    fun setConnection(server: String, encrypted: String?) {
        prefs.edit().putString("endpoint", server).putString("credential", encrypted).apply()
    }
}
