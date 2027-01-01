import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    private let microphone = Microphone()
    private let battery = Battery()

    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        let bundle = Bundle.main.resourceURL!.appendingPathComponent("bundle").path
        let state = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: state, withIntermediateDirectories: true)
        v1z_start(bundle, state.path, UIDevice.current.name, TrackerController.key, H264.calls)
        Deadstream.look()
        application.isIdleTimerDisabled = true
        microphone.follow()
        battery.follow()
        return true
    }

    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let config = UISceneConfiguration(name: nil, sessionRole: session.role)
        config.delegateClass = session.role == .windowExternalDisplayNonInteractive ? DisplayDelegate.self : PhoneDelegate.self
        return config
    }
}

final class PhoneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: scene)
        window.rootViewController = TrackerController()
        window.makeKeyAndVisible()
        self.window = window
    }

    func sceneDidEnterBackground(_ scene: UIScene) {
        v1z_active(false)
    }

    func sceneWillEnterForeground(_ scene: UIScene) {
        v1z_active(true)
        Deadstream.look()
    }
}

/// The picture on whatever the phone is plugged into or mirroring to.
final class DisplayDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: scene)
        window.screen.overscanCompensation = .none
        let controller = UIViewController()
        let view = MetalView()
        view.onSize = { layer, width, height, hz in
            v1z_display(Unmanaged.passRetained(layer).toOpaque(), width, height, hz, "External display")
        }
        controller.view = view
        window.rootViewController = controller
        window.isHidden = false
        self.window = window
    }

    func sceneDidDisconnect(_ scene: UIScene) {
        v1z_display(nil, 0, 0, 0, nil)
        window = nil
    }
}

/// A view the show draws on, which says so whenever its size in pixels changes.
class MetalView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }

    var onSize: ((CAMetalLayer, UInt32, UInt32, Double) -> Void)?
    private var size = CGSize.zero

    override func layoutSubviews() {
        super.layoutSubviews()
        guard let screen = window?.windowScene?.screen, let layer = layer as? CAMetalLayer else { return }
        let scale = screen.nativeScale
        let now = CGSize(width: (bounds.width * scale).rounded(), height: (bounds.height * scale).rounded())
        guard now != size, now.width > 0, now.height > 0 else { return }
        size = now
        contentScaleFactor = scale
        layer.contentsScale = scale
        onSize?(layer, UInt32(now.width), UInt32(now.height), Double(screen.maximumFramesPerSecond))
    }
}
