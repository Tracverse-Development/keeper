// The ordinary path for rendered speech (ElevenLabs MP3): played on its own, while the ears
// pause (`main.swift` Helper). Talking over the keeper plays it through the engine instead
// (`mouth.swift`).

import AVFoundation
import Foundation

/// Plays rendered speech (ElevenLabs MP3) and turns its loudness into mouth movement.
final class Player: NSObject, AVAudioPlayerDelegate {
    private var player: AVAudioPlayer?
    private var meter: Timer?
    var onFinish: (() -> Void)?

    /// Waiting their turn (queued plays), oldest first.
    private var waiting: [String] = []

    func play(path: String, queue: Bool = false) {
        if queue, player?.isPlaying == true {
            waiting.append(path)
            return
        }
        stop()
        do {
            let p = try AVAudioPlayer(contentsOf: URL(fileURLWithPath: path))
            p.isMeteringEnabled = true
            p.delegate = self
            player = p
            emit(["type": "speech-start"])
            p.play()
            meter = Timer.scheduledTimer(withTimeInterval: 1.0 / 30.0, repeats: true) { [weak self] _ in
                guard let p = self?.player, p.isPlaying else { return }
                p.updateMeters()
                let db = p.averagePower(forChannel: 0)
                emit(["type": "mouth", "value": Double(min(1, max(0, (db + 42) / 34)))])
            }
        } catch {
            emit(["type": "error", "message": "The voice audio could not play."])
            emit(["type": "speech-end"])
        }
    }

    func stop() {
        waiting.removeAll()
        meter?.invalidate()
        if player?.isPlaying == true {
            player?.stop()
            emit(["type": "speech-end"])
        }
        player = nil
    }

    func audioPlayerDidFinishPlaying(_ p: AVAudioPlayer, successfully flag: Bool) {
        meter?.invalidate()
        if !waiting.isEmpty {
            let next = waiting.removeFirst()
            let rest = waiting
            player = nil
            play(path: next)
            waiting = rest
            return
        }
        emit(["type": "mouth", "value": 0])
        emit(["type": "speech-end"])
        onFinish?()
    }
}
