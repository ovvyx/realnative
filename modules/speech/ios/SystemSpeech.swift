// Adapter: Speech contract → AVSpeechSynthesizer. Plays through the playback audio session, so it is
// heard with the ringer switch off, and ducks other audio while speaking.
import AVFoundation

public final class SystemSpeech: NSObject, Speech, AVSpeechSynthesizerDelegate, @unchecked Sendable {
    private let synthesizer = AVSpeechSynthesizer()
    private let lock = NSLock()
    private var pending: [ObjectIdentifier: CheckedContinuation<Void, Never>] = [:]

    override public init() {
        super.init()
        synthesizer.delegate = self
    }

    public func speak(text: String, language: String, rate: Double) async throws -> Bool {
        guard let voice = Self.voice(for: language) else { return false }
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio, options: [.duckOthers])
        try? AVAudioSession.sharedInstance().setActive(true)
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = voice
        // AVSpeechUtteranceDefaultSpeechRate (0.5) is the normal speed.
        utterance.rate = min(max(AVSpeechUtteranceDefaultSpeechRate * Float(rate), AVSpeechUtteranceMinimumSpeechRate), AVSpeechUtteranceMaximumSpeechRate)
        await withCheckedContinuation { (cont: CheckedContinuation<Void, Never>) in
            lock.withLock { pending[ObjectIdentifier(utterance)] = cont }
            synthesizer.speak(utterance)
        }
        return true
    }

    public func stop() {
        synthesizer.stopSpeaking(at: .immediate)
    }

    public func prepare(language: String) async throws -> Bool {
        Self.voice(for: language) != nil
    }

    public func speechSynthesizer(_ s: AVSpeechSynthesizer, didFinish u: AVSpeechUtterance) { finish(u) }
    public func speechSynthesizer(_ s: AVSpeechSynthesizer, didCancel u: AVSpeechUtterance) { finish(u) }

    private func finish(_ u: AVSpeechUtterance) {
        let cont = lock.withLock { pending.removeValue(forKey: ObjectIdentifier(u)) }
        cont?.resume()
    }

    /// Chosen voices by language tag: listing the system's voices on every phrase is slow.
    private static let chosenLock = NSLock()
    nonisolated(unsafe) private static var chosen: [String: AVSpeechSynthesisVoice?] = [:]

    /// The same language and region first, then the higher quality (premium, enhanced, default).
    static func voice(for language: String) -> AVSpeechSynthesisVoice? {
        if let v = chosenLock.withLock({ chosen[language] }) { return v }
        let v = pick(language)
        chosenLock.withLock { chosen[language] = v }
        return v
    }

    private static func pick(_ language: String) -> AVSpeechSynthesisVoice? {
        let wanted = language.lowercased()
        let base = wanted.split(separator: "-").first.map(String.init) ?? wanted
        return AVSpeechSynthesisVoice.speechVoices()
            .filter { ($0.language.lowercased().split(separator: "-").first.map(String.init) ?? "") == base }
            .max { a, b in
                let ea = a.language.lowercased() == wanted, eb = b.language.lowercased() == wanted
                if ea != eb { return !ea }
                return a.quality.rawValue < b.quality.rawValue
            }
    }
}
