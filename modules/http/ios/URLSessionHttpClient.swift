// Adapter: HttpClient contract → URLSession (with URLCache.shared). No logic: one request, raw response.
import Foundation

public final class URLSessionHttpClient: HttpClient {
    private let session: URLSession

    public init(session: URLSession = .shared) { self.session = session }

    public func send(request: HttpRequest) async throws -> HttpResponse {
        guard let url = URL(string: request.url) else {
            throw HttpError.Network(detail: "malformed URL: \(request.url)")
        }
        var r = URLRequest(url: url)
        r.httpMethod = request.method
        r.httpBody = request.body.map { Data($0) }
        for h in request.headers { r.addValue(h.value, forHTTPHeaderField: h.name) }
        if let t = request.timeoutMs { r.timeoutInterval = Double(t) / 1000 }
        do {
            let (data, response) = try await session.data(for: r)
            guard let http = response as? HTTPURLResponse else {
                throw HttpError.Platform(detail: "not an HTTP response")
            }
            let headers = http.allHeaderFields.map { HttpHeader(name: "\($0.key)", value: "\($0.value)") }
            return HttpResponse(status: UInt16(http.statusCode), headers: headers, body: Data(data))
        } catch let e as URLError where e.code == .timedOut {
            throw HttpError.Timeout
        } catch let e as HttpError {
            throw e
        } catch {
            throw HttpError.Network(detail: error.localizedDescription)
        }
    }
}
