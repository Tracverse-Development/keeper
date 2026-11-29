// Talking over the keeper (barge-in): while it listens all the time with "Interrupt by speaking"
// on, the keeper's voice plays through the SAME audio engine as the microphone, with Apple's
// voice processing on (`setVoiceProcessingEnabled`). Voice processing knows what is being played
// and takes it out of what the microphone hears (echo cancellation), so the recogniser hears
// the person, not the keeper. What is heard while it speaks is sent as `partial` with
// `"speaking": true`; the core decides whether it is the person (`voice::barge`) and says `hush`.
//
// System voices are rendered with `AVSpeechSynthesizer.write` into buffers and played by a
// player node; ElevenLabs audio is played as a file by the same node. The mouth follows the
// loudness of what is played (`mouth` events), as for ElevenLabs on the ordinary path.

import AVFoundation
import Foundation

final class EngineMouth {
    private let engine: AVAudioEngine
    private let node = AVAudioPlayerNode()
    private let synth = AVSpeechSynthesizer()
    private var connected: AVAudioFormat?
    /// Pieces scheduled on the node and not yet played.
    private var pending = 0
    /// Utterances still being rendered (`write` ends each with an empty buffer).
    private var rendering = 0
    private var meter: Timer?
    private var level: Float = 0
    private(set) var speaking = false
    /// The engine could not play on this Mac: speech goes the ordinary way from now on (the
    /// ears pause while it speaks), never silence.
    private(set) var broken = false
    /// Called when everything queued has been said (or hushed).
    var onFinish: (() -> Void)?

    init(engine: AVAudioEngine) {
        self.engine = engine
        engine.attach(node)
    }

    func speak(_ text: String, voiceName: String, queue: Bool) {
        if !queue { hush() }
        let utterance = AVSpeechUtterance(string: text)
        let voices = AVSpeechSynthesisVoice.speechVoices()
        utterance.voice = voices.filter { $0.name == voiceName }.sorted { $0.quality.rawValue > $1.quality.rawValue }.first ?? AVSpeechSynthesisVoice(language: "en-US")
        utterance.rate = 0.5
        utterance.pitchMultiplier = 1.03
        rendering += 1
        synth.write(utterance) { [weak self] buffer in
            guard let pcm = buffer as? AVAudioPCMBuffer else { return }
            DispatchQueue.main.async { self?.take(pcm) }
        }
    }

    func play(path: String, queue: Bool) {
        if !queue { hush() }
        guard let file = try? AVAudioFile(forReading: URL(fileURLWithPath: path)) else {
            emit(["type": "error", "message": "The voice audio could not play."])
            return
        }
        guard ready(for: file.processingFormat) else { return }
        pending += 1
        node.scheduleFile(file, at: nil) { [weak self] in DispatchQueue.main.async { self?.played() } }
        start()
    }

    /// Stop at once: nothing more is said.
    func hush() {
        let was = speaking
        synth.stopSpeaking(at: .immediate)
        node.stop()
        pending = 0
        rendering = 0
        if was { finish() }
    }

    private func take(_ pcm: AVAudioPCMBuffer) {
        // An empty buffer ends one utterance's rendering.
        if pcm.frameLength == 0 {
            rendering = max(0, rendering - 1)
            if pending == 0 && rendering == 0 && speaking { finish() }
            return
        }
        guard let floats = asFloat(pcm), ready(for: floats.format) else { return }
        pending += 1
        node.scheduleBuffer(floats) { [weak self] in DispatchQueue.main.async { self?.played() } }
        start()
    }

    private func played() {
        pending = max(0, pending - 1)
        if pending == 0 && rendering == 0 && speaking { finish() }
    }

    /// The node joined to the mixer in `format` (joined again when a voice's format differs),
    /// and the engine running.
    private func ready(for format: AVAudioFormat) -> Bool {
        if connected != format {
            node.stop()
            engine.connect(node, to: engine.mainMixerNode, format: format)
            connected = format
        }
        if !engine.isRunning {
            engine.prepare()
            do { try engine.start() } catch {
                broken = true
                emit(["type": "error", "message": "Interrupting by speaking couldn't start its audio (\(error.localizedDescription)); the keeper pauses listening while it speaks instead."])
                return false
            }
        }
        return true
    }

    private func start() {
        if !node.isPlaying { node.play() }
        guard !speaking else { return }
        speaking = true
        emit(["type": "speech-start"])
        // The mouth follows the loudness of what is played.
        engine.mainMixerNode.removeTap(onBus: 0)
        engine.mainMixerNode.installTap(onBus: 0, bufferSize: 1024, format: nil) { [weak self] buffer, _ in
            guard let samples = buffer.floatChannelData?[0], buffer.frameLength > 0 else { return }
            var sum: Float = 0
            for i in 0..<Int(buffer.frameLength) { sum += samples[i] * samples[i] }
            self?.level = sqrt(sum / Float(buffer.frameLength))
        }
        meter?.invalidate()
        meter = Timer.scheduledTimer(withTimeInterval: 1.0 / 30.0, repeats: true) { [weak self] _ in
            guard let self else { return }
            let db = 20 * log10(max(self.level, 0.000_01))
            emit(["type": "mouth", "value": Double(min(1, max(0, (db + 42) / 34)))])
        }
    }

    private func finish() {
        speaking = false
        meter?.invalidate()
        engine.mainMixerNode.removeTap(onBus: 0)
        emit(["type": "mouth", "value": 0])
        emit(["type": "speech-end"])
        onFinish?()
    }

    /// The synthesiser's buffer as 32-bit floats (what a player node plays), same rate and channels.
    private func asFloat(_ pcm: AVAudioPCMBuffer) -> AVAudioPCMBuffer? {
        if pcm.format.commonFormat == .pcmFormatFloat32 { return pcm }
        guard let target = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: pcm.format.sampleRate, channels: pcm.format.channelCount, interleaved: false),
              let converter = AVAudioConverter(from: pcm.format, to: target),
              let out = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: pcm.frameLength) else { return nil }
        do { try converter.convert(to: out, from: pcm) } catch { return nil }
        return out
    }
}
