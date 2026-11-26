// Adapters: AppPaths → app directories; SecureStorage → Tink AEAD with an Android Keystore master key,
// ciphertext in SharedPreferences. No logic.
package dev.realnative.nm.storage

import android.content.Context
import android.util.Base64
import com.google.crypto.tink.Aead
import com.google.crypto.tink.KeyTemplates
import com.google.crypto.tink.RegistryConfiguration
import com.google.crypto.tink.aead.AeadConfig
import com.google.crypto.tink.integration.android.AndroidKeysetManager
import uniffi.storage.AppPaths
import uniffi.storage.SecureStorage
import uniffi.storage.StorageException

class AndroidAppPaths(private val context: Context) : AppPaths {
    override fun dataDir(): String = context.filesDir.absolutePath
    override fun cacheDir(): String = context.cacheDir.absolutePath
}

class KeystoreSecureStorage(context: Context, name: String = "rn_secure") : SecureStorage {
    private val prefs = context.getSharedPreferences("${name}_values", Context.MODE_PRIVATE)
    private val aead: Aead by lazy {
        AeadConfig.register()
        AndroidKeysetManager.Builder()
            .withSharedPref(context, "${name}_keyset", "${name}_keyset_prefs")
            .withKeyTemplate(KeyTemplates.get("AES256_GCM"))
            .withMasterKeyUri("android-keystore://${name}_master")
            .build()
            .keysetHandle
            .getPrimitive(RegistryConfiguration.get(), Aead::class.java)
    }

    override fun get(key: String): String? = try {
        prefs.getString(key, null)?.let { String(aead.decrypt(Base64.decode(it, Base64.NO_WRAP), key.toByteArray())) }
    } catch (e: Exception) {
        throw StorageException.Platform("decrypt: $e")
    }

    override fun set(key: String, value: String) {
        try {
            val c = aead.encrypt(value.toByteArray(), key.toByteArray())
            prefs.edit().putString(key, Base64.encodeToString(c, Base64.NO_WRAP)).commit()
        } catch (e: Exception) {
            throw StorageException.Platform("encrypt: $e")
        }
    }

    override fun delete(key: String) {
        prefs.edit().remove(key).commit()
    }
}
