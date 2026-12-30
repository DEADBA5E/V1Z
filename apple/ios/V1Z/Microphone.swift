import AVFoundation

/// The microphone as an input: the show says when it is wanted, this asks for
/// it once and hands over one channel at 48 kHz.
final class Microphone {
    private static let format = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 48000, channels: 1, interleaved: true)!
    private var engine: AVAudioEngine?
    private var wanted = false

    func follow() {
        for name in [AVAudioSession.interruptionNotification, .AVAudioEngineConfigurationChange, AVAudioSession.mediaServicesWereResetNotification] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in self?.restart() }
        }
        Thread.detachNewThread { [weak self] in
            while true {
                let on = v1z_mic_wanted()
                DispatchQueue.main.async { self?.set(on) }
            }
        }
    }

    private func set(_ on: Bool) {
        wanted = on
        guard on else {
            stop()
            v1z_mic_state(0)
            return
        }
        AVAudioApplication.requestRecordPermission { allowed in
            DispatchQueue.main.async { allowed ? self.restart() : v1z_mic_state(-1) }
        }
    }

    private func stop() {
        engine?.inputNode.removeTap(onBus: 0)
        engine?.stop()
        engine = nil
    }

    private func restart() {
        guard wanted, AVAudioApplication.shared.recordPermission == .granted else { return }
        stop()
        do {
            try listen()
            v1z_mic_state(1)
        } catch {
            NSLog("v1z: microphone: %@", error.localizedDescription)
            v1z_mic_state(0)
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
                if self?.engine == nil { self?.restart() }
            }
        }
    }

    private func listen() throws {
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playAndRecord, mode: .measurement, options: [.mixWithOthers, .allowBluetoothA2DP, .defaultToSpeaker])
        try session.setPreferredIOBufferDuration(0.02)
        try session.setActive(true)
        let engine = AVAudioEngine()
        let input = engine.inputNode
        let from = input.outputFormat(forBus: 0)
        guard from.sampleRate > 0, let converter = AVAudioConverter(from: from, to: Self.format) else {
            throw NSError(domain: AVFoundationErrorDomain, code: 0, userInfo: [NSLocalizedDescriptionKey: "no input"])
        }
        input.installTap(onBus: 0, bufferSize: 1024, format: from) { block, _ in
            let room = AVAudioFrameCount(Double(block.frameLength) * Self.format.sampleRate / from.sampleRate) + 16
            guard let out = AVAudioPCMBuffer(pcmFormat: Self.format, frameCapacity: room) else { return }
            var given = false
            converter.convert(to: out, error: nil) { _, status in
                status.pointee = given ? .noDataNow : .haveData
                given = true
                return status.pointee == .haveData ? block : nil
            }
            if let samples = out.int16ChannelData, out.frameLength > 0 {
                v1z_mic_hear(samples[0], Int(out.frameLength))
            }
        }
        try engine.start()
        self.engine = engine
    }
}
