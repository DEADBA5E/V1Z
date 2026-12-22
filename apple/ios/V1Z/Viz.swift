import QuartzCore
import UIKit

final class VizView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }

    var onLayout: (() -> Void)?

    override func layoutSubviews() {
        super.layoutSubviews()
        onLayout?()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        onLayout?()
    }
}

final class Viz {
    static let shared = Viz()

    let view = VizView()
    weak var home: UIView?
    var onStats: ((String) -> Void)?
    var onExternal: ((Bool) -> Void)?

    private var engine: OpaquePointer?
    private var link: CADisplayLink?
    private weak var linkedScreen: UIScreen?
    private let start = CACurrentMediaTime()
    private let presets: [URL]
    private var index = 0
    private var loadMs = 0.0
    private var firstFrameMs: Float?
    private var adapter = ""
    private var frames = 0
    private var cpu: Float = 0
    private var gpu: Float = 0
    private var interval: Float = 0
    private var audio = [Float](repeating: 0, count: Viz.audioFrames * 2)

    private static let audioFrames = 1024
    private static let sampleRate = 44100.0

    private init() {
        let dir = Bundle.main.resourceURL!.appendingPathComponent("presets")
        let files = (try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: nil)) ?? []
        presets = files.filter { $0.pathExtension == "milk" }.sorted { $0.lastPathComponent < $1.lastPathComponent }
        index = presets.firstIndex { $0.lastPathComponent.hasPrefix("LuxXx") } ?? 0
        view.backgroundColor = .black
        view.onLayout = { [weak self] in self?.layout() }
    }

    func show(on container: UIView, external: Bool) {
        view.removeFromSuperview()
        view.frame = container.bounds
        view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        container.addSubview(view)
        onExternal?(external)
    }

    func returnHome() {
        guard let home else { return }
        show(on: home, external: false)
    }

    func next() {
        load(index + 1)
    }

    private func layout() {
        guard let window = view.window, let screen = window.windowScene?.screen, view.bounds.width > 0 else { return }
        let scale = Float(screen.scale)
        let layer = view.layer as! CAMetalLayer
        layer.contentsScale = CGFloat(scale)
        let w = UInt32(view.bounds.width), h = UInt32(view.bounds.height)
        if let engine {
            v1z_resize(engine, w, h, scale)
        } else {
            let root = Bundle.main.resourceURL!.appendingPathComponent("root").path
            engine = v1z_create(Unmanaged.passUnretained(layer).toOpaque(), w, h, scale, root)
            guard let engine else {
                onStats?("engine failed to start")
                return
            }
            adapter = String(cString: v1z_adapter(engine))
            load(index)
        }
        if linkedScreen !== screen {
            link?.invalidate()
            link = screen.displayLink(withTarget: self, selector: #selector(tick))
            let hz = Float(screen.maximumFramesPerSecond)
            link?.preferredFrameRateRange = CAFrameRateRange(minimum: min(60, hz), maximum: hz, preferred: hz)
            link?.add(to: .main, forMode: .common)
            linkedScreen = screen
            NSLog("v1z: rendering to %@ %.0fx%.0f @%.0fx", screen == UIScreen.main ? "phone" : "external", screen.bounds.width, screen.bounds.height, screen.scale)
        }
    }

    private func load(_ i: Int) {
        guard let engine, !presets.isEmpty else { return }
        index = (i % presets.count + presets.count) % presets.count
        loadMs = v1z_load_preset(engine, presets[index].path, 0)
        firstFrameMs = nil
        NSLog("v1z: load %@ %.1f ms", presets[index].lastPathComponent, loadMs)
    }

    private func synthesize(at t: Double) {
        for i in 0..<Viz.audioFrames {
            let s = t - Double(Viz.audioFrames - i) / Viz.sampleRate
            let beat = s.truncatingRemainder(dividingBy: 0.5)
            let kick = exp(-beat * 9) * sin(2 * .pi * (50 + 80 * exp(-beat * 30)) * beat)
            let chord = 0.25 * (sin(2 * .pi * 220 * s) + sin(2 * .pi * 277 * s + sin(s)))
            let hat = 0.15 * exp(-(s.truncatingRemainder(dividingBy: 0.25)) * 40) * Double.random(in: -1...1)
            audio[i * 2] = Float(0.7 * kick + chord + hat)
            audio[i * 2 + 1] = Float(0.7 * kick + chord - hat)
        }
    }

    @objc private func tick() {
        guard let engine else { return }
        let t = CACurrentMediaTime() - start
        synthesize(at: t)
        audio.withUnsafeBufferPointer { v1z_set_audio(engine, $0.baseAddress, Viz.audioFrames) }
        let s = v1z_frame(engine, t)
        if firstFrameMs == nil {
            firstFrameMs = s.cpu_ms
            NSLog("v1z: first frame after load cpu %.1f ms", s.cpu_ms)
            return
        }
        frames += 1
        cpu += s.cpu_ms
        gpu += s.gpu_ms
        interval += s.interval_ms
        guard frames == 60 else { return }
        if ProcessInfo.processInfo.arguments.contains("-cycle"), Int(t) % 6 < 1 {
            next()
        }
        let n = Float(frames)
        let name = presets[index].deletingPathExtension().lastPathComponent
        let text = String(format: "%@\n%@\nload %.0f ms, first frame %.0f ms\ncpu %.2f ms  gpu %.2f ms  %.1f fps  missed %llu",
                          name, adapter, loadMs, firstFrameMs ?? 0, cpu / n, gpu / n, 1000 / max(interval / n, 0.001), s.missed)
        NSLog("v1z: %@", text.replacingOccurrences(of: "\n", with: " | "))
        onStats?(text)
        frames = 0
        cpu = 0
        gpu = 0
        interval = 0
    }
}
