import AppKit

// The status item stays present while the main window is hidden.
final class AryberMenu: NSObject, NSMenuDelegate {
    static let shared = AryberMenu()
    private let display = DisplayController.shared
    private var item: NSStatusItem?
    var route: (@convention(c) (Int32) -> Void)?
    // Separate from the window's sampler so both keep their own CPU usage interval.
    private let sensors = Sensors()
    private let queue = DispatchQueue(label: "com.phucle.aryber.tray", qos: .utility)
    private var timer: Timer?
    private var sampling = false
    private var sample: Sample?
    private var rows = [NSMenuItem]()
    private let hiddenKey = "trayReadingsHidden"
    private var showReadings: Bool {
        get { !UserDefaults.standard.bool(forKey: hiddenKey) }
        set { UserDefaults.standard.set(!newValue, forKey: hiddenKey) }
    }

    func install() {
        guard item == nil else { return }
        let tray = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        // Resize a copy so the Dock keeps its full-resolution application icon.
        if let icon = NSApp.applicationIconImage?.copy() as? NSImage {
            icon.size = NSSize(width: 20, height: 20)
            icon.isTemplate = false
            icon.accessibilityDescription = "Aryber"
            tray.button?.image = icon
        } else { tray.button?.title = "A" }
        tray.button?.imagePosition = .imageLeading
        tray.button?.font = .monospacedDigitSystemFont(ofSize: 12, weight: .regular)
        tray.button?.toolTip = "Aryber"
        let menu = NSMenu()
        menu.autoenablesItems = false
        menu.delegate = self
        tray.menu = menu
        item = tray
        // Common mode keeps readings live while the menu is open.
        let timer = Timer(timeInterval: 2, repeats: true) { [weak self] _ in self?.update() }
        timer.tolerance = 0.5
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
        update()
    }

    private func update() {
        guard !sampling else { return }
        sampling = true
        queue.async {
            let latest = self.sensors.read()
            // The main queue also runs while the menu is being tracked.
            DispatchQueue.main.async {
                self.sampling = false
                self.sample = latest
                self.render()
                FanClient.shared.resumeIfReady(latest)
            }
        }
    }

    private func render() {
        guard let button = item?.button else { return }
        let text = showReadings ? sample?.trayTitle ?? "" : ""
        button.title = button.image == nil ? "A " + text : text.isEmpty ? "" : " " + text
        let lines = sample?.trayRows ?? []
        button.toolTip = (["Aryber"] + lines).joined(separator: "\n")
        for (row, line) in zip(rows, lines) { row.title = line }
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        func add(_ title: String, _ action: Selector?, _ enabled: Bool = true) {
            let entry = NSMenuItem(title: title, action: action, keyEquivalent: "")
            entry.target = self
            entry.isEnabled = enabled
            menu.addItem(entry)
        }
        // Choosing a reading opens Fan Control.
        for line in sample?.trayRows ?? [] { add(line, #selector(showFans)) }
        rows = menu.items
        if !rows.isEmpty { menu.addItem(.separator()) }
        add("Open Aryber", #selector(showApp))
        add("Open Fan Control", #selector(showFans))
        menu.addItem(.separator())
        if display.switching {
            add("Switching built-in display…", nil, false)
        } else if display.policy.requested || display.recovering ||
                    (!display.screens.active && display.screens.builtin != nil && display.screens.available && display.screens.unlocked && !display.conflict) {
            add("Turn On Built-in Display", #selector(turnOn))
        } else {
            let title = display.verified ? "Turn Off Built-in Display" : "Test Display Off for 15 Seconds"
            add(title, #selector(turnOff), display.canTurnOff)
        }
        if display.conflict { add("Quit standalone DisplayOff first", nil, false) }
        else if display.screens.external == 0 { add("No active external display", nil, false) }
        if !display.error.isEmpty { add(display.error, nil, false) }
        add("Keep Off After Unlock", #selector(toggleKeep))
        menu.items.last?.state = display.keep ? .on : .off
        add("Show Temperature and Fan Speed", #selector(toggleReadings))
        menu.items.last?.state = showReadings ? .on : .off
        add("Open at Login", #selector(toggleLogin), LoginItem.shared.available || LoginItem.shared.enabled)
        menu.items.last?.state = LoginItem.shared.enabled ? .on : .off
        add("Display Settings…", #selector(showDisplay))
        menu.addItem(.separator())
        add("Quit Aryber", #selector(quit))
        display.refresh()
    }

    @objc private func turnOn() { display.restore() }
    @objc private func turnOff() { if display.canTurnOff { display.turnOff() } }
    @objc private func toggleKeep() { display.keep.toggle() }
    @objc private func toggleReadings() { showReadings.toggle(); render() }
    @objc private func toggleLogin() { _ = LoginItem.shared.set(!LoginItem.shared.enabled) }
    @objc private func showApp() { route?(0) }
    @objc private func showFans() { route?(1) }
    @objc private func showDisplay() { route?(2) }
    @objc private func quit() { route?(3) }
}

@_cdecl("aryber_install_menu")
public func installMenu(_ callback: @escaping @convention(c) (Int32) -> Void) {
    AryberMenu.shared.route = callback
    LoginItem.shared.setUp()
    DisplayController.shared.start(resuming: true)
    FanClient.shared.beginResume()
    AryberMenu.shared.install()
}
