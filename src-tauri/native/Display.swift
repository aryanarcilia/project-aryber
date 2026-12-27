import AppKit

// Adapted from DisplayOff. Keep user intent separate from the recovery marker.
enum Display {
    typealias SetEnabled = @convention(c) (CGDisplayConfigRef?, CGDirectDisplayID, Bool) -> CGError
    typealias GetList = @convention(c) (UInt32, UnsafeMutablePointer<CGDirectDisplayID>?, UnsafeMutablePointer<UInt32>?) -> CGError

    static func symbol<T>(_ name: String, as type: T.Type) -> T? {
        dlsym(UnsafeMutableRawPointer(bitPattern: -2), name).map { unsafeBitCast($0, to: type) }
    }
    static let setEnabled = symbol("CGSConfigureDisplayEnabled", as: SetEnabled.self)
    static let cgsList = symbol("CGSGetDisplayList", as: GetList.self)
    static func read(_ f: (UInt32, UnsafeMutablePointer<CGDirectDisplayID>?, UnsafeMutablePointer<UInt32>?) -> CGError) -> [CGDirectDisplayID] {
        var ids = [CGDirectDisplayID](repeating: 0, count: 32)
        var n: UInt32 = 0
        guard f(32, &ids, &n) == .success else { return [] }
        return Array(ids.prefix(Int(min(n, 32))))
    }
    static var online: [CGDirectDisplayID] { read(CGGetOnlineDisplayList) }
    static var everything: [CGDirectDisplayID] { cgsList.map { read($0) } ?? [] }
    static var unlocked: Bool {
        guard let session = CGSessionCopyCurrentDictionary() as? [String: Any],
              session["kCGSSessionOnConsoleKey"] as? Bool == true else { return false }
        return session["CGSSessionScreenIsLocked"] as? Bool != true
    }
    @discardableResult
    static func set(_ id: CGDirectDisplayID, _ on: Bool) -> Bool {
        guard let setEnabled else { return false }
        var cfg: CGDisplayConfigRef?
        guard CGBeginDisplayConfiguration(&cfg) == .success else { return false }
        guard setEnabled(cfg, id, on) == .success else { CGCancelDisplayConfiguration(cfg); return false }
        return CGCompleteDisplayConfiguration(cfg, .forSession) == .success
    }
}

struct DisplayPolicy {
    var requested = false
    var sleeping = false
    var locked = false
    var stableAfter = 0.0
    var missingSince: Double?
    enum Action { case wait, restore, reapply, disconnect }
    mutating func next(now: Double, external: Bool, active: Bool, unlocked: Bool, keep: Bool) -> Action {
        guard requested else { return .wait }
        if sleeping || locked || !unlocked {
            missingSince = nil
            stableAfter = now + 3
            if !keep { return .disconnect }
            return !external && !active && !sleeping ? .restore : .wait
        }
        if !external {
            if missingSince == nil { missingSince = now }
            if now - (missingSince ?? now) >= 12 { return .disconnect }
            stableAfter = now + 3
            return active ? .wait : .restore
        }
        missingSince = nil
        guard active, now >= stableAfter else { return .wait }
        return keep ? .reapply : .disconnect
    }
}

// Restores a saved choice after launch or wake, once conditions hold for five seconds.
struct ResumeWindow {
    let expires: Double
    private var since: Double?
    enum Action { case wait, ready, expired }
    init(now: Double) { expires = now + 180 }
    mutating func next(now: Double, ok: Bool) -> Action {
        if now >= expires { return .expired }
        guard ok else { since = nil; return .wait }
        let start = since ?? now
        since = start
        return now - start >= 5 ? .ready : .wait
    }
    mutating func retry() { since = nil }
}

// CoreGraphics can wait on WindowServer for seconds during a mode change.
// Only the worker reads display state or starts configuration transactions.
struct ScreenState {
    var builtin: CGDirectDisplayID?
    var active = false
    var external = 0
    var available = false
    var unlocked = false
    var canDisable: Bool { available && unlocked && active && external > 0 && builtin != nil }
}

protocol DisplayDevice {
    func read() -> ScreenState
    func set(_ on: Bool, saved: CGDirectDisplayID?) -> Bool
}

struct MacDisplays: DisplayDevice {
    func read() -> ScreenState {
        let online = Display.online
        let builtin = online.first { CGDisplayIsBuiltin($0) != 0 }
        let external = online.filter { CGDisplayIsBuiltin($0) == 0 && CGDisplayIsActive($0) != 0 &&
            CGDisplayVendorNumber($0) != 0x756E_6B6E && CGDisplayIsAsleep($0) == 0 }
        return ScreenState(builtin: builtin, active: builtin.map { CGDisplayIsActive($0) != 0 } ?? false,
                           external: external.count, available: Display.setEnabled != nil, unlocked: Display.unlocked)
    }

