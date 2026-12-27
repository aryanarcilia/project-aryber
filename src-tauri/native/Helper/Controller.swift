import Foundation

protocol FanDevice {
    func read() -> Sample
    func supports(_ i: Int) -> Bool
    func auto(_ i: Int) -> Bool
    func take(_ i: Int) -> Bool
    func target(_ i: Int, _ rpm: Int, write: Bool) -> Bool
}

extension Sensors: FanDevice {
    func supports(_ i: Int) -> Bool {
        smc.keyInfo("F\(i)Md")?.dataType == "ui8 " && smc.keyInfo("F\(i)Tg")?.dataType == "flt "
    }
    func auto(_ i: Int) -> Bool {
        let mode = "F\(i)Md"
        return smc.writeByte(mode, 0).isSuccess && smc.readInt(mode) == 0
    }
    func take(_ i: Int) -> Bool {
        smc.writeByte("F\(i)Md", 1).isSuccess
    }
    func target(_ i: Int, _ rpm: Int, write: Bool) -> Bool {
        let mode = "F\(i)Md", key = "F\(i)Tg"
        return smc.readInt(mode) == 1 &&
            (!write || smc.writeDouble(key, Double(rpm)).isSuccess) && smc.readInt(key) == rpm
    }
}

final class Controller: NSObject, FanService, NSXPCListenerDelegate {
    let sensors: FanDevice
    private let marker: URL
    init(sensors: FanDevice, marker: URL) {
        self.sensors = sensors
        self.marker = marker
    }
    let queue = DispatchQueue(label: "com.phucle.aryber.control")
    var profile: Curve?
    var deadline = Date.distantPast
    var held = Set<Int>()
    var smoothed: Double?
    var previous = [Int: Int]()
    var failure = ""
    var owner: UUID?

    func recover() {
        if let data = try? Data(contentsOf: marker), let ids = try? JSONDecoder().decode([Int].self, from: data) {
            held = Set(ids.filter { (0...1).contains($0) })
            reset("Interrupted session")
        }
        _ = sensors.read()
    }

    func reset(_ reason: String) {
        profile = nil
        smoothed = nil
        previous.removeAll()
        failure = reason
        for i in Array(held) {
            if sensors.auto(i) { held.remove(i) }
        }
        if held.isEmpty { try? FileManager.default.removeItem(at: marker) }
        else { failure = "Unable to verify automatic mode. Retrying recovery." }
    }

    func step() {
        guard let curve = profile else {
            if !held.isEmpty { reset(failure) }
            return
        }
        guard Date() < deadline else { reset("Lost heartbeat"); return }
        var sample = sensors.read()
        guard sample.fans.map({ $0.id }) == [0, 1], sample.temps["TCXC"] != nil, sample.temps["TCGC"] != nil,
              sample.fans.allSatisfy({ $0.actual > 0 && ($0.mode == 0 || (held.contains($0.id) && $0.mode == 1)) }) else {
            reset("Missing readings or conflicting fan mode"); return
        }
        if let load = sample.load {
            smoothed = smoothed.map { $0 * 0.65 + load * 0.35 } ?? load
            sample.load = smoothed
        }
        guard let targets = curve.targets(sample), !targets.isEmpty else {
            reset("Thermal protection, invalid curve or missing sensor"); return
        }
        if held.isEmpty {
            guard sample.fans.allSatisfy({ $0.mode == 0 && sensors.supports($0.id) }) else { reset("Unsupported fan hardware"); return }
            do { try JSONEncoder().encode(Array(targets.keys)).write(to: marker, options: .atomic) }
            catch { reset("Cannot prepare crash recovery"); return }
        }
        for (i, target) in targets {
            if !held.contains(i) {
                held.insert(i)
                guard sensors.take(i) else { reset("Control denied"); return }
            }
            let rpm = max(target, (previous[i] ?? target) - 180)
            guard sensors.target(i, rpm, write: previous[i] != rpm) else { reset("Fan target not confirmed"); return }
            previous[i] = rpm
        }
    }
    func apply(_ data: Data, reply: @escaping (String) -> Void) {
        queue.async {
            guard self.owner != nil, self.held.isEmpty, data.count <= 1024,
                  let curve = try? JSONDecoder().decode(Curve.self, from: data) else {
                reply("Controller unavailable or invalid profile"); return
            }
            self.profile = curve
            self.failure = ""
            self.deadline = Date().addingTimeInterval(4)
            self.step()
            reply(self.failure)
        }
    }
    func heartbeat(_ reply: @escaping (String) -> Void) {
        queue.async {
            guard self.profile != nil, Date() < self.deadline else {
                if self.profile != nil { self.reset("Expired control session") }
                reply(self.failure.isEmpty ? "Session ended" : self.failure)
                return
            }
            self.deadline = Date().addingTimeInterval(4)
            reply("")
        }
    }
    func releaseFans(_ reply: @escaping (String) -> Void) {
        queue.async { self.reset(""); reply(self.failure) }
    }
    func listener(_ listener: NSXPCListener, shouldAcceptNewConnection conn: NSXPCConnection) -> Bool {
        let id = UUID()
        guard queue.sync(execute: { () -> Bool in
            guard owner == nil else { return false }
            owner = id
            return true
        }) else { return false }
        conn.exportedInterface = NSXPCInterface(with: FanService.self)
        conn.exportedObject = self
        conn.invalidationHandler = { self.queue.async {
            if self.owner == id { self.reset("Disconnected"); self.owner = nil }
        } }
        conn.resume()
        return true
    }
}
