import AppKit
import ServiceManagement

final class FanClient: NSObject {
    static let shared = FanClient()
    private var connection: NSXPCConnection?
    var message = ""
    var active = false
    var pending = false
    var generation = 0
    private var timer: Timer?
    private let prefs = UserDefaults.standard
    private let savedKey = "fanProfile"
    private var resume: ResumeWindow?
    private(set) var profile: Any?
    // The last applied curve, kept until the user chooses System Auto.
    var saved: Data? { prefs.data(forKey: savedKey) }
    private let team = teamID()
    private let buildHash = codeHash()
    private var conflicts: Bool {
        NSWorkspace.shared.runningApplications.contains { app in
            let name = app.localizedName?.lowercased() ?? ""
            return app.bundleIdentifier == "com.crystalidea.macsfancontrol" ||
                ["macfanscontrol","macs fan control","autofansmac","smcfancontrol","tg pro","fan control","macfan"].contains(name)
        }
    }
    override init() {
        super.init()
        NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(stop), name: NSWorkspace.willSleepNotification, object: nil)
        NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(beginResume), name: NSWorkspace.didWakeNotification, object: nil)
    }
    @objc func beginResume() {
        if saved != nil { resume = ResumeWindow(now: ProcessInfo.processInfo.systemUptime) }
    }
    // Called with every menu bar sample. The helper repeats these checks before taking a fan.
    func resumeIfReady(_ sample: Sample) {
        guard var window = resume, !active, !pending else { return }
        guard let data = saved else { resume = nil; return }
        let ok = status == "ready" && sample.connected && !sample.thermalAlert && !sample.fans.isEmpty &&
            sample.fans.allSatisfy { $0.mode == 0 } && sample.temps.values.allSatisfy { $0 < 85 }
        switch window.next(now: ProcessInfo.processInfo.systemUptime, ok: ok) {
        case .wait: resume = window
        case .ready:
            window.retry()
            resume = window
            apply(data)
        case .expired:
            resume = nil
            if status == "ready" { message = "The last fan curve was not restored. Check the readings, then apply it again." }
        }
    }
    var status: String {
        if conflicts { return "conflict" }
        guard #available(macOS 13, *), machineModel() == "MacBookPro16,2",
              Bundle.main.bundleURL.pathExtension == "app" else { return "preview" }
        guard team != nil else {
            // The local installer pairs the helper with one exact app build.
            guard let plist = NSDictionary(contentsOfFile: "/Library/LaunchDaemons/" + serviceID + ".plist"),
                  let args = plist["ProgramArguments"] as? [String] else { return "preview" }
            return buildHash != nil && args.last == buildHash ? "ready" : "outdated"
        }
        guard FileManager.default.fileExists(atPath: Bundle.main.bundlePath + "/Contents/Library/LaunchDaemons/" + serviceID + ".plist")
              else { return "preview" }
        switch SMAppService.daemon(plistName: serviceID + ".plist").status {
        case .enabled: return "ready"
        case .requiresApproval: return "approval"
        default: return "install"
        }
    }
    private func finish(_ reason: String) {
        generation += 1
        message = reason
        pending = false
        active = false
        profile = nil
        timer?.invalidate()
        timer = nil
        connection?.invalidate()
        connection = nil
    }
    private func proxy(_ conn: NSXPCConnection) -> FanService? {
        let g = generation
        return conn.remoteObjectProxyWithErrorHandler { err in
            DispatchQueue.main.async { if g == self.generation { self.finish(err.localizedDescription) } }
        } as? FanService
    }
    @objc func stop() {
        guard let conn = connection else { return }
        generation += 1
        let g = generation
        timer?.invalidate()
        pending = true
        proxy(conn)?.releaseFans { reason in
            DispatchQueue.main.async { if g == self.generation { self.finish(reason) } }
        }
        timeout(g)
    }
    private func timeout(_ g: Int) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
            if g == self.generation && self.pending { self.finish("No helper response. Check fan mode.") }
        }
    }
    func request(_ action: String, _ data: Data) {
        if action == "auto" {
            prefs.removeObject(forKey: savedKey)
            resume = nil
            stop()
            return
        }
        guard !active && !pending, #available(macOS 13, *) else { return }
        if action == "install" && status == "install" {
            do { try SMAppService.daemon(plistName: serviceID + ".plist").register() }
            catch { message = error.localizedDescription }
            return
        }
        if action == "apply" { resume = nil; apply(data) }
    }
    private func apply(_ data: Data) {
        guard #available(macOS 13, *), !active, !pending, status == "ready", data.count <= 1024 else { return }
        let conn = NSXPCConnection(machServiceName: serviceID, options: .privileged)
        // Only root can register this name in the system domain, which protects the local helper.
        conn.setCodeSigningRequirement(team.map { signature(serviceID, $0) } ?? "identifier \"\(serviceID)\"")
        conn.remoteObjectInterface = NSXPCInterface(with: FanService.self)
        generation += 1
        let g = generation
        conn.interruptionHandler = { DispatchQueue.main.async {
            if g == self.generation { self.finish("Fan helper disconnected. Verify automatic mode.") }
        } }
        connection = conn
        conn.resume()
        pending = true
        message = ""
        timeout(g)
        proxy(conn)?.apply(data) { error in
            DispatchQueue.main.async {
                guard g == self.generation else { return }
                guard error.isEmpty else { self.finish(error); return }
                self.active = true
                self.resume = nil
                self.profile = try? JSONSerialization.jsonObject(with: data)
                self.prefs.set(data, forKey: self.savedKey)
                self.pending = false
                let timer = Timer(timeInterval: 1, repeats: true) { _ in
                    if self.conflicts { self.stop(); return }
                    self.proxy(conn)?.heartbeat { reason in
                        DispatchQueue.main.async {
                            if g == self.generation && !reason.isEmpty { self.finish(reason) }
                        }
                    }
                }
                RunLoop.main.add(timer, forMode: .common)
                self.timer = timer
            }
        }
    }
}