    func set(_ on: Bool, saved: CGDirectDisplayID?) -> Bool {
        let state = read()
        if !on {
            guard state.canDisable, let id = state.builtin, id == saved else { return false }
            return Display.set(id, false)
        }
        if state.active { return true }
        let candidates = [saved, state.builtin].compactMap { $0 }
        let ids = candidates + Display.everything.filter { CGDisplayIsBuiltin($0) != 0 }
        var tried = Set<CGDirectDisplayID>()
        for id in ids where tried.insert(id).inserted {
            if CGDisplayIsBuiltin(id) == 0 && Display.online.contains(id) { continue }
            // A successful commit can take time to show up in the active list.
            if Display.set(id, true) { return true }
        }
        return false
    }
}

final class DisplayController: NSObject {
    static let shared = DisplayController()
    private let prefs: UserDefaults
    private let device: DisplayDevice
    private let worker = DispatchQueue(label: "com.phucle.aryber.displays", qos: .userInitiated)
    private var reading = false
    private var attempts = 0
    private var lastAttempt = -Double.infinity
    private var retryAfter = 0.0
    private var observedOff = false
    private var started = false
    private var resume: ResumeWindow?
    private let resumeKey = "resumeDisplayOff"
    private var quitReleased = false
    private var quitting: (() -> Void)?
    private(set) var screens = ScreenState()
    private(set) var switching = false
    private(set) var policy = DisplayPolicy()
    private(set) var deadline: Double?
    private(set) var error = ""
    var now: Double { ProcessInfo.processInfo.systemUptime }
    var verified: Bool { prefs.bool(forKey: "verified") }
    var keep: Bool {
        get { prefs.object(forKey: "keepAfterUnlock") as? Bool ?? true }
        set { prefs.set(newValue, forKey: "keepAfterUnlock") }
    }
    var recovering: Bool {
        get { prefs.bool(forKey: "isOff") }
        set { prefs.set(newValue, forKey: "isOff") }
    }
    var conflict: Bool {
        Bundle.main.bundleIdentifier != "local.displayoff" &&
            !NSRunningApplication.runningApplications(withBundleIdentifier: "local.displayoff").isEmpty
    }
    var canTurnOff: Bool {
        !switching && !recovering && !policy.requested && !policy.locked && !policy.sleeping &&
            !conflict && screens.canDisable
    }

    init(device: DisplayDevice = MacDisplays(), prefs: UserDefaults = .standard) {
        self.device = device
        self.prefs = prefs
    }

