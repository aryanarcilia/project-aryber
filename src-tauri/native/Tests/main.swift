import Foundation
import CoreGraphics

var policy = DisplayPolicy()
policy.requested = true
for cycle in 1...10 {
    let time = Double(cycle * 20)
    policy.locked = true
    policy.sleeping = true
    precondition(policy.next(now: time, external: false, active: false, unlocked: false, keep: true) == .wait)
    policy.sleeping = false
    precondition(policy.next(now: time + 1, external: false, active: false, unlocked: false, keep: true) == .restore)
    policy.locked = false
    precondition(policy.next(now: time + 2, external: true, active: true, unlocked: true, keep: true) == .wait)
    precondition(policy.next(now: time + 6, external: true, active: true, unlocked: true, keep: true) == .reapply)
    precondition(policy.next(now: time + 7, external: true, active: false, unlocked: true, keep: true) == .wait)
}
precondition(policy.next(now: 300, external: false, active: false, unlocked: true, keep: true) == .restore)
precondition(policy.next(now: 313, external: false, active: true, unlocked: true, keep: true) == .disconnect)
policy.requested = false
precondition(policy.next(now: 320, external: true, active: true, unlocked: true, keep: true) == .wait)
policy.requested = true
precondition(policy.next(now: 330, external: true, active: true, unlocked: false, keep: false) == .disconnect)

var sample = Sample(fans: [FanReading(id: 0, min: 1250, max: 6336, actual: 2300, mode: 0),
                           FanReading(id: 1, min: 1350, max: 6864, actual: 2400, mode: 0)],
                    temps: ["TCXC":65, "TCGC":65], load: 65, thermalAlert: false, model: "test", connected: true)
precondition(sample.trayTitle == "65°  2400 RPM")
precondition(sample.trayRows == ["CPU: 65 °C", "GPU: 65 °C", "Fan 1: 2300 RPM · Auto", "Fan 2: 2400 RPM · Auto"])
let noSensors = Sample(fans: [], temps: [:], load: nil, thermalAlert: false, model: "test", connected: false)
precondition(noSensors.trayTitle.isEmpty && noSensors.trayRows == ["CPU: —", "GPU: —"])
for focus in ["TCXC", "TCGC", "load"] {
    let curve = Curve(fan: -1, focus: focus, low: 50, high: 80, minRPM: 2000, maxRPM: 5000)
    precondition(curve.targets(sample) == [0:3500, 1:3500])
}
let usage = Curve(fan: 1, focus: "load", low: 20, high: 80, minRPM: 2000, maxRPM: 5000)
sample.load = 95
precondition(usage.targets(sample) == [1:5000])
sample.load = 10
precondition(usage.targets(sample) == [1:2000])
sample.thermalAlert = true
precondition(usage.targets(sample) == nil)
sample.thermalAlert = false
sample.temps["TCGC"] = 96
precondition(usage.targets(sample) == nil)
sample.temps["TCGC"] = nil
precondition(Curve(fan: -1, focus: "TCGC", low: 20, high: 80, minRPM: 2000, maxRPM: 5000).targets(sample) == nil)
precondition(Curve(fan: -1, focus: "load", low: 20, high: 20, minRPM: 2000, maxRPM: 5000).targets(sample) == nil)
precondition(Curve(fan: -1, focus: "load", low: 20, high: 80, minRPM: 1250, maxRPM: 5000).targets(sample) == nil)
sample.load = nil
precondition(usage.targets(sample) == nil)
print("Display transitions, fan curves, hardware bounds and thermal overrides passed")
if CommandLine.arguments.contains("--read-only") {
    let source = Sensors()
    _ = source.read()
    usleep(500000)
    let actual = source.read()
    print("Sensors:", String(decoding: try JSONEncoder().encode(actual), as: UTF8.self))
    print("Display session unlocked:", Display.unlocked, "external:", MacDisplays().read().external)
}

final class SimulatedFans: FanDevice {
    var readings = Sample(fans: [FanReading(id: 0, min: 1250, max: 6336, actual: 2300, mode: 0),
                                FanReading(id: 1, min: 1350, max: 6864, actual: 2400, mode: 0)],
                          temps: ["TCXC":65, "TCGC":65], load: 50, thermalAlert: false, model: "test", connected: true)
    var manual = Set<Int>()
    var writes = [Int:Int]()
    var denyControl = false
    var denyRecovery = false
    func read() -> Sample { readings }
    func supports(_ i: Int) -> Bool { true }
    func auto(_ i: Int) -> Bool {
        if denyRecovery { return false }
        manual.remove(i)
        return true
    }
    func take(_ i: Int) -> Bool { manual.insert(i); return true }
    func target(_ i: Int, _ rpm: Int, write: Bool) -> Bool {
        if write { writes[i] = rpm }
        return !denyControl
    }
}

