import SwiftUI
import VJEngine

struct ContentView: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        NavigationSplitView {
            Sidebar()
                .navigationSplitViewColumnWidth(min: 200, ideal: 240)
        } content: {
            PresetList()
                .navigationSplitViewColumnWidth(min: 300, ideal: 380)
        } detail: {
            ControlPanel()
                .navigationSplitViewColumnWidth(min: 480, ideal: 560)
        }
        .toolbar {
            ToolbarItem(placement: .status) { ConnectionBadge() }
        }
    }
}

// MARK: - Sidebar

struct Sidebar: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        List(selection: $model.browse) {
            Section("Library") {
                Label("All Presets", systemImage: "square.grid.2x2")
                    .badge(model.presets.count)
                    .tag(BrowseScope.all)
                Label("Favorites", systemImage: "star")
                    .badge(model.favorites.count)
                    .tag(BrowseScope.favorites)
            }
            Section("Families") {
                OutlineGroup(model.families, children: \.children) { node in
                    FamilyRow(node: node)
                        .tag(BrowseScope.family(node.id))
                }
            }
        }
        .listStyle(.sidebar)
    }
}

struct FamilyRow: View {
    @EnvironmentObject var model: RemoteModel
    let node: FamilyNode

    var playing: Bool { model.state?.settings.scope == node.id }

    var body: some View {
        HStack(spacing: 6) {
            Text(node.name).lineLimit(1)
            Spacer(minLength: 4)
            Text("\(node.count)").foregroundStyle(.secondary).monospacedDigit().font(.caption)
            Button {
                model.playFamily(playing ? "" : node.id)
            } label: {
                Image(systemName: playing ? "play.circle.fill" : "play.circle")
                    .foregroundStyle(playing ? Color.accentColor : .secondary)
            }
            .buttonStyle(.plain)
            .help(playing ? "Projector is cycling this family. Click to cycle everything." : "Cycle this family on the projector")
        }
        .contextMenu {
            Button("Play Family on Projector") { model.playFamily(node.id) }
            Button("Play Everything") { model.playFamily("") }
        }
    }
}

// MARK: - Preset list

struct PresetList: View {
    @EnvironmentObject var model: RemoteModel

    var title: String {
        switch model.browse ?? .all {
        case .all: return "All Presets"
        case .favorites: return "Favorites"
        case .family(let f): return f.replacingOccurrences(of: "/", with: " › ")
        }
    }

    var body: some View {
        ScrollViewReader { proxy in
            List(model.visible, selection: $model.selection) { preset in
                PresetRow(preset: preset)
                    .tag(preset.id)
                    .id(preset.id)
            }
            .contextMenu(forSelectionType: RemotePreset.ID.self) { ids in
                if let id = ids.first, let preset = model.visible.first(where: { $0.id == id }) {
                    Button("Take to Projector") { model.take(preset) }
                    Button(model.favorites.contains(id) ? "Remove Favorite" : "Add Favorite") { model.toggleFavorite(id) }
                    Button("Play Family on Projector") { model.playFamily(preset.folder) }
                }
            } primaryAction: { ids in
                if let id = ids.first, let preset = model.visible.first(where: { $0.id == id }) {
                    model.take(preset)
                }
            }
            .onChange(of: model.selection) { _, id in
                model.cue(model.visible.first(where: { $0.id == id }))
            }
            .onChange(of: model.state?.current?.path) { _, path in
                if let path, model.visible.contains(where: { $0.id == path }) {
                    withAnimation { proxy.scrollTo(path, anchor: .center) }
                }
            }
        }
        .searchable(text: $model.search, placement: .toolbar, prompt: "Search presets")
        .navigationTitle(title)
        .navigationSubtitle("\(model.visible.count) presets")
        .toolbar {
            ToolbarItem {
                Toggle(isOn: $model.hideProblems) {
                    Label("Hide Problem Presets", systemImage: "exclamationmark.triangle")
                }
                .help("Hide presets the nuc profiling run flagged as failing, black or static")
            }
        }
    }
}

struct PresetRow: View {
    @EnvironmentObject var model: RemoteModel
    let preset: RemotePreset

