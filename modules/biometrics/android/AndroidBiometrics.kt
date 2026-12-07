// Adapter: Biometrics contract → androidx.biometric (`BiometricPrompt` through an authentication
// launcher, `BiometricManager`) and Android Keystore keys bound to user authentication. No logic.
package dev.realnative.nm.biometrics

import android.app.KeyguardManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.security.keystore.UserNotAuthenticatedException
import android.util.Base64
import androidx.biometric.AuthenticationRequest
import androidx.biometric.AuthenticationRequest.Biometric.Fallback
import androidx.biometric.AuthenticationRequest.Biometric.Strength as AndroidStrength
import androidx.biometric.AuthenticationResult
import androidx.biometric.AuthenticationResultCallback
import androidx.biometric.AuthenticationResultLauncher
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_STRONG
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_WEAK
import androidx.biometric.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import androidx.biometric.BiometricPrompt
import androidx.biometric.compose.rememberAuthenticationLauncher
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.biometrics.Access
import uniffi.biometrics.AuthMethod
import uniffi.biometrics.BiometricException
import uniffi.biometrics.BiometricStatus
import uniffi.biometrics.Biometrics
import uniffi.biometrics.BiometryKind
import uniffi.biometrics.Prompt
import uniffi.biometrics.SecurityLevel
import uniffi.biometrics.Strength
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.SecureRandom
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.security.spec.MGF1ParameterSpec
import java.security.spec.X509EncodedKeySpec
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.OAEPParameterSpec
import javax.crypto.spec.PSource
import javax.crypto.spec.SecretKeySpec

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberBiometrics(): Biometrics {
    val context = LocalContext.current
    val biometrics = remember { AndroidBiometrics(context.applicationContext) }
    val launcher = rememberAuthenticationLauncher(object : AuthenticationResultCallback {
        override fun onAuthResult(result: AuthenticationResult) = biometrics.onResult(result)
    })
    DisposableEffect(biometrics, launcher) {
        biometrics.launcher = launcher
        onDispose {
            biometrics.launcher = null
            biometrics.onResult(null)
        }
    }
    return biometrics
}

class AndroidBiometrics internal constructor(private val context: Context) : Biometrics {
    // Main thread only.
    internal var launcher: AuthenticationResultLauncher? = null
    private var pending: CompletableDeferred<AuthenticationResult?>? = null
    private var cancelled = false
    private var cancelOption: Fallback.CustomOption? = null

    private val manager = BiometricManager.from(context)
    private val keyStore: KeyStore by lazy { KeyStore.getInstance("AndroidKeyStore").apply { load(null) } }
    private val prefs = context.getSharedPreferences("realnative.biometrics", Context.MODE_PRIVATE)

    internal fun onResult(result: AuthenticationResult?) {
        pending?.complete(result)
        pending = null
    }

    // ---- Authentication

    override suspend fun status(): BiometricStatus {
        val weak = manager.canAuthenticate(BIOMETRIC_WEAK)
        val strong = manager.canAuthenticate(BIOMETRIC_STRONG)
        val keyguard = context.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
        val pm = context.packageManager
        val kinds = buildList {
            if (pm.hasSystemFeature(PackageManager.FEATURE_FINGERPRINT)) add(BiometryKind.FINGERPRINT)
            if (Build.VERSION.SDK_INT >= 29 && pm.hasSystemFeature(PackageManager.FEATURE_FACE)) add(BiometryKind.FACE)
            if (Build.VERSION.SDK_INT >= 29 && pm.hasSystemFeature(PackageManager.FEATURE_IRIS)) add(BiometryKind.IRIS)
        }
        // HW_UNAVAILABLE: there, but not usable right now.
        val noHardware = weak == BiometricManager.BIOMETRIC_ERROR_NO_HARDWARE ||
            weak == BiometricManager.BIOMETRIC_ERROR_UNSUPPORTED
        val enrolled = weak == BiometricManager.BIOMETRIC_SUCCESS
        val secure = keyguard.isDeviceSecure
        return BiometricStatus(
            hasHardware = !noHardware,
            enrolled = enrolled,
            kinds = kinds,
            level = when {
                strong == BiometricManager.BIOMETRIC_SUCCESS -> SecurityLevel.BIOMETRIC_STRONG
                enrolled -> SecurityLevel.BIOMETRIC_WEAK
                secure -> SecurityLevel.DEVICE_CREDENTIAL
                else -> SecurityLevel.NONE
            },
            deviceCredentialSet = secure,
        )
    }

