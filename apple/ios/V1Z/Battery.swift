import UIKit

final class Battery {
    func follow() {
        UIDevice.current.isBatteryMonitoringEnabled = true
        for name in [UIDevice.batteryLevelDidChangeNotification, UIDevice.batteryStateDidChangeNotification] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in self?.say() }
        }
        say()
    }

    private func say() {
        let device = UIDevice.current
        v1z_battery(Int32((device.batteryLevel * 100).rounded()), device.batteryState == .charging || device.batteryState == .full)
    }
}