private let sensorQueue = DispatchQueue(label: "com.phucle.aryber.readings")
private let sensors = Sensors()
private func json(_ object: Any) -> UnsafeMutablePointer<CChar>? {
    guard let data = try? JSONSerialization.data(withJSONObject: object) else { return nil }
    return strdup(String(decoding: data, as: UTF8.self))
}

// Display and client commands are dispatched on the app main thread. Sensor I/O is separate.
@_cdecl("aryber_hardware")
public func hardware(_ command: UnsafePointer<CChar>, _ payload: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    let action = String(cString: command)
    if action == "sample" {
        return sensorQueue.sync {
            guard let data = try? JSONEncoder().encode(sensors.read()) else { return nil }
            return strdup(String(decoding: data, as: UTF8.self))
        }
    }
    let display = DisplayController.shared
    if action == "prepareQuit" {
        FanClient.shared.stop()
        let pending = display.prepareToQuit { AryberMenu.shared.route?(3) }
        return json(["pending": pending])
    }
    if action.hasPrefix("display") {
        display.start()
        switch action {
        case "displayOff": if display.canTurnOff { display.turnOff() }
        case "displayOn": display.restore()
        case "displayKeep": display.keep = String(cString: payload) == "true"
        default: display.refresh()
        }
        return json(display.snapshot())
    }
    if action.hasPrefix("login") {
        let failure = action == "loginSet" ? LoginItem.shared.set(String(cString: payload) == "true") : ""
        return json(["enabled": LoginItem.shared.enabled, "available": LoginItem.shared.available, "error": failure])
    }
    let client = FanClient.shared
    if action != "status" { client.request(action, Data(String(cString: payload).utf8)) }
    return json(["status": client.status, "active": client.active, "pending": client.pending, "message": client.message,
                 "restore": client.saved != nil, "profile": client.profile ?? NSNull()])
}

@_cdecl("aryber_free")
public func releaseString(_ string: UnsafeMutablePointer<CChar>) { free(string) }
