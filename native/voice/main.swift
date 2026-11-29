// keeper-voice: Keeper's ears and mouth, on this Mac only.
//
// Hears with SFSpeechRecognizer using ON-DEVICE recognition (requiresOnDeviceRecognition),
// so audio never leaves the computer; speaks with AVSpeechSynthesizer (system voices).
//
// Protocol (one JSON object per line):
//   stdin  {"cmd":"listen","mode":"once"|"always","talkOver":true?} {"cmd":"finish"} {"cmd":"stop"} {"cmd":"speak","text":"…","voice":"Samantha"}
//          {"cmd":"play","path":"/…/speech.mp3"} (ElevenLabs audio; mouth follows the loudness)
//          "queue": true on speak/play: wait for what is being said instead of cutting it off
//          (the first sentence of a reply is spoken while the rest is still being written)
//          {"cmd":"hush"} {"cmd":"authorize"} {"cmd":"voices"}
//   stdout {"type":"ready","onDevice":true} {"type":"level","value":0.4} {"type":"partial","text":"…"}
//          {"type":"final","text":"…"} {"type":"listening","on":true} {"type":"speech-start"}
//          {"type":"word","length":5} {"type":"mouth","value":0.6} {"type":"speech-end"} {"type":"authorized","speech":"…","mic":true}
//          {"type":"voices","voices":[…]} {"type":"error","message":"…","needs":"speech"|"microphone"?}
// PIM (calendar and contacts, request/response by "id"): see pim.swift.
// Documents (the text of a PDF, the words in a picture, by "id"): see documents.swift.

import AVFoundation
import Foundation
import Speech

func emit(_ event: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: event), let line = String(data: data, encoding: .utf8) else { return }
    FileHandle.standardOutput.write((line + "\n").data(using: .utf8)!)
}

/// The ears. One recognition task at a time; a sentence ends after a short silence.
final class Listener {
    private let recognizer = SFSpeechRecognizer(locale: Locale(identifier: "en-US"))
    /// Shared with the talking-over mouth (`mouth.swift`): one engine, so voice processing
    /// hears what is played and cancels it.
    private let engine: AVAudioEngine
    /// Listening with voice processing on, so the keeper may be talked over (`talkOver`).
    private(set) var talkOver = false
    /// Whether the keeper is speaking through the engine now (partials then say so), and so
    /// the engine must keep running when listening stops.
    var isSpeaking: () -> Bool = { false }

    init(engine: AVAudioEngine) {
        self.engine = engine
    }

    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    private var silenceTimer: Timer?
    private var restartTimer: Timer?
    private var lastText = ""
    private var lastLevelAt = Date.distantPast
    private(set) var mode: String = "off"
    /// Silence that ends a sentence.
    private let sentenceGap: TimeInterval = 1.3
    /// The recogniser limits one task's length; always-listening restarts before that.
    private let taskLifetime: TimeInterval = 50

    var onDevice: Bool { recognizer?.supportsOnDeviceRecognition ?? false }

    /// macOS said no to `what` ("speech" or "microphone"): the window shows the sentence and a
    /// button that opens that exact Settings page (`needs`).
    private func refuse(_ what: String) {
        let words = what == "speech"
            ? "Keeper isn't allowed to recognise speech. Turn on Keeper in Settings, Privacy & Security, Speech Recognition."
            : "Keeper isn't allowed to use the microphone. Turn on Keeper in Settings, Privacy & Security, Microphone."
        emit(["type": "error", "message": words, "needs": what])
    }