    func start(resuming: Bool = false) {
        guard !started else { return }
        started = true
        if resuming && keep && verified && prefs.bool(forKey: resumeKey) { resume = ResumeWindow(now: now) }
        let ws = NSWorkspace.shared.notificationCenter
        for name in [NSWorkspace.willSleepNotification, NSWorkspace.screensDidSleepNotification,
                     NSWorkspace.didWakeNotification, NSWorkspace.screensDidWakeNotification,
                     NSWorkspace.sessionDidBecomeActiveNotification, NSWorkspace.sessionDidResignActiveNotification] {
            ws.addObserver(self, selector: #selector(event(_:)), name: name, object: nil)
        }
        for name in ["com.apple.screenIsLocked", "com.apple.screenIsUnlocked"] {
            DistributedNotificationCenter.default().addObserver(self, selector: #selector(event(_:)), name: Notification.Name(name), object: nil)
        }
        NotificationCenter.default.addObserver(self, selector: #selector(event(_:)), name: NSApplication.didChangeScreenParametersNotification, object: nil)
        refresh()
        RunLoop.main.add(Timer(timeInterval: 1, repeats: true) { [weak self] _ in
            guard let self, self.policy.requested || self.recovering || self.resume != nil else { return }
            self.refresh()
        }, forMode: .common)
    }

    @objc func event(_ n: Notification) {
        if !Thread.isMainThread { DispatchQueue.main.async { self.event(n) }; return }
        switch n.name {
        case NSWorkspace.willSleepNotification, NSWorkspace.screensDidSleepNotification: policy.sleeping = true
        case NSWorkspace.didWakeNotification, NSWorkspace.screensDidWakeNotification: policy.sleeping = false
        case NSWorkspace.sessionDidResignActiveNotification, Notification.Name("com.apple.screenIsLocked"): policy.locked = true
        case NSWorkspace.sessionDidBecomeActiveNotification, Notification.Name("com.apple.screenIsUnlocked"):
            policy.locked = false
            policy.sleeping = false
        default: break
        }
        policy.stableAfter = now + 3
        if !keep && (policy.locked || policy.sleeping) && policy.requested { restore() }
        refresh()
        // Docks may enumerate their outputs after the initial notification.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.refresh() }
    }

    func refresh() {
        guard !switching, !reading else { return }
        reading = true
        worker.async {
            let state = self.device.read()
            DispatchQueue.main.async {
                self.reading = false
                if !self.switching { self.screens = state; self.reconcile() }
            }
        }
    }

    func turnOff(automatic: Bool = false) {
        guard (automatic || canTurnOff), !switching, screens.canDisable, !conflict, !policy.sleeping, !policy.locked, quitting == nil,
              let id = screens.builtin else { return }
        error = ""
        resume = nil
        // Saved before the switch starts, so quitting halfway through keeps the choice.
        if verified { prefs.set(true, forKey: resumeKey) }
        prefs.set(NSNumber(value: id), forKey: "builtinID")
        recovering = true
        observedOff = false
        policy.requested = true
        policy.stableAfter = now + 4
        attempts = 0
        change(false)
    }

    private func change(_ on: Bool) {
        guard !switching else { return }
        switching = true
        let saved = (prefs.object(forKey: "builtinID") as? NSNumber)?.uint32Value
        worker.async {
            if !on { self.prefs.synchronize() }
            let accepted = self.device.set(on, saved: saved)
            let state = self.device.read()
            DispatchQueue.main.async {
                self.screens = state
                self.switching = false
                if on {
                    self.attempts += 1
                    self.retryAfter = self.now + (accepted ? 2 : 0.75)
                } else if !accepted {
                    self.error = "The display change was declined. Check the external display."
                    self.policy.requested = false
                } else {
                    self.deadline = self.verified ? nil : self.now + 15
                    self.policy.stableAfter = self.now + 4
                }
                self.reconcile()
            }
        }
    }

    private func recover() {
        if screens.active {
            if observedOff && deadline != nil { prefs.set(true, forKey: "verified") }
            recovering = false
            deadline = nil
            attempts = 0
            if let done = quitting { quitting = nil; quitReleased = true; done() }
        } else if attempts >= 6 {
            error = "Unable to confirm recovery. Reconnect the display or close and reopen the lid."
            if let done = quitting { quitting = nil; quitReleased = true; done() }
        } else if now >= retryAfter { change(true) }
    }

    // Quitting keeps the saved choice. Any other recovery forgets it.
    func restore(forget: Bool = true) {
        resume = nil
        if forget { prefs.set(false, forKey: resumeKey) }
        if !recovering && !policy.requested && !switching && !screens.active && !conflict,
           let id = screens.builtin, screens.available, screens.unlocked {
            prefs.set(NSNumber(value: id), forKey: "builtinID")
            recovering = true
        }
        policy.requested = false
        policy.missingSince = nil
        attempts = 0
        retryAfter = 0
        if !switching && recovering {
            // Recheck on the worker, even if the cached state still says active.
            change(true)
        }
    }

    private func resumeOff() {
        guard var window = resume, quitting == nil else { return }
        let action = window.next(now: now, ok: canTurnOff)
        resume = action == .wait ? window : nil
        if action == .ready { turnOff(automatic: true) }
    }

    private func reconcile() {
        guard policy.requested else {
            if recovering { recover() } else { resumeOff() }
            return
        }
        if !screens.active && !policy.sleeping && screens.unlocked && screens.external > 0 { observedOff = true }
        if conflict || (deadline.map { now >= $0 || policy.locked || policy.sleeping } ?? false) {
            restore()
            return
        }
        switch policy.next(now: now, external: screens.external > 0, active: screens.active,
                           unlocked: screens.unlocked, keep: keep) {
        case .restore: recover()
        case .disconnect: restore()
        case .reapply:
            if !verified || now - lastAttempt < 10 || !observedOff {
                error = "Automatic switching paused. Check your displays and try again."
                restore()
            } else {
                lastAttempt = now
                turnOff(automatic: true)
            }
        case .wait: break
        }
    }

    // Let the main run loop keep processing events until recovery completes.
    func prepareToQuit(_ done: @escaping () -> Void) -> Bool {
        guard !quitReleased, recovering || switching else { return false }
        if quitting == nil {
            quitting = done
            restore(forget: false)
        }
        return true
    }

    func snapshot() -> [String: Any] {
        ["active": screens.active, "external": screens.external, "verified": verified,
         "available": screens.available && screens.unlocked, "requested": policy.requested,
         "recovering": recovering, "keep": keep, "conflict": conflict, "error": error,
         "canRestore": screens.builtin != nil && !screens.active && !conflict && screens.unlocked && screens.available,
         "switching": switching, "remaining": deadline.map { max(0, Int(ceil($0 - now))) } ?? 0]
    }
}
