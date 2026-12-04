import AppKit
import SwiftUI
import VJEngine

/// One row in the sidebar: a family ("Reaction") or a subfamily ("Reaction/Feedback").
struct FamilyNode: Identifiable, Hashable {
    var id: String
    var name: String
    var count: Int
    var children: [FamilyNode]?
}

enum BrowseScope: Hashable {
    case all
    case favorites
    case family(String)
}

let favoritesScope = "@favorites"

@MainActor
final class RemoteModel: ObservableObject {
    // Connection
    @AppStorage("host") var host = "nuc"
    @Published var connected = false
    @Published var lastError: String?

    // Projector state
    @Published var state: RemoteState? {
        didSet { gradeCue() }
    }
    @Published var program: NSImage?

    // Library
    @Published var presets: [RemotePreset] = []
    @Published var families: [FamilyNode] = []
    @Published var browse: BrowseScope? = .all { didSet { refilter() } }
    @Published var search = "" { didSet { refilter() } }
    @AppStorage("hideProblems") var hideProblems = true { didSet { refilter() } }
    @Published private(set) var visible: [RemotePreset] = []
    @Published var selection: RemotePreset.ID?

    // Cue: a local projectM render of the selected preset.
    @AppStorage("localPresets") var localRoot = defaultLocalRoot
    @Published var cued: RemotePreset?
    @Published var cueMissing = false
    @Published var cueError: String?

    static var defaultLocalRoot: String {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        return base.appendingPathComponent("DEADCA7/presets-cream-of-the-crop").path
    }

    private var client: NucClient?
    private var pollTask: Task<Void, Never>?
    private var programTask: Task<Void, Never>?
    private var keyMonitor: Any?
    private var settingsInFlight = 0

    let engine = VJEngine.shared

    init() {
        engine.demoAudio = true
        engine.renderWidth = 960
        engine.renderHeight = 540
        engine.transitionSeconds = 0.5
        engine.presetFailed = { [weak self] _, message in
            Task { @MainActor in self?.cueError = message }
        }
        engine.presetLoaded = { [weak self] _, _ in
            Task { @MainActor in self?.cueError = nil }
        }
        engine.setTextureSearchPaths([(localRoot as NSString).deletingLastPathComponent + "/Textures", localRoot])
        engine.start()
        installKeys()
        reconnect()
    }

    // MARK: Connection and polling

    func reconnect() {
        pollTask?.cancel()
        programTask?.cancel()
        client = NucClient(host: host)
        connected = false
        guard let client else {
            lastError = "Invalid host"
            return
        }
        pollTask = Task { [weak self] in
            var loadedPresets = false
            while !Task.isCancelled {
                do {
                    if !loadedPresets {
                        let list = try await client.presets()
                        self?.setPresets(list)
                        loadedPresets = true
                    }
                    let st = try await client.state()
                    self?.apply(st)
                } catch {
                    self?.fail(error)
                }
                try? await Task.sleep(for: .milliseconds(700))
            }
        }
        programTask = Task { [weak self] in
            while !Task.isCancelled {
                if NSApp.isActive, let data = try? await client.snapshot(width: 960), let image = NSImage(data: data) {
                    await MainActor.run { self?.program = image }
                    try? await Task.sleep(for: .milliseconds(120))
                } else {
                    try? await Task.sleep(for: .milliseconds(600))
                }
            }
        }
    }

    private func setPresets(_ list: [RemotePreset]) {
        presets = list
        families = Self.buildFamilies(list)
        refilter()
    }

    private func apply(_ st: RemoteState) {
        if !connected { NSLog("V1Z: connected to %@", client?.base.absoluteString ?? host) }
        connected = true
        lastError = nil
        // Don't let a poll that raced a settings change snap a slider back.
        if settingsInFlight > 0, let current = state {
            var merged = st
            merged.settings = current.settings
            state = merged
        } else {
            state = st
        }
        if browse == .favorites { refilter() }
    }

    private func fail(_ error: Error) {
        if connected || lastError != error.localizedDescription {
            NSLog("V1Z: %@ unreachable: %@", client?.base.absoluteString ?? host, error.localizedDescription)
        }
        connected = false
        lastError = error.localizedDescription
    }

    // MARK: Library

    static func buildFamilies(_ list: [RemotePreset]) -> [FamilyNode] {
        var counts: [String: Int] = [:]
        var subs: [String: [String: Int]] = [:]
        for p in list {
            let parts = p.path.split(separator: "/").map(String.init)
            guard let family = parts.first else { continue }
            counts[family, default: 0] += 1
            if parts.count > 2 {
                subs[family, default: [:]]["\(family)/\(parts[1])", default: 0] += 1
            }
        }
        return counts.keys.sorted().map { family in
            let children = (subs[family] ?? [:]).keys.sorted().map { key in
                FamilyNode(id: key, name: (key as NSString).lastPathComponent, count: subs[family]![key]!, children: nil)
            }
            return FamilyNode(id: family, name: family, count: counts[family]!, children: children.isEmpty ? nil : children)
        }
    }

    var favorites: Set<String> { Set(state?.settings.favorites ?? []) }

    func refilter() {
        let query = search.trimmingCharacters(in: .whitespaces).lowercased()
        let favs = favorites
        visible = presets.filter { p in
            switch browse ?? .all {
            case .all: break
            case .favorites: if !favs.contains(p.path) { return false }
            case .family(let f): if !p.path.hasPrefix(f + "/") { return false }
            }
            if hideProblems && p.isProblem { return false }
            if !query.isEmpty && !p.path.lowercased().contains(query) { return false }
            return true
        }
    }