    func start(mode: String, talkOver wanted: Bool = false) {
        stop(emitState: false)
        guard let recognizer, recognizer.isAvailable else {
            emit(["type": "error", "message": "Speech recognition is not available on this Mac right now."])
            return
        }
        // Never asked yet (a new install, or a new build macOS treats as a new app): ask now and
        // start once it is allowed, instead of refusing with a sentence the person must act on.
        switch SFSpeechRecognizer.authorizationStatus() {
        case .authorized: break
        case .notDetermined:
            SFSpeechRecognizer.requestAuthorization { status in
                DispatchQueue.main.async {
                    if status == .authorized { self.start(mode: mode, talkOver: wanted) } else { self.refuse("speech") }
                }
            }
            return
        default:
            refuse("speech")
            return
        }
        switch AVCaptureDevice.authorizationStatus(for: .audio) {
        case .authorized: break
        case .notDetermined:
            AVCaptureDevice.requestAccess(for: .audio) { granted in
                DispatchQueue.main.async {
                    if granted { self.start(mode: mode, talkOver: wanted) } else { self.refuse("microphone") }
                }
            }
            return
        default:
            refuse("microphone")
            return
        }
        self.mode = mode
        // Voice processing is switched while the engine is stopped; it is on only for talking over.
        if wanted != talkOver {
            if engine.isRunning && !isSpeaking() { engine.stop() }
            do {
                try engine.inputNode.setVoiceProcessingEnabled(wanted)
                talkOver = wanted
            } catch {
                talkOver = false
                if wanted { emit(["type": "error", "message": "Interrupting by speaking isn't available on this Mac: \(error.localizedDescription)"]) }
            }
        }
        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)
        guard format.sampleRate > 0 else {
            emit(["type": "error", "message": "No microphone was found."])
            return
        }
        input.removeTap(onBus: 0)
        input.installTap(onBus: 0, bufferSize: 1024, format: format) { [weak self] buffer, _ in
            self?.request?.append(buffer)
            self?.measure(buffer)
        }
        engine.prepare()
        do { if !engine.isRunning { try engine.start() } } catch {
            emit(["type": "error", "message": "The microphone could not start: \(error.localizedDescription)"])
            return
        }
        beginTask()
        emit(["type": "listening", "on": true, "mode": mode])
    }

    private func beginTask() {
        task?.cancel()
        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        if onDevice { request.requiresOnDeviceRecognition = true }
        request.taskHint = .dictation
        self.request = request
        lastText = ""
        task = recognizer?.recognitionTask(with: request) { [weak self] result, error in
            DispatchQueue.main.async { self?.handle(result: result, error: error) }
        }
        restartTimer?.invalidate()
        if mode == "always" {
            restartTimer = Timer.scheduledTimer(withTimeInterval: taskLifetime, repeats: false) { [weak self] _ in self?.finishSentence() }
        }
    }

    private func handle(result: SFSpeechRecognitionResult?, error: Error?) {
        if let result {
            let text = result.bestTranscription.formattedString
            if !text.isEmpty && text != lastText {
                lastText = text
                emit(["type": "partial", "text": text, "speaking": isSpeaking()])
                silenceTimer?.invalidate()
                silenceTimer = Timer.scheduledTimer(withTimeInterval: sentenceGap, repeats: false) { [weak self] _ in self?.finishSentence() }
            }
            if result.isFinal { finishSentence() }
        } else if error != nil, mode == "always" {
            // A task ends with an error after long silence; start a fresh one.
            beginTask()
        }
    }

    /// End the sentence now (push-to-talk released).
    func finish() {
        if mode != "off" { finishSentence() }
    }

    private func finishSentence() {
        silenceTimer?.invalidate()
        let text = lastText.trimmingCharacters(in: .whitespacesAndNewlines)
        lastText = ""
        if !text.isEmpty { emit(["type": "final", "text": text]) }
        if mode == "always" {
            request?.endAudio()
            beginTask()
        } else {
            stop(emitState: true)
        }
    }

    private func measure(_ buffer: AVAudioPCMBuffer) {
        guard let samples = buffer.floatChannelData?[0] else { return }
        let n = Int(buffer.frameLength)
        if n == 0 { return }
        var sum: Float = 0
        for i in 0..<n { sum += samples[i] * samples[i] }
        let rms = sqrt(sum / Float(n))
        let level = min(1, max(0, (20 * log10(max(rms, 0.000_01)) + 55) / 45))
        let now = Date()
        if now.timeIntervalSince(lastLevelAt) > 0.07 {
            lastLevelAt = now
            emit(["type": "level", "value": Double(level)])
        }
    }

    func stop(emitState: Bool) {
        silenceTimer?.invalidate()
        restartTimer?.invalidate()
        task?.cancel()
        task = nil
        request?.endAudio()
        request = nil
        engine.inputNode.removeTap(onBus: 0)
        // The keeper may still be speaking through the engine (talking over): it keeps running.
        if engine.isRunning && !isSpeaking() {
            engine.stop()
        }
        let was = mode
        mode = "off"
        if emitState && was != "off" { emit(["type": "listening", "on": false]) }
    }
}

/// The mouth. While it speaks the ears pause, so Umoja never hears itself.
final class Speaker: NSObject, AVSpeechSynthesizerDelegate {
    private let synth = AVSpeechSynthesizer()
    var onFinish: (() -> Void)?

    override init() {
        super.init()
        synth.delegate = self
    }

    func speak(_ text: String, voiceName: String, queue: Bool = false) {
        if !queue { synth.stopSpeaking(at: .immediate) }
        let utterance = AVSpeechUtterance(string: text)
        let voices = AVSpeechSynthesisVoice.speechVoices()
        let preferred = voices.filter { $0.name == voiceName }.sorted { $0.quality.rawValue > $1.quality.rawValue }.first
        utterance.voice = preferred ?? AVSpeechSynthesisVoice(language: "en-US")
        utterance.rate = 0.5
        utterance.pitchMultiplier = 1.03
        synth.speak(utterance)
    }

    func hush() { synth.stopSpeaking(at: .immediate) }