    override suspend fun authenticate(prompt: Prompt): AuthMethod {
        val strength = if (prompt.strength == Strength.STRONG) AndroidStrength.Class3() else AndroidStrength.Class2
        return method(show(request(prompt, strength, prompt.allowDeviceCredential)))
    }

    override suspend fun cancel() = withContext(Dispatchers.Main) {
        if (pending != null) {
            cancelled = true
            launcher?.cancel()
        }
        Unit
    }

    private fun method(s: AuthenticationResult.Success) = when (s.authType) {
        BiometricPrompt.AUTHENTICATION_RESULT_TYPE_BIOMETRIC -> AuthMethod.BIOMETRIC
        BiometricPrompt.AUTHENTICATION_RESULT_TYPE_DEVICE_CREDENTIAL -> AuthMethod.DEVICE_CREDENTIAL
        else -> AuthMethod.UNKNOWN
    }

    /**
     * The prompt for `p`. Fallbacks in order: the passcode, the cancel label, the fallback label;
     * before Android 16 QPR2 only the first one shows (as the negative button).
     */
    private fun request(p: Prompt, strength: AndroidStrength, deviceCredential: Boolean): AuthenticationRequest {
        val cancel = p.cancelLabel?.let { Fallback.CustomOption(it) }
        cancelOption = cancel
        val fallbacks = listOfNotNull(
            Fallback.DeviceCredential.takeIf { deviceCredential },
            cancel,
            p.fallbackLabel?.let { Fallback.CustomOption(it, Fallback.ICON_TYPE_PASSWORD) },
        )
        return AuthenticationRequest.Biometric.Builder(p.title, *fallbacks.toTypedArray())
            .setSubtitle(p.subtitle)
            .setContent(p.description?.let { AuthenticationRequest.BodyContent.PlainText(it) })
            .setIsConfirmationRequired(p.requireConfirmation)
            .setMinStrength(strength)
            .build()
    }

    /** Shows the prompt; the success, or the failure as the contract's error. */
    private suspend fun show(request: AuthenticationRequest): AuthenticationResult.Success = withContext(Dispatchers.Main) {
        val l = launcher ?: throw BiometricException.NotAvailable()
        if (pending != null) throw BiometricException.Platform("another prompt is open")
        val wait = CompletableDeferred<AuthenticationResult?>()
        pending = wait
        cancelled = false
        try {
            l.launch(request)
            when (val r = wait.await()) {
                is AuthenticationResult.Success -> r
                is AuthenticationResult.Error -> throw error(r.errorCode, r.errString.toString())
                is AuthenticationResult.CustomFallbackSelected ->
                    throw if (r.fallback === cancelOption) BiometricException.UserCancel() else BiometricException.UserFallback()
                // The UI went away.
                else -> throw BiometricException.SystemCancel()
            }
        } catch (e: kotlinx.coroutines.CancellationException) {
            l.cancel()
            throw e
        } finally {
            if (pending === wait) pending = null
        }
    }

    private fun error(code: Int, text: String): BiometricException = when (code) {
        BiometricPrompt.ERROR_USER_CANCELED, BiometricPrompt.ERROR_NEGATIVE_BUTTON -> BiometricException.UserCancel()
        BiometricPrompt.ERROR_CANCELED -> if (cancelled) BiometricException.AppCancel() else BiometricException.SystemCancel()
        BiometricPrompt.ERROR_HW_UNAVAILABLE, BiometricPrompt.ERROR_HW_NOT_PRESENT,
        BiometricPrompt.ERROR_SECURITY_UPDATE_REQUIRED -> BiometricException.NotAvailable()
        BiometricPrompt.ERROR_NO_BIOMETRICS -> BiometricException.NotEnrolled()
        BiometricPrompt.ERROR_NO_DEVICE_CREDENTIAL -> BiometricException.PasscodeNotSet()
        BiometricPrompt.ERROR_LOCKOUT -> BiometricException.Lockout(false)
        BiometricPrompt.ERROR_LOCKOUT_PERMANENT -> BiometricException.Lockout(true)
        BiometricPrompt.ERROR_TIMEOUT -> BiometricException.Timeout()
        BiometricPrompt.ERROR_UNABLE_TO_PROCESS -> BiometricException.UnableToProcess()
        BiometricPrompt.ERROR_NO_SPACE -> BiometricException.NoSpace()
        else -> if (cancelled) BiometricException.AppCancel() else BiometricException.Platform("$code: $text")
    }

