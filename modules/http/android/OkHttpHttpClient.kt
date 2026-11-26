// Adapter: HttpClient contract → OkHttp (with a disk cache). No logic: one request, raw response.
package dev.realnative.nm.http

import android.content.Context
import java.io.File
import java.io.IOException
import java.io.InterruptedIOException
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.suspendCancellableCoroutine
import okhttp3.Cache
import okhttp3.Call
import okhttp3.Callback
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import uniffi.http.HttpClient
import uniffi.http.HttpException
import uniffi.http.HttpHeader
import uniffi.http.HttpRequest
import uniffi.http.HttpResponse

class OkHttpHttpClient(context: Context, private val client: OkHttpClient = defaultClient(context)) : HttpClient {
    override suspend fun send(request: HttpRequest): HttpResponse {
        val b = try {
            Request.Builder().url(request.url)
        } catch (e: IllegalArgumentException) {
            throw HttpException.Network("malformed URL: ${request.url}")
        }
        request.headers.forEach { b.addHeader(it.name, it.value) }
        val body = request.body?.toRequestBody()
        b.method(request.method, body ?: if (request.method in listOf("POST", "PUT", "PATCH")) ByteArray(0).toRequestBody() else null)
        val c = request.timeoutMs?.let { client.newBuilder().callTimeout(it.toLong(), TimeUnit.MILLISECONDS).build() } ?: client
        val call = c.newCall(b.build())
        return suspendCancellableCoroutine { cont ->
            cont.invokeOnCancellation { call.cancel() }
            call.enqueue(object : Callback {
                override fun onFailure(call: Call, e: IOException) {
                    cont.resumeWithException(
                        if (e is InterruptedIOException && e.message?.contains("timeout") == true) HttpException.Timeout()
                        else HttpException.Network(e.message ?: e.toString()),
                    )
                }
                override fun onResponse(call: Call, response: Response) {
                    response.use { r ->
                        val headers = r.headers.map { (n, v) -> HttpHeader(n, v) }
                        cont.resume(HttpResponse(r.code.toUShort(), headers, r.body.bytes()))
                    }
                }
            })
        }
    }

    companion object {
        /** 50 MB HTTP cache in the app's cache directory (HTTP caching rules). */
        fun defaultClient(context: Context): OkHttpClient = OkHttpClient.Builder()
            .cache(Cache(File(context.cacheDir, "http"), 50L * 1024 * 1024))
            .build()
    }
}