    // MARK: Projector actions

    private func send(_ path: String, _ body: [String: Any] = [:]) {
        guard let client else { return }
        Task {
            do {
                let st = try await client.post(path, body)
                apply(st)
            } catch {
                lastError = error.localizedDescription
            }
        }
    }

    func take(_ preset: RemotePreset) { send("api/preset", ["path": preset.path]) }
    func takeCued() { if let cued { take(cued) } }
    func next() { send("api/next") }
    func prev() { send("api/prev") }
    func random() { send("api/random") }

    func toggleFavorite(_ path: String? = nil) {
        guard let path = path ?? state?.current?.path else { return }
        send("api/favorite", ["path": path, "on": !favorites.contains(path)])
    }

    /// Change projector settings. Updates the local copy first so controls feel immediate.
    func set<V>(_ key: WritableKeyPath<RemoteSettings, V>, _ value: V, json name: String) {
        guard var st = state else { return }
        st.settings[keyPath: key] = value
        state = st
        guard let client else { return }
        settingsInFlight += 1
        Task {
            defer { settingsInFlight -= 1 }
            do {
                let result = try await client.post("api/settings", [name: value])
                if settingsInFlight == 1 { apply(result) }
            } catch {
                lastError = error.localizedDescription
            }
        }
    }

    func binding<V>(_ key: WritableKeyPath<RemoteSettings, V>, json name: String, fallback: V) -> Binding<V> {
        Binding(
            get: { self.state?.settings[keyPath: key] ?? fallback },
            set: { self.set(key, $0, json: name) }
        )
    }

    func binding<V>(_ key: WritableKeyPath<RemoteSettings, V?>, json name: String, fallback: V) -> Binding<V> {
        Binding(
            get: { self.state?.settings[keyPath: key] ?? fallback },
            set: { self.set(key, $0, json: name) }
        )
    }

    var hasArtworkLayer: Bool { state?.settings.artOpacity != nil }

    /// Grade the cue monitor with the projector's current palette and settings.
    private func gradeCue() {
        guard let st = state, st.graded == true, let hex = st.palette, hex.count == 9 else {
            engine.setPalette(nil, amount: 0, mode: 0)
            return
        }
        let rgb = hex.flatMap { h -> [Float] in
            let v = UInt32(h.dropFirst(), radix: 16) ?? 0
            return [Float((v >> 16) & 0xff) / 255, Float((v >> 8) & 0xff) / 255, Float(v & 0xff) / 255]
        }
        rgb.withUnsafeBufferPointer { buf in
            engine.setPalette(buf.baseAddress, amount: st.settings.grade, mode: st.settings.gradeMode == "hue" ? 1 : 0)
        }
    }

    func playFamily(_ scope: String) { set(\.scope, scope, json: "scope") }

    func stepFamily(_ delta: Int) {
        let names = families.map(\.id)
        guard !names.isEmpty else { return }
        let current = state?.settings.scope ?? ""
        let top = current.split(separator: "/").first.map(String.init) ?? ""
        let order = [""] + names
        let index = order.firstIndex(of: top) ?? 0
        let next = order[(index + delta + order.count) % order.count]
        playFamily(next)
    }

    // MARK: Cue

    func cue(_ preset: RemotePreset?) {
        cued = preset
        cueError = nil
        guard let preset else { return }
        let path = (localRoot as NSString).appendingPathComponent(preset.path)
        cueMissing = !FileManager.default.fileExists(atPath: path)
        if !cueMissing { engine.loadPreset(atPath: path) }
    }

    func chooseLocalRoot() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.prompt = "Use Folder"
        panel.message = "Choose the folder that holds the same preset families as the projector"
        if panel.runModal() == .OK, let url = panel.url {
            localRoot = url.path
            engine.setTextureSearchPaths([url.deletingLastPathComponent().appendingPathComponent("Textures").path, url.path])
            cue(cued)
        }
    }

    // MARK: Keyboard

    private func installKeys() {
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self else { return event }
            if NSApp.keyWindow?.firstResponder is NSText { return event }
            if !event.modifierFlags.intersection([.command, .control, .option]).isEmpty { return event }
            switch event.keyCode {
            case 124: self.next(); return nil
            case 123: self.prev(); return nil
            case 126: self.stepFamily(-1); return nil
            case 125: self.stepFamily(1); return nil
            case 49: self.random(); return nil
            case 36, 76: self.takeCued(); return nil
            default: break
            }
            switch event.charactersIgnoringModifiers?.lowercased() {
            case "b": self.set(\.blackout, !(self.state?.settings.blackout ?? false), json: "blackout"); return nil
            case "a": self.set(\.auto, !(self.state?.settings.auto ?? false), json: "auto"); return nil
            case "h": self.set(\.hud, !(self.state?.settings.hud ?? true), json: "hud"); return nil
            case "f": self.toggleFavorite(); return nil
            default: return event
            }
        }
    }
}

extension Color {
    init?(hex: String) {
        var s = hex.trimmingCharacters(in: .whitespaces)
        if s.hasPrefix("#") { s.removeFirst() }
        guard s.count == 6, let v = UInt32(s, radix: 16) else { return nil }
        self.init(red: Double((v >> 16) & 0xff) / 255, green: Double((v >> 8) & 0xff) / 255, blue: Double(v & 0xff) / 255)
    }
}
