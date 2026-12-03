// Adapter: GoogleSignIn contract → Credential Manager ("Sign in with Google" button flow). Needs
// Google Play services; the server checks the ID token's audience. No logic.
package dev.realnative.nm.google_sign_in

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.credentials.ClearCredentialStateRequest
import androidx.credentials.CredentialManager
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import androidx.credentials.exceptions.ClearCredentialException
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.exceptions.NoCredentialException
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import uniffi.google_sign_in.GoogleCredential
import uniffi.google_sign_in.GoogleSignIn
import uniffi.google_sign_in.GoogleSignInException
import uniffi.google_sign_in.GoogleSignInRequest

/** Factory used by the generated root composable (UI-scoped contract, ADR-0004). */
@Composable
fun rememberGoogleSignIn(): GoogleSignIn {
    val context = LocalContext.current
    val adapter = remember { CredentialManagerGoogleSignIn(context.applicationContext) }
    DisposableEffect(context) {
        adapter.activity = context.activity()
        onDispose { adapter.activity = null }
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

class CredentialManagerGoogleSignIn internal constructor(private val context: Context) : GoogleSignIn {
    // Main thread only.
    internal var activity: Activity? = null
    private val manager = CredentialManager.create(context)

    override suspend fun signIn(request: GoogleSignInRequest): GoogleCredential {
        val activity = activity ?: throw GoogleSignInException.Unavailable("no activity to show sign-in in")
        val option = GetSignInWithGoogleOption.Builder(request.serverClientId)
            .apply { request.nonce?.let { setNonce(it) } }
            .build()
        val result = try {
            manager.getCredential(activity, GetCredentialRequest.Builder().addCredentialOption(option).build())
        } catch (e: GetCredentialCancellationException) {
            throw GoogleSignInException.Cancelled()
        } catch (e: NoCredentialException) {
            throw GoogleSignInException.Unavailable(e.message ?: "no Google account on the device")
        } catch (e: GetCredentialException) {
            throw GoogleSignInException.Platform(e.message ?: e.type)
        }
        val c = result.credential
        if (c !is CustomCredential || c.type != GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL) {
            throw GoogleSignInException.Platform("unexpected credential ${c.type}")
        }
        val g = GoogleIdTokenCredential.createFrom(c.data)
        return GoogleCredential(
            idToken = g.idToken,
            email = g.id,
            displayName = g.displayName,
            givenName = g.givenName,
            familyName = g.familyName,
            pictureUrl = g.profilePictureUri?.toString(),
        )
    }

    override suspend fun signOut() {
        try {
            manager.clearCredentialState(ClearCredentialStateRequest())
        } catch (e: ClearCredentialException) {
            throw GoogleSignInException.Platform(e.message ?: e.type)
        }
    }
}
