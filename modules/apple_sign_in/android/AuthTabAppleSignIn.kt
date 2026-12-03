// Adapter: AppleSignIn contract → Apple's web sign-in in an Auth Tab (androidx.browser): a Custom
// Tab that closes when it reaches the https return URL and hands that URL to the app, so no
// verified App Link is needed. Needs a browser with Auth Tab support (current Chrome). No logic
// beyond reading Apple's result parameters.
package dev.realnative.nm.apple_sign_in

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.ActivityResultLauncher
import androidx.browser.auth.AuthTabIntent
import androidx.browser.customtabs.CustomTabsClient
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import android.content.Intent
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.suspendCancellableCoroutine
import uniffi.apple_sign_in.AppleCredential
import uniffi.apple_sign_in.AppleSignIn
import uniffi.apple_sign_in.AppleSignInException
import uniffi.apple_sign_in.AppleSignInRequest
import java.security.SecureRandom
import kotlin.coroutines.resume

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberAppleSignIn(): AppleSignIn {
    val context = LocalContext.current
    val adapter = remember { AuthTabAppleSignIn(context.applicationContext) }
    val launcher = rememberLauncherForActivityResult(AuthTabIntent.AuthenticateUserResultContract()) {
        adapter.onResult(it)
    }
    DisposableEffect(context, launcher) {
        adapter.activity = context.activity()
        adapter.launcher = launcher
        onDispose {
            adapter.activity = null
            adapter.launcher = null
        }
    }
    return adapter
}

private fun Context.activity(): Activity? {
    var c: Context? = this
    while (c is ContextWrapper) {
        if (c is Activity) return c
        c = c.baseContext
    }
    return null
}

class AuthTabAppleSignIn internal constructor(private val context: Context) : AppleSignIn {
    // Main thread only.
    internal var activity: Activity? = null
    internal var launcher: ActivityResultLauncher<Intent>? = null
    private var pending: CancellableContinuation<Uri>? = null

    internal fun onResult(result: AuthTabIntent.AuthResult) {
        val cont = pending ?: return
        pending = null
        when (result.resultCode) {
            AuthTabIntent.RESULT_OK -> cont.resume(result.resultUri ?: Uri.EMPTY)
            AuthTabIntent.RESULT_CANCELED -> cont.resumeWith(Result.failure(AppleSignInException.Cancelled()))
            else -> cont.resumeWith(Result.failure(AppleSignInException.Platform("Auth Tab result ${result.resultCode}")))
        }
    }

    override suspend fun signIn(request: AppleSignInRequest): AppleCredential {
        val web = request.web ?: throw AppleSignInException.Unavailable("no web sign-in setup (request.web) for Android")
        if (request.requestNameAndEmail && web.returnUrl == null) {
            throw AppleSignInException.Platform("name and e-mail need web.returnUrl (Apple posts them to the server)")
        }
        val launcher = launcher ?: throw AppleSignInException.Unavailable("no activity to show sign-in in")
        val browser = CustomTabsClient.getPackageName(context, null)
        if (browser == null || !CustomTabsClient.isAuthTabSupported(context, browser)) {
            throw AppleSignInException.Unavailable("no browser with Auth Tab support")
        }
        val returnUri = Uri.parse(web.returnUrl ?: web.redirectUri)
        val state = ByteArray(16).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }
        val authorize = Uri.parse("https://appleid.apple.com/auth/authorize").buildUpon()
            .appendQueryParameter("client_id", web.servicesId)
            .appendQueryParameter("redirect_uri", web.redirectUri)
            .appendQueryParameter("response_type", "code id_token")
            .appendQueryParameter("response_mode", if (request.requestNameAndEmail) "form_post" else "fragment")
            .appendQueryParameter("state", state)
            .apply {
                if (request.requestNameAndEmail) appendQueryParameter("scope", "name email")
                request.nonce?.let { appendQueryParameter("nonce", it) }
            }
            .build()
        val result: Uri = suspendCancellableCoroutine { cont ->
            if (pending != null) {
                cont.resumeWith(Result.failure(AppleSignInException.Platform("sign-in is already open")))
                return@suspendCancellableCoroutine
            }
            pending = cont
            cont.invokeOnCancellation { if (pending === cont) pending = null }
            AuthTabIntent.Builder().build()
                .launch(launcher, authorize, returnUri.host ?: "", returnUri.path ?: "/")
        }
        // Apple's result: after `#` (fragment mode) or as query parameters (set by the server).
        val params = Uri.parse("?" + (result.encodedFragment ?: result.encodedQuery ?: ""))
        params.getQueryParameter("error")?.let {
            if (it == "user_cancelled_authorize") throw AppleSignInException.Cancelled()
            throw AppleSignInException.Platform(it)
        }
        if (params.getQueryParameter("state") != state) throw AppleSignInException.Platform("state does not match")
        val token = params.getQueryParameter("id_token") ?: throw AppleSignInException.Platform("no identity token")
        // `user` (first sign-in with name and e-mail): {"name":{"firstName","lastName"},"email"}.
        val user = params.getQueryParameter("user")?.let { runCatching { org.json.JSONObject(it) }.getOrNull() }
        val name = user?.optJSONObject("name")
        return AppleCredential(
            idToken = token,
            authorizationCode = params.getQueryParameter("code"),
            userId = null,
            email = user?.optString("email")?.ifEmpty { null },
            givenName = name?.optString("firstName")?.ifEmpty { null },
            familyName = name?.optString("lastName")?.ifEmpty { null },
        )
    }
}
