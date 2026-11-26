// Adapter: SpeechRecognizer contract → SFSpeechRecognizer with the microphone through AVAudioEngine.
import AVFoundation
import Speech

/// Factory used by the generated root view (UI-scoped contract, ADR-0004).
@MainActor public func makeSpeechRecognizer() -> any SpeechRecognizer { SystemSpeechRecognizer() }

public final class SystemSpeechRecognizer: SpeechRecognizer, @unchecked Sendable {
    private let lock = NSLock()
    private var engine: AVAudioEngine?
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?

    public init() {}

    public func isAvailable(language: String) async -> Bool {
        SFSpeechRecognizer(locale: Locale(identifier: language))?.isAvailable ?? false
    }

    public func requestPermission() async throws -> Bool {
        let speech = await withCheckedContinuation { (c: CheckedContinuation<SFSpeechRecognizerAuthorizationStatus, Never>) in
            SFSpeechRecognizer.requestAuthorization { c.resume(returning: $0) }
        }
        guard speech == .authorized else { return false }
        return await AVAudioApplication.requestRecordPermission()
    }

    public func listen(language: String, transcript: Transcript) async throws -> String {
        guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: language)), recognizer.isAvailable else {
            throw RecognitionError.NotAvailable
        }
        guard SFSpeechRecognizer.authorizationStatus() == .authorized,
              AVAudioApplication.shared.recordPermission == .granted else {
            throw RecognitionError.PermissionDenied
        }
        await stop()
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(.record, mode: .measurement, options: [.duckOthers])
            try session.setActive(true, options: .notifyOthersOnDeactivation)
        } catch {
            throw RecognitionError.Platform(detail: "audio session: \(error.localizedDescription)")
        }
        let engine = AVAudioEngine()
        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        let input = engine.inputNode
        input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { buffer, _ in
            request.append(buffer)
        }
        engine.prepare()
        do { try engine.start() } catch {
            input.removeTap(onBus: 0)
            throw RecognitionError.Platform(detail: "microphone: \(error.localizedDescription)")
        }
        return try await withCheckedThrowingContinuation { continuation in
            var heard = ""
            var done = false
            let complete: (Result<String, RecognitionError>) -> Void = { [weak self] result in
                guard let self else { return }
                self.lock.lock()
                let first = !done
                done = true
                self.lock.unlock()
                guard first else { return }
                self.tearDown()
                continuation.resume(with: result)
            }
            lock.lock()
            self.engine = engine
            self.request = request
            lock.unlock()
            task = recognizer.recognitionTask(with: request) { result, error in
                if let result {
                    heard = result.bestTranscription.formattedString
                    transcript.update(text: heard)
                    if result.isFinal { complete(.success(heard)) }
                } else if let error {
                    // Ended without speech (1110 "no speech detected") or by `stop`: what was heard.
                    let code = (error as NSError).code
                    if code == 1110 || code == 216 || code == 301 || !heard.isEmpty {
                        complete(.success(heard))
                    } else {
                        complete(.failure(.Platform(detail: error.localizedDescription)))
                    }
                }
            }
        }
    }

    public func stop() async {
        lock.lock()
        let request = request
        let engine = engine
        lock.unlock()
        engine?.stop()
        engine?.inputNode.removeTap(onBus: 0)
        // The recognizer delivers the final result for what was recorded.
        request?.endAudio()
    }

    private func tearDown() {
        lock.lock()
        let engine = engine
        self.engine = nil
        request = nil
        task = nil
        lock.unlock()
        if engine?.isRunning == true {
            engine?.stop()
            engine?.inputNode.removeTap(onBus: 0)
        }
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}
