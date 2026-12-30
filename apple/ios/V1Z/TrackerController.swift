import UIKit
import WebKit

/// The phone's own screen: the tracker, which the show draws, over the page
/// that draws the cuts, which nobody sees.
final class TrackerController: UIViewController, WKNavigationDelegate {
    static let key = UUID().uuidString
    private static let cuts = URL(string: "http://127.0.0.1:1337/display?view=display&rate=20&frames=\(key)")!
    private let tracker = TrackerView()
    private let page = WKWebView(frame: CGRect(x: 0, y: 0, width: 320, height: 180), configuration: {
        let config = WKWebViewConfiguration()
        config.allowsInlineMediaPlayback = true
        config.mediaTypesRequiringUserActionForPlayback = []
        return config
    }())

    override var prefersHomeIndicatorAutoHidden: Bool { true }
    override var prefersStatusBarHidden: Bool { true }
    override var preferredScreenEdgesDeferringSystemGestures: UIRectEdge { .all }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        page.navigationDelegate = self
        view.addSubview(page)
        tracker.frame = view.bounds
        tracker.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(tracker)
        load()
    }

    private func load() {
        page.load(URLRequest(url: Self.cuts))
    }

    private func retry() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in self?.load() }
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        retry()
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        retry()
    }
}

final class TrackerView: MetalView {
    private var fingers: [ObjectIdentifier: UInt64] = [:]
    private var started = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        isMultipleTouchEnabled = true
        onSize = { [weak self] layer, width, height, hz in
            guard let self else { return }
            if started {
                v1z_resize(width, height)
            } else {
                started = true
                v1z_screen(Unmanaged.passRetained(layer).toOpaque(), width, height, hz)
            }
            say()
        }
    }

    required init?(coder: NSCoder) {
        fatalError("made in code")
    }

    override func safeAreaInsetsDidChange() {
        super.safeAreaInsetsDidChange()
        say()
    }

    private func say() {
        let clear = bounds.inset(by: safeAreaInsets)
        v1z_view(Float(contentScaleFactor), Float(clear.minX), Float(clear.minY), Float(clear.maxX), Float(clear.maxY))
    }

    private func tell(_ touches: Set<UITouch>, _ phase: UInt32) {
        for touch in touches {
            let key = ObjectIdentifier(touch)
            let finger = fingers[key] ?? (0...).first { id in !fingers.values.contains(id) }!
            fingers[key] = phase < 2 ? finger : nil
            let at = touch.location(in: self)
            v1z_touch(finger, phase, Float(at.x), Float(at.y))
        }
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) { tell(touches, 0) }
    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) { tell(touches, 1) }
    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { tell(touches, 2) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) { tell(touches, 3) }
}
