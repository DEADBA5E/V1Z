import Foundation
import Security

/// DEADSTREAM's session on this phone, read from the app group the two apps
/// share. iOS gives the group's container and its keychain items only to an
/// app signed with com.apple.security.application-groups naming the group.
enum Deadstream {
    static let group = "group.app.deadca7.stream"

    static func look() {
        let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
        let (status, token) = token()
        v1z_deadstream(container != nil, status, container.flatMap(server), token)
    }

    private static func token() -> (OSStatus, String?) {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "deadstream",
            kSecAttrAccount as String: "token",
            kSecAttrAccessGroup as String: group,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var found: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &found)
        return (status, (found as? Data).map { String(decoding: $0, as: UTF8.self) })
    }

    private static func server(in container: URL) -> String? {
        let saved = container.appendingPathComponent("Library/Preferences/\(group).plist")
        return NSDictionary(contentsOf: saved)?["server"] as? String
    }
}