let device = SimulatedFans()
let marker = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
let control = Controller(sensors: device, marker: marker)
func begin() {
    control.profile = usage
    control.deadline = Date().addingTimeInterval(4)
    control.step()
}
begin()
precondition(device.manual == [1] && device.writes[1] == 3500)
control.deadline = .distantPast
control.step()
precondition(device.manual.isEmpty && control.profile == nil)
begin()
device.readings.temps["TCGC"] = 98
control.step()
precondition(device.manual.isEmpty)
device.readings.temps["TCGC"] = 65
device.denyControl = true
begin()
precondition(device.manual.isEmpty)
device.denyControl = false
begin()
device.denyRecovery = true
control.reset("lost session")
precondition(control.held == [1] && FileManager.default.fileExists(atPath: marker.path))
device.denyRecovery = false
let restarted = Controller(sensors: device, marker: marker)
restarted.recover()
precondition(device.manual.isEmpty && !FileManager.default.fileExists(atPath: marker.path))
print("Simulated helper passed heartbeat expiry, thermal override, failed writes and crash recovery")

// Simulate a slow WindowServer commit. No real screen is toggled.
final class DelayedDisplay: DisplayDevice {
    var active = true
    var commands = [Bool]()
    func read() -> ScreenState {
        precondition(!Thread.isMainThread)
        return ScreenState(builtin: 42, active: active, external: 1, available: true, unlocked: true)
    }
    func set(_ on: Bool, saved: UInt32?) -> Bool {
        precondition(!Thread.isMainThread && saved == 42)
        usleep(250_000)
        commands.append(on)
        active = on
        return true
    }
}
func waitFor(_ limit: Double = 5, _ ready: () -> Bool) {
    let end = Date().addingTimeInterval(limit)
    while !ready() && Date() < end {
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
    }
    precondition(ready())
}
let fakeDisplay = DelayedDisplay()
let suite = UUID().uuidString
let testPrefs = UserDefaults(suiteName: suite)!
let panel = DisplayController(device: fakeDisplay, prefs: testPrefs)
panel.refresh()
waitFor { panel.canTurnOff }
panel.turnOff()
panel.turnOff()
precondition(panel.switching)
var responsive = false
DispatchQueue.main.async { responsive = panel.switching }
waitFor { !panel.switching }
precondition(responsive && !panel.screens.active && panel.deadline != nil)
panel.restore()
precondition(panel.switching)
waitFor { !panel.recovering }
precondition(panel.verified && fakeDisplay.commands == [false, true])
panel.turnOff()
var finished = false
precondition(panel.prepareToQuit { finished = true })
waitFor { finished }
precondition(panel.screens.active && fakeDisplay.commands == [false, true, false, true])

// Quitting while off keeps the choice. The next launch waits, then applies it once.
let relaunched = DisplayController(device: fakeDisplay, prefs: testPrefs)
relaunched.start(resuming: true)
RunLoop.main.run(until: Date().addingTimeInterval(3))
precondition(fakeDisplay.commands.count == 4)
waitFor(9) { !relaunched.screens.active && !relaunched.switching }
precondition(fakeDisplay.commands.suffix(1) == [false] && relaunched.deadline == nil)
relaunched.restore()
waitFor { !relaunched.recovering }
let forgotten = DisplayController(device: fakeDisplay, prefs: testPrefs)
forgotten.start(resuming: true)
RunLoop.main.run(until: Date().addingTimeInterval(7))
precondition(fakeDisplay.commands.count == 6 && forgotten.screens.active)
print("Display choice survives quit, resumes once and is forgotten after manual recovery")

var window = ResumeWindow(now: 0)
precondition(window.next(now: 1, ok: true) == .wait && window.next(now: 4, ok: false) == .wait)
precondition(window.next(now: 5, ok: true) == .wait && window.next(now: 10, ok: true) == .ready)
window.retry()
precondition(window.next(now: 11, ok: true) == .wait && window.next(now: 180, ok: true) == .expired)

let agents = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
var login = LoginItem(bundle: "/Applications/Aryber.app", folder: agents, prefs: testPrefs)
login.setUp()
let job = NSDictionary(contentsOf: agents.appendingPathComponent("com.phucle.aryber.login.plist"))
precondition(login.enabled && job?["ProgramArguments"] as? [String] == ["/usr/bin/open", "-g", "/Applications/Aryber.app", "--args", "--login"])
precondition(login.set(false).isEmpty && !login.enabled)
login.setUp()
precondition(!login.enabled)
login.bundle = "/Volumes/Build/Aryber.app"
precondition(!login.available && !login.set(true).isEmpty && !login.enabled)
try FileManager.default.removeItem(at: agents)
print("Login item and resume timing passed")
testPrefs.removePersistentDomain(forName: suite)
print("Slow display switch, main loop responsiveness, double-click and quit recovery passed")