    var live: Bool { model.state?.current?.path == preset.path }

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: live ? "dot.radiowaves.left.and.right" : "circle.fill")
                .font(live ? .body : .system(size: 4))
                .foregroundStyle(live ? Color.red : Color.secondary.opacity(0.4))
                .frame(width: 18)
            VStack(alignment: .leading, spacing: 2) {
                Text(preset.name).lineLimit(1).fontWeight(live ? .semibold : .regular)
                if model.browse == .all || model.browse == .favorites || model.search.isEmpty == false {
                    Text(preset.folder).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            Spacer(minLength: 4)
            ForEach(preset.flags ?? [], id: \.self) { flag in
                FlagBadge(flag: flag)
            }
            if model.favorites.contains(preset.path) {
                Image(systemName: "star.fill").foregroundStyle(.yellow).font(.caption)
            }
        }
        .padding(.vertical, 1)
    }
}

struct FlagBadge: View {
    let flag: String

    var short: String {
        switch flag {
        case "frame-spikes": return "spikes"
        case "dark-interval": return "dark"
        case "mostly-black": return "black"
        case "possibly-static": return "static"
        case "render-failure": return "fails"
        default: return flag
        }
    }

    var color: Color {
        RemotePreset.problemFlags.contains(flag) ? .red : (flag == "slow" ? .orange : .secondary)
    }

    var body: some View {
        Text(short)
            .font(.system(size: 9, weight: .medium))
            .padding(.horizontal, 5)
            .padding(.vertical, 1)
            .foregroundStyle(color)
            .background(color.opacity(0.12), in: Capsule())
            .help(flag)
    }
}

// MARK: - Control panel

struct ControlPanel: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                ProgramView()
                CueView()
                TransportView()
                AutoView()
                LookView()
                StatusView()
            }
            .padding(16)
        }
        .disabled(model.state == nil)
    }
}

struct Monitor<Content: View>: View {
    let label: String
    let tint: Color
    @ViewBuilder var content: Content

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.black
            content
            Text(label)
                .font(.caption2.weight(.bold))
                .padding(.horizontal, 6)
                .padding(.vertical, 2)
                .background(tint, in: RoundedRectangle(cornerRadius: 4))
                .foregroundStyle(.white)
                .padding(8)
        }
        .aspectRatio(16 / 9, contentMode: .fit)
        .clipShape(RoundedRectangle(cornerRadius: 8))
    }
}

struct ProgramView: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Monitor(label: "PROGRAM", tint: .red) {
                if let image = model.program {
                    Image(nsImage: image).resizable().aspectRatio(contentMode: .fit)
                } else {
                    Text(model.connected ? "Waiting for frames…" : "Not connected")
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            if let current = model.state?.current {
                HStack(alignment: .firstTextBaseline) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(current.name).font(.headline).lineLimit(1)
                        Text(current.folder).font(.caption).foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button { model.toggleFavorite() } label: {
                        Image(systemName: model.favorites.contains(current.path) ? "star.fill" : "star")
                    }
                    .buttonStyle(.borderless)
                    .help("Favorite (F)")
                }
            }
            if let track = model.state?.track, let title = track.title {
                HStack(spacing: 8) {
                    Image(systemName: "opticaldisc").foregroundStyle(.secondary)
                    Text(title).lineLimit(1)
                    if let artist = track.artist, !artist.isEmpty {
                        Text(artist).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer()
                    PaletteSwatches()
                }
                .font(.callout)
            }
        }
    }
}

struct PaletteSwatches: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array((model.state?.palette ?? []).enumerated()), id: \.offset) { _, hex in
                RoundedRectangle(cornerRadius: 2)
                    .fill(Color(hex: hex) ?? .gray)
                    .frame(width: 12, height: 12)
            }
        }
        .opacity(model.state?.graded == true ? 1 : 0.3)
        .help("Artwork palette the projector grades toward")
    }
}

struct CueSurface: NSViewRepresentable {
    func makeNSView(context: Context) -> VJSurfaceView { VJSurfaceView(vsync: false) }
    func updateNSView(_ nsView: VJSurfaceView, context: Context) {}
}

struct CueView: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Monitor(label: "CUE · LOCAL", tint: .blue) {
                if model.cued == nil {
                    Text("Select a preset to preview it here")
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else if model.cueMissing {
                    VStack(spacing: 8) {
                        Text("Not in the local preset folder").foregroundStyle(.secondary)
                        Button("Choose Folder…") { model.chooseLocalRoot() }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    CueSurface()
                }
            }
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(model.cued?.name ?? "Nothing cued").lineLimit(1)
                    if let error = model.cueError {
                        Text(error).font(.caption).foregroundStyle(.red).lineLimit(2)
                    } else if let cued = model.cued, let p95 = cued.p95 {
                        Text(String(format: "nuc p95 %.1f ms", p95)).font(.caption).foregroundStyle(.secondary)
                    }
                }
                Spacer()
                Button {
                    model.takeCued()
                } label: {
                    Label("Take", systemImage: "arrow.up.forward.app")
                }
                .keyboardShortcut(.defaultAction)
                .disabled(model.cued == nil)
                .help("Send the cued preset to the projector (Return)")
            }
        }
    }
}

