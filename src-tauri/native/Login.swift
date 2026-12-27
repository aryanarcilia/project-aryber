import Foundation

// A per-user LaunchAgent works for ad-hoc builds and survives rebuilds.
// Going through `open` lets LaunchServices prevent a second copy of the app.
struct LoginItem {
    static let shared = LoginItem()
    var bundle = Bundle.main.bundlePath
    var folder = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/LaunchAgents")
    var prefs = UserDefaults.standard
    private let label = "com.phucle.aryber.login"
    private var file: URL { folder.appendingPathComponent(label + ".plist") }

    var available: Bool { bundle.hasPrefix("/Applications/") && bundle.hasSuffix(".app") }
    var enabled: Bool { FileManager.default.fileExists(atPath: file.path) }

    // On by default for an installed app. A later choice by the user always wins.
    func setUp() {
        if available && prefs.object(forKey: "loginChosen") == nil { _ = set(true) }
    }

    func set(_ on: Bool) -> String {
        do {
            if on {
                guard available else { return "Install Aryber in Applications first." }
                let job: [String: Any] = [
                    "Label": label, "RunAtLoad": true, "LimitLoadToSessionType": "Aqua",
                    "ProgramArguments": ["/usr/bin/open", "-g", bundle, "--args", "--login"],
                ]
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                // launchd reads this at the next login. Loading it now would reopen the app.
                try PropertyListSerialization.data(fromPropertyList: job, format: .xml, options: 0)
                    .write(to: file, options: .atomic)
            } else if enabled { try FileManager.default.removeItem(at: file) }
            prefs.set(true, forKey: "loginChosen")
            return ""
        } catch { return error.localizedDescription }
    }
}
