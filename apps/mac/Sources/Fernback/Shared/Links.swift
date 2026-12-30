import SwiftUI

extension Color {
    /// Fernback's own green, for the emblem. Controls use the accent color, which the user can change.
    static let fern = Color("AccentColor")
}

enum Links {
    static let help = URL(string: "https://github.com/zacharyk812/fernback#readme")!
    static let fullDiskAccess =
        URL(string: "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_AllFiles")!
    static let notifications =
        URL(string: "x-apple.systempreferences:com.apple.Notifications-Settings.extension")!
}