struct TransportView: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        HStack(spacing: 8) {
            Button { model.prev() } label: { Label("Previous", systemImage: "backward.fill") }.help("Previous (←)")
            Button { model.random() } label: { Label("Random", systemImage: "shuffle") }.help("Random (Space)")
            Button { model.next() } label: { Label("Next", systemImage: "forward.fill") }.help("Next (→)")
            Spacer()
            Toggle(isOn: model.binding(\.hud, json: "hud", fallback: true)) {
                Label("HUD", systemImage: "rectangle.bottomthird.inset.filled")
            }
            .toggleStyle(.button)
            .help("Now-playing card and REC light (H)")
            Toggle(isOn: model.binding(\.blackout, json: "blackout", fallback: false)) {
                Label("Blackout", systemImage: "moon.fill")
            }
            .toggleStyle(.button)
            .tint(.red)
            .help("Fade the projector to black (B)")
        }
        .labelStyle(.titleAndIcon)
        .controlSize(.large)
    }
}

struct AutoView: View {
    @EnvironmentObject var model: RemoteModel

    var scopeLabel: String {
        let scope = model.state?.settings.scope ?? ""
        if scope.isEmpty { return "All families" }
        if scope == favoritesScope { return "Favorites" }
        return scope.replacingOccurrences(of: "/", with: " › ")
    }

    var body: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Toggle("Auto-advance", isOn: model.binding(\.auto, json: "auto", fallback: true))
                    Spacer()
                    Menu(scopeLabel) {
                        Button("All Families") { model.playFamily("") }
                        Button("Favorites") { model.playFamily(favoritesScope) }
                        Divider()
                        ForEach(model.families) { family in
                            Button(family.name) { model.playFamily(family.id) }
                        }
                    }
                    .fixedSize()
                    .help("Which presets the projector cycles through (↑/↓)")
                }
                LabeledSlider(title: "Every", value: model.binding(\.interval, json: "interval", fallback: 12),
                              range: 4...120, format: { "\(Int($0)) s" })
                HStack(spacing: 16) {
                    Toggle("Shuffle", isOn: model.binding(\.shuffle, json: "shuffle", fallback: true))
                    Toggle("Switch on the downbeat", isOn: model.binding(\.beatSync, json: "beatSync", fallback: true))
                    Toggle("Skip problem presets", isOn: model.binding(\.skipProblems, json: "skipProblems", fallback: true))
                }
                .font(.callout)
                if let st = model.state {
                    Text("\(st.candidates) of \(st.total) presets in rotation")
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            .padding(4)
        } label: {
            Text("Rotation")
        }
    }
}

struct LookView: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 10) {
                LabeledSlider(title: "Blend", value: model.binding(\.transition, json: "transition", fallback: 2),
                              range: 0...10, format: { $0 < 0.05 ? "Cut" : String(format: "%.1f s", $0) })
                HStack {
                    Text("Grade style").frame(width: 110, alignment: .leading)
                    Picker("Grade style", selection: model.binding(\.gradeMode, json: "gradeMode", fallback: "luma")) {
                        Text("Brightness (nuc)").tag("luma")
                        Text("Hue (Mac)").tag("hue")
                    }
                    .labelsHidden()
                    .pickerStyle(.segmented)
                    .help("Brightness recolours the whole frame into the artwork palette, like the old projector. Hue keeps scene hues the palette is close to, like the old Mac app.")
                }
                LabeledSlider(title: "Artwork grade", value: model.binding(\.grade, json: "grade", fallback: 0.72),
                              range: 0...1, format: { "\(Int($0 * 100))%" })
                LabeledSlider(title: "Beat sensitivity", value: model.binding(\.beatSensitivity, json: "beatSensitivity", fallback: 1),
                              range: 0...5, format: { String(format: "%.1f", $0) })
            }
            .padding(4)
        } label: {
            Text("Look")
        }
        if model.hasArtworkLayer {
            ArtworkLayerView()
        }
    }
}

struct ArtworkLayerView: View {
    @EnvironmentObject var model: RemoteModel

    private let percent: (Double) -> String = { "\(Int($0 * 100))%" }

