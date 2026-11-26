package dev.realnative.nm.http

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import okhttp3.Headers
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.http.HttpException
import uniffi.http.HttpHeader
import uniffi.http.HttpRequest

@RunWith(AndroidJUnit4::class)
class AdapterTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val server = MockWebServer()

    @Before fun start() { server.start() }
    @After fun stop() { server.close() }

    @Test fun sendsMethodHeadersBodyAndReturnsResponse() = runBlocking {
        server.enqueue(MockResponse(200, Headers.headersOf("Content-Type", "application/json", "X-Test", "1"), """{"ok":true}"""))
        val r = OkHttpHttpClient(context).send(HttpRequest(
            "POST", server.url("/sets").toString(), listOf(HttpHeader("Authorization", "Bearer t")),
            """{"id":"a"}""".toByteArray(), null))
        assertEquals(200, r.status.toInt())
        assertEquals("""{"ok":true}""", String(r.body))
        assertTrue(r.headers.any { it.name.equals("X-Test", true) && it.value == "1" })
        val sent = server.takeRequest()
        assertEquals("POST", sent.method)
        assertEquals("Bearer t", sent.headers["Authorization"])
        assertEquals("""{"id":"a"}""", sent.body?.utf8())
    }

    @Test fun non2xxIsAResponseNotAnError() = runBlocking {
        server.enqueue(MockResponse(404, Headers.headersOf(), ""))
        assertEquals(404, OkHttpHttpClient(context).send(HttpRequest("GET", server.url("/missing").toString(), emptyList(), null, null)).status.toInt())
    }

    @Test fun noConnectionIsANetworkError() = runBlocking {
        try {
            OkHttpHttpClient(context).send(HttpRequest("GET", "http://127.0.0.1:9/", emptyList(), null, 3000u))
            fail("expected an error")
        } catch (e: HttpException.Network) {
        } catch (e: HttpException.Timeout) {
        }
    }
}
