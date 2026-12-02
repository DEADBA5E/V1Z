import SwiftUI

@main
struct V1ZApp: App {
    @StateObject private var model = RemoteModel()

    var body: some Scene {
        WindowGroup("V1Z") {
            ContentView()
                .environmentObject(model)
                .frame(minWidth: 1100, minHeight: 700)
        }
        .windowToolbarStyle(.unified)
        .commands {
            CommandMenu("Projector") {
                Button("Next Preset") { model.next() }
                Button("Previous Preset") { model.prev() }
                Button("Random Preset") { model.random() }
                Divider()
                Button("Take Cued Preset") { model.takeCued() }
                Button("Toggle Favorite") { model.toggleFavorite() }
                Divider()
                Button("Toggle Blackout") {
                    model.set(\.blackout, !(model.state?.settings.blackout ?? false), json: "blackout")
                }
                Button("Toggle Auto-advance") {
                    model.set(\.auto, !(model.state?.settings.auto ?? false), json: "auto")
                }
                Button("Toggle HUD") {
                    model.set(\.hud, !(model.state?.settings.hud ?? true), json: "hud")
                }
                Divider()
                Button("Reconnect") { model.reconnect() }
                    .keyboardShortcut("r", modifiers: [.command, .shift])
            }
        }
    }
}