    // ---- Keys bound to authentication

    /**
     * Android 11+: every use needs a prompt (strong biometrics, or also the passcode). Android 7–10
     * cannot take the passcode for one use: with the passcode allowed the key opens for a few
     * seconds after a prompt instead.
     */
    private fun KeyGenParameterSpec.Builder.bound(access: Access) = apply {
        setUserAuthenticationRequired(true)
        setInvalidatedByBiometricEnrollment(access.invalidateOnNewBiometrics)
        if (Build.VERSION.SDK_INT >= 30) {
            val types = KeyProperties.AUTH_BIOMETRIC_STRONG or (if (access.allowDeviceCredential) KeyProperties.AUTH_DEVICE_CREDENTIAL else 0)
            setUserAuthenticationParameters(0, types)
        } else if (access.allowDeviceCredential) {
            @Suppress("DEPRECATION")
            setUserAuthenticationValidityDurationSeconds(TIME_BOUND_SECONDS)
        }
    }

    /** Key generation fails without a screen lock, or (per-use keys) without enrolled biometrics. */
    private inline fun <T> generating(body: () -> T): T = try {
        body()
    } catch (e: Exception) {
        val keyguard = context.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
        throw when {
            !keyguard.isDeviceSecure -> BiometricException.PasscodeNotSet()
            manager.canAuthenticate(BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED -> BiometricException.NotEnrolled()
            else -> BiometricException.Platform(e.toString())
        }
    }

    /**
     * Runs `use` with an operation initialized by `init`, after the prompt. Android 11+, and keys
     * without the passcode: per use, the operation goes into the prompt as its crypto object.
     * Android 7–10 with the passcode: a time-bound key, initialized after a prompt without one.
     */
    private suspend fun <T> withAuthorized(
        alias: String,
        prompt: Prompt,
        init: () -> BiometricPrompt.CryptoObject,
        use: (BiometricPrompt.CryptoObject) -> T,
        onInvalidated: () -> Unit,
    ): T {
        val credential = keyAllowsCredential(alias)
        val initialized = {
            try {
                init()
            } catch (e: KeyPermanentlyInvalidatedException) {
                onInvalidated()
                throw BiometricException.KeyInvalidated()
            }
        }
        if (credential && Build.VERSION.SDK_INT < 30) {
            // Class 3 with the passcode is not offered on Android 9–10.
            show(request(prompt, AndroidStrength.Class2, deviceCredential = true))
            val crypto = try {
                initialized()
            } catch (e: UserNotAuthenticatedException) {
                // A weak biometric does not open the key.
                throw BiometricException.AuthenticationFailed()
            }
            return withContext(Dispatchers.Default) { use(crypto) }
        }
        val crypto = initialized()
        val ok = show(request(prompt, AndroidStrength.Class3(crypto), credential))
        return withContext(Dispatchers.Default) { use(ok.crypto ?: crypto) }
    }

    /** Whether the key also accepts the passcode: recorded when it was made. */
    private fun keyAllowsCredential(alias: String) = prefs.getBoolean("c.$alias", false)

    private fun deleteEntry(alias: String) {
        if (keyStore.containsAlias(alias)) keyStore.deleteEntry(alias)
        prefs.edit().remove("c.$alias").apply()
    }

    // ---- Secrets: an RSA key pair per secret (encrypting needs no prompt), wrapping an AES key

    private fun secretAlias(key: String) = "realnative.biometrics.secret.$key"

    private val oaep = OAEPParameterSpec("SHA-256", "MGF1", MGF1ParameterSpec.SHA1, PSource.PSpecified.DEFAULT)

    override suspend fun setSecret(key: String, value: String, access: Access) = withContext(Dispatchers.Default) {
        val alias = secretAlias(key)
        deleteEntry(alias)
        prefs.edit().remove("s.$key").apply()
        val pair = generating {
            KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_RSA, "AndroidKeyStore").run {
                initialize(
                    KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_DECRYPT)
                        .setKeySize(2048)
                        .setDigests(KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_SHA1)
                        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_RSA_OAEP)
                        .bound(access)
                        .build(),
                )
                generateKeyPair()
            }
        }
        // Encrypt with a software copy of the public key: the Keystore one is bound like the pair.
        val public = java.security.KeyFactory.getInstance("RSA").generatePublic(X509EncodedKeySpec(pair.public.encoded))
        val aes = ByteArray(32).also { SecureRandom().nextBytes(it) }
        val wrapped = Cipher.getInstance("RSA/ECB/OAEPPadding").run {
            init(Cipher.ENCRYPT_MODE, public, oaep)
            doFinal(aes)
        }
        val gcm = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, SecretKeySpec(aes, "AES")) }
        val sealed = gcm.doFinal(value.toByteArray(Charsets.UTF_8))
        val blob = byteArrayOf((wrapped.size shr 8).toByte(), wrapped.size.toByte()) + wrapped + gcm.iv + sealed
        prefs.edit()
            .putString("s.$key", Base64.encodeToString(blob, Base64.NO_WRAP))
            .putBoolean("c.$alias", access.allowDeviceCredential)
            .apply()
    }

    override suspend fun getSecret(key: String, prompt: Prompt): String? {
        val blob = prefs.getString("s.$key", null)?.let { Base64.decode(it, Base64.NO_WRAP) } ?: return null
        val alias = secretAlias(key)
        val n = ((blob[0].toInt() and 0xff) shl 8) or (blob[1].toInt() and 0xff)
        val wrapped = blob.copyOfRange(2, 2 + n)
        val iv = blob.copyOfRange(2 + n, 2 + n + 12)
        val sealed = blob.copyOfRange(2 + n + 12, blob.size)
        val private = keyStore.getKey(alias, null) as? PrivateKey ?: run {
            prefs.edit().remove("s.$key").apply()
            throw BiometricException.KeyInvalidated()
        }
        return withAuthorized(
            alias, prompt,
            init = {
                BiometricPrompt.CryptoObject(Cipher.getInstance("RSA/ECB/OAEPPadding").apply { init(Cipher.DECRYPT_MODE, private, oaep) })
            },
            use = { c ->
                val aes = c.cipher!!.doFinal(wrapped)
                val gcm = Cipher.getInstance("AES/GCM/NoPadding").apply {
                    init(Cipher.DECRYPT_MODE, SecretKeySpec(aes, "AES"), GCMParameterSpec(128, iv))
                }
                String(gcm.doFinal(sealed), Charsets.UTF_8)
            },
            onInvalidated = {
                deleteEntry(alias)
                prefs.edit().remove("s.$key").apply()
            },
        )
    }

    override suspend fun hasSecret(key: String): Boolean = prefs.contains("s.$key")

    override suspend fun deleteSecret(key: String) = withContext(Dispatchers.Default) {
        deleteEntry(secretAlias(key))
        prefs.edit().remove("s.$key").apply()
    }

    // ---- Signing keys: ECDSA P-256

    private fun keyAlias(alias: String) = "realnative.biometrics.key.$alias"

    override suspend fun createKey(alias: String, access: Access): ByteArray = withContext(Dispatchers.Default) {
        val a = keyAlias(alias)
        deleteEntry(a)
        val pair = generating {
            KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore").run {
                initialize(
                    KeyGenParameterSpec.Builder(a, KeyProperties.PURPOSE_SIGN)
                        .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
                        .setDigests(KeyProperties.DIGEST_SHA256)
                        .bound(access)
                        .build(),
                )
                generateKeyPair()
            }
        }
        prefs.edit().putBoolean("c.$a", access.allowDeviceCredential).apply()
        pair.public.encoded
    }

    override suspend fun publicKey(alias: String): ByteArray? = withContext(Dispatchers.Default) {
        keyStore.getCertificate(keyAlias(alias))?.publicKey?.encoded
    }

    override suspend fun deleteKey(alias: String) = withContext(Dispatchers.Default) { deleteEntry(keyAlias(alias)) }

    override suspend fun sign(alias: String, payload: ByteArray, prompt: Prompt): ByteArray {
        val a = keyAlias(alias)
        val private = keyStore.getKey(a, null) as? PrivateKey ?: throw BiometricException.KeyNotFound()
        return withAuthorized(
            a, prompt,
            init = { BiometricPrompt.CryptoObject(Signature.getInstance("SHA256withECDSA").apply { initSign(private) }) },
            use = { c -> c.signature!!.run { update(payload); sign() } },
            onInvalidated = { deleteEntry(a) },
        )
    }

    private companion object {
        const val TIME_BOUND_SECONDS = 5
    }
}
