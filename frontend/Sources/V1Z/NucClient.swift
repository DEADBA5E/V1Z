import Foundation

// Models and HTTP client for the v1z control API on the Linux box (nuc/api.go).

struct RemoteSettings: Codable, Equatable {
    var auto: Bool
    var interval: Double
    var shuffle: Bool
    var beatSync: Bool
    var scope: String
    var transition: Double
    var blackout: Bool
    var hud: Bool
    var skipProblems: Bool
    var beatSensitivity: Double
    var grade: Double
    var gradeMode: String
    var favorites: [String]
    // Optional so the remote still works with a v1z that has no artwork layer.
    var artOpacity: Double?
    var artScale: Double?
    var artWarp: Double?
    var artKey: Double?
    var artScreen: Double?
    var artEffect: String?
}

struct RemotePreset: Codable, Hashable, Identifiable {
    var path: String
    var status: String?
    var flags: [String]?
    var p95: Double?
    var rating: String?

    var id: String { path }
    var name: String { (path as NSString).lastPathComponent.replacingOccurrences(of: ".milk", with: "") }
    var family: String { path.split(separator: "/").first.map(String.init) ?? "" }
    var folder: String { (path as NSString).deletingLastPathComponent }

    static let problemFlags: Set<String> = ["render-failure", "invalid-trace", "mostly-black", "possibly-static"]

    var isProblem: Bool {
        status == "failed" || rating == "reject" || !(Set(flags ?? []).isDisjoint(with: Self.problemFlags))
    }
}

struct RemoteTrack: Codable, Equatable {
    var connected: Bool
    var deck: Int?
    var title: String?
    var artist: String?
    var artwork: Bool
    var tempo: Double
    var recording: Bool
    var playing: Bool
}

struct RemoteAudio: Codable, Equatable {
    var source: String
    var level: Double
}

struct RemoteState: Codable, Equatable {
    var settings: RemoteSettings
    var current: RemotePreset?
    var changedAt: Int64
    var candidates: Int
    var total: Int
    var loadMs: Double
    var lastError: String?
    var families: [String]
    var fps: Double
    var audio: RemoteAudio
    var track: RemoteTrack
    var palette: [String]?
    var graded: Bool?
}

struct NucClient {
    var base: URL

    init?(host: String) {
        let trimmed = host.trimmingCharacters(in: .whitespaces)
        let withScheme = trimmed.contains("://") ? trimmed : "http://\(trimmed)"
        guard var components = URLComponents(string: withScheme), components.host != nil else { return nil }
        if components.port == nil { components.port = 8790 }
        guard let url = components.url else { return nil }
        base = url
    }

    private static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 4
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        return URLSession(configuration: config)
    }()

    private func url(_ path: String) -> URL { base.appendingPathComponent(path) }

    func state() async throws -> RemoteState {
        try await get("api/state")
    }

    func presets() async throws -> [RemotePreset] {
        try await get("api/presets")
    }

    func snapshot(width: Int) async throws -> Data {
        var components = URLComponents(url: url("api/snapshot.jpg"), resolvingAgainstBaseURL: false)!
        components.queryItems = [URLQueryItem(name: "w", value: String(width))]
        let (data, response) = try await Self.session.data(from: components.url!)
        try Self.check(response)
        return data
    }

    @discardableResult
    func post(_ path: String, _ body: [String: Any] = [:]) async throws -> RemoteState {
        var request = URLRequest(url: url(path))
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONSerialization.data(withJSONObject: body)
        let (data, response) = try await Self.session.data(for: request)
        try Self.check(response, data)
        return try JSONDecoder().decode(RemoteState.self, from: data)
    }

    private func get<T: Decodable>(_ path: String) async throws -> T {
        let (data, response) = try await Self.session.data(from: url(path))
        try Self.check(response, data)
        return try JSONDecoder().decode(T.self, from: data)
    }

    private static func check(_ response: URLResponse, _ data: Data = Data()) throws {
        guard let http = response as? HTTPURLResponse else { return }
        guard (200..<300).contains(http.statusCode) else {
            let text = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            throw NSError(domain: "V1Z", code: http.statusCode,
                          userInfo: [NSLocalizedDescriptionKey: text.isEmpty ? "HTTP \(http.statusCode)" : text])
        }
    }
}