    var body: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 10) {
                LabeledSlider(title: "Opacity", value: model.binding(\.artOpacity, json: "artOpacity", fallback: 0),
                              range: 0...1, format: { $0 < 0.005 ? "Off" : "\(Int($0 * 100))%" })
                    .help("Album artwork over the projection. Off hides it.")
                LabeledSlider(title: "Size", value: model.binding(\.artScale, json: "artScale", fallback: 0.5),
                              range: 0...1, format: percent)
                LabeledSlider(title: "Warp", value: model.binding(\.artWarp, json: "artWarp", fallback: 0.6),
                              range: 0...1, format: percent)
                    .help("How much the artwork follows the preset: flow, rotation, zoom, sphere and beat pulse, depending on the preset's code.")
                LabeledSlider(title: "Black key", value: model.binding(\.artKey, json: "artKey", fallback: 0),
                              range: 0...1, format: percent)
                    .help("Drops dark parts of the artwork so the projection shows through.")
                LabeledSlider(title: "Screen blend", value: model.binding(\.artScreen, json: "artScreen", fallback: 0.35),
                              range: 0...1, format: percent)
                    .help("0% lays the artwork over the projection; 100% adds it like light.")
                HStack {
                    Text("Effect").frame(width: 110, alignment: .leading)
                    Picker("Effect", selection: model.binding(\.artEffect, json: "artEffect", fallback: "off")) {
                        Text("None").tag("off")
                        Text("Vinyl").tag("vinyl")
                        Text("VHS").tag("vhs")
                        Text("DVD").tag("dvd")
                        Text("Pixel").tag("pixel")
                        Text("ASCII").tag("ascii")
                    }
                    .labelsHidden()
                    .pickerStyle(.segmented)
                }
            }
            .padding(4)
        } label: {
            Text("Artwork")
        }
    }
}

struct LabeledSlider: View {
    let title: String
    @Binding var value: Double
    let range: ClosedRange<Double>
    let format: (Double) -> String

    var body: some View {
        HStack {
            Text(title).frame(width: 110, alignment: .leading)
            Slider(value: $value, in: range)
            Text(format(value)).monospacedDigit().frame(width: 52, alignment: .trailing).foregroundStyle(.secondary)
        }
    }
}

struct StatusView: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("Projector host")
                    TextField("nuc", text: $model.host)
                        .textFieldStyle(.roundedBorder)
                        .frame(maxWidth: 200)
                        .onSubmit { model.reconnect() }
                    Spacer()
                }
                if let st = model.state {
                    Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 4) {
                        GridRow {
                            Text("Render").foregroundStyle(.secondary)
                            Text(String(format: "%.0f fps · last load %.0f ms", st.fps, st.loadMs))
                        }
                        GridRow {
                            Text("Audio").foregroundStyle(.secondary)
                            HStack {
                                Text(audioLabel(st.audio.source))
                                ProgressView(value: min(1, st.audio.level * 4)).frame(width: 80)
                            }
                        }
                        GridRow {
                            Text("Pro DJ Link").foregroundStyle(.secondary)
                            Text(st.track.connected
                                 ? (st.track.playing ? String(format: "playing · %.0f BPM", st.track.tempo) : "idle")
                                 : "onair not reachable")
                        }
                        GridRow {
                            Text("Recording").foregroundStyle(.secondary)
                            Text(st.track.recording ? "● recording" : "not recording")
                                .foregroundStyle(st.track.recording ? .red : .secondary)
                        }
                        if let error = st.lastError {
                            GridRow {
                                Text("Last error").foregroundStyle(.secondary)
                                Text(error).foregroundStyle(.orange).lineLimit(2)
                            }
                        }
                    }
                    .font(.callout)
                }
                if let error = model.lastError {
                    Text(error).font(.caption).foregroundStyle(.red)
                }
                Text("Keys: ←/→ preset · Space random · ↑/↓ family · Return take cue · B blackout · A auto · H HUD · F favorite")
                    .font(.caption).foregroundStyle(.secondary)
            }
            .padding(4)
        } label: {
            Text("Status")
        }
    }

    func audioLabel(_ source: String) -> String {
        switch source {
        case "pcm": return "DJM-V10 master"
        case "beat": return "Synthetic beat (no V10 audio)"
        default: return "No audio"
        }
    }
}

struct ConnectionBadge: View {
    @EnvironmentObject var model: RemoteModel

    var body: some View {
        HStack(spacing: 6) {
            Circle().fill(model.connected ? Color.green : Color.red).frame(width: 8, height: 8)
            Text(model.connected ? model.host : "\(model.host) offline").font(.callout)
        }
        .help(model.lastError ?? "Connected to the projector")
    }
}