    func speechSynthesizer(_ s: AVSpeechSynthesizer, didStart u: AVSpeechUtterance) { emit(["type": "speech-start"]) }
    func speechSynthesizer(_ s: AVSpeechSynthesizer, willSpeakRangeOfSpeechString r: NSRange, utterance u: AVSpeechUtterance) {
        emit(["type": "word", "length": r.length])
    }
    func speechSynthesizer(_ s: AVSpeechSynthesizer, didFinish u: AVSpeechUtterance) { emit(["type": "speech-end"]); onFinish?() }
    func speechSynthesizer(_ s: AVSpeechSynthesizer, didCancel u: AVSpeechUtterance) { emit(["type": "speech-end"]); onFinish?() }
}

final class Helper {
    let audio = AVAudioEngine()
    lazy var listener = Listener(engine: audio)
    lazy var mouth = EngineMouth(engine: audio)
    let speaker = Speaker()
    let player = Player()
    let pim = Pim()
    let documents = Documents()
    /// The mode to go back to after speaking.
    var resumeMode = "off"
    /// The person may talk over the keeper while it listens all the time (`listen` says so).
    var talkOver = false
    /// Speaking goes through the listening engine now (always listening, talking over on).
    private var overEngine: Bool { listener.mode == "always" && listener.talkOver && !mouth.broken }

    init() {
        // After speaking, listening starts again, unless it never stopped (talking over).
        let resume: () -> Void = { [weak self] in
            guard let self, self.resumeMode == "always", self.listener.mode == "off" else { return }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { self.listener.start(mode: "always", talkOver: self.talkOver) }
        }
        speaker.onFinish = resume
        player.onFinish = resume
        mouth.onFinish = resume
        listener.isSpeaking = { [weak self] in self?.mouth.speaking ?? false }
    }

    func handle(_ command: [String: Any]) {
        let cmd = command["cmd"] as? String ?? ""
        if Pim.commands.contains(cmd) { return pim.handle(command) }
        if Documents.commands.contains(cmd) { return documents.handle(command) }
        switch cmd {
        case "listen":
            let mode = (command["mode"] as? String) == "always" ? "always" : "once"
            resumeMode = mode == "always" ? "always" : "off"
            talkOver = mode == "always" && (command["talkOver"] as? Bool ?? false)
            listener.start(mode: mode, talkOver: talkOver)
        case "finish":
            listener.finish()
        case "stop":
            resumeMode = "off"
            listener.stop(emitState: true)
        case "speak":
            let text = command["text"] as? String ?? ""
            guard !text.isEmpty else { return }
            let queue = command["queue"] as? Bool ?? false
            if overEngine {
                if !queue { speaker.hush(); player.stop() }
                mouth.speak(text, voiceName: command["voice"] as? String ?? "Samantha", queue: queue)
                return
            }
            if listener.mode != "off" { listener.stop(emitState: false) }
            if !queue { player.stop() }
            speaker.speak(text, voiceName: command["voice"] as? String ?? "Samantha", queue: queue)
        case "play":
            guard let path = command["path"] as? String, path.hasSuffix(".mp3") else { return }
            let queue = command["queue"] as? Bool ?? false
            if overEngine {
                if !queue { speaker.hush(); player.stop() }
                mouth.play(path: path, queue: queue)
                return
            }
            if listener.mode != "off" { listener.stop(emitState: false) }
            if !queue { speaker.hush() }
            player.play(path: path, queue: queue)
        case "hush":
            speaker.hush()
            player.stop()
            mouth.hush()
        case "authorize":
            authorize()
        case "voices":
            let english = AVSpeechSynthesisVoice.speechVoices().filter { $0.language.hasPrefix("en") }
            emit(["type": "voices", "voices": english.map { ["name": $0.name, "language": $0.language, "quality": $0.quality.rawValue] }])
        default:
            // Carry the id back, so a caller waiting on a reply hears at once.
            var event: [String: Any] = ["type": "error", "message": "unknown command"]
            if let id = command["id"] as? String { event["id"] = id; event["ok"] = false; event["error"] = "unknown command" }
            emit(event)
        }
    }

    func authorize() {
        SFSpeechRecognizer.requestAuthorization { status in
            AVCaptureDevice.requestAccess(for: .audio) { mic in
                let words: String
                switch status {
                case .authorized: words = "authorized"
                case .denied: words = "denied"
                case .restricted: words = "restricted"
                default: words = "not-determined"
                }
                emit(["type": "authorized", "speech": words, "mic": mic, "onDevice": self.listener.onDevice])
            }
        }
    }
}

let arguments = CommandLine.arguments
guard arguments.count > 1, arguments[1] == "serve" else {
    FileHandle.standardError.write("usage: keeper-voice serve\n".data(using: .utf8)!)
    exit(2)
}

let helper = Helper()
emit(["type": "ready", "onDevice": helper.listener.onDevice])

// stdin on a background thread, every command handled on the main run loop.
Thread.detachNewThread {
    while let line = readLine() {
        guard let data = line.data(using: .utf8), let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { continue }
        DispatchQueue.main.async { helper.handle(object) }
    }
    // The app closed our stdin: it has quit, so do we.
    exit(0)
}
RunLoop.main.run()
