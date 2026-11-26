import XCTest
import AppLogic
@testable import Http

/// Answers every request from memory (no network) and records it.
final class StubProtocol: URLProtocol, @unchecked Sendable {
    nonisolated(unsafe) static var last: URLRequest?
    nonisolated(unsafe) static var lastBody: Data?
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        Self.last = request
        Self.lastBody = request.httpBody ?? request.httpBodyStream.map { s in
            s.open(); defer { s.close() }
            var d = Data(); var buf = [UInt8](repeating: 0, count: 4096)
            while s.hasBytesAvailable { let n = s.read(&buf, maxLength: buf.count); if n <= 0 { break }; d.append(buf, count: n) }
            return d
        }
        let status = request.url?.path == "/missing" ? 404 : 200
        let response = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: "HTTP/1.1",
                                       headerFields: ["Content-Type": "application/json", "X-Test": "1"])!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(#"{"ok":true}"#.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}
}

final class AdapterTests: XCTestCase {
    private func client() -> URLSessionHttpClient {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [StubProtocol.self]
        return URLSessionHttpClient(session: URLSession(configuration: config))
    }

    func testSendsMethodHeadersBodyAndReturnsResponse() async throws {
        let r = try await client().send(request: HttpRequest(
            method: "POST", url: "https://api.example.com/sets",
            headers: [HttpHeader(name: "Authorization", value: "Bearer t")],
            body: Data(#"{"id":"a"}"#.utf8), timeoutMs: nil))
        XCTAssertEqual(r.status, 200)
        XCTAssertEqual(String(decoding: r.body, as: UTF8.self), #"{"ok":true}"#)
        XCTAssertTrue(r.headers.contains { $0.name == "X-Test" && $0.value == "1" })
        XCTAssertEqual(StubProtocol.last?.httpMethod, "POST")
        XCTAssertEqual(StubProtocol.last?.value(forHTTPHeaderField: "Authorization"), "Bearer t")
        XCTAssertEqual(StubProtocol.lastBody, Data(#"{"id":"a"}"#.utf8))
    }

    func testNon2xxIsAResponseNotAnError() async throws {
        let r = try await client().send(request: HttpRequest(method: "GET", url: "https://api.example.com/missing", headers: [], body: nil, timeoutMs: nil))
        XCTAssertEqual(r.status, 404)
    }

    func testNoConnectionIsANetworkError() async throws {
        do {
            _ = try await URLSessionHttpClient().send(request: HttpRequest(method: "GET", url: "http://127.0.0.1:9/", headers: [], body: nil, timeoutMs: 3000))
            XCTFail("expected an error")
        } catch HttpError.Network {
        } catch HttpError.Timeout {
        }
    }
}
