import Foundation
import IOKit

struct FanReading: Codable {
    let id: Int
    let min: Int
    let max: Int
    let actual: Int
    let mode: Int
}

struct Sample: Codable {
    var fans: [FanReading]
    var temps: [String: Double]
    var load: Double?
    var thermalAlert: Bool
    var model: String
    var connected: Bool
}

// Short readings for the menu bar. Sensor choice matches the Fan Control page.
extension Sample {
    private func isGPU(_ key: String) -> Bool { key == "TCGC" || key.lowercased().hasPrefix("tg") }
    var cpuTemp: Double? { temps["TCXC"] ?? temps.keys.sorted().first { !isGPU($0) }.flatMap { temps[$0] } }
    var gpuTemp: Double? { temps["TCGC"] ?? temps.keys.sorted().first(where: isGPU).flatMap { temps[$0] } }
    // CPU temperature and the fastest fan.
    var trayTitle: String {
        [cpuTemp.map { "\(Int($0.rounded()))°" }, fans.map { $0.actual }.max().map { "\($0) RPM" }]
            .compactMap { $0 }.joined(separator: "  ")
    }
    var trayRows: [String] {
        func degrees(_ value: Double?) -> String { value.map { "\(Int($0.rounded())) °C" } ?? "—" }
        return ["CPU: " + degrees(cpuTemp), "GPU: " + degrees(gpuTemp)] + fans.map {
            "Fan \($0.id + 1): \($0.actual) RPM · " + ([0, 3].contains($0.mode) ? "Auto" : $0.mode == 1 ? "Manual" : "Unknown mode")
        }
    }
}

func machineModel() -> String {
    var size = 0
    guard sysctlbyname("hw.model", nil, &size, nil, 0) == 0, size > 0 else { return "" }
    var bytes = [CChar](repeating: 0, count: size)
    guard sysctlbyname("hw.model", &bytes, &size, nil, 0) == 0 else { return "" }
    return String(cString: bytes)
}

final class Sensors {
    let smc = SMCConnection()
    let model = machineModel()
    private var lastTicks: [UInt32]?
    private func cpuLoad() -> Double? {
        var load = host_cpu_load_info()
        var size = mach_msg_type_number_t(MemoryLayout.size(ofValue: load) / MemoryLayout<integer_t>.size)
        let result = withUnsafeMutablePointer(to: &load) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(size)) {
                host_statistics(mach_host_self(), HOST_CPU_LOAD_INFO, $0, &size)
            }
        }
        guard result == KERN_SUCCESS else { return nil }
        let ticks = [load.cpu_ticks.0, load.cpu_ticks.1, load.cpu_ticks.2, load.cpu_ticks.3]
        defer { lastTicks = ticks }
        guard let last = lastTicks else { return nil }
        let delta = zip(ticks, last).map { Double($0 &- $1) }
        let total = delta.reduce(0, +)
        guard total > 0 else { return nil }
        return 100 * (1 - delta[Int(CPU_STATE_IDLE)] / total)
    }

    func read() -> Sample {
        let thermal = ProcessInfo.processInfo.thermalState
        var sample = Sample(fans: [], temps: [:], load: cpuLoad(),
                            thermalAlert: thermal == .serious || thermal == .critical, model: model,
                            connected: smc.connect())
        guard sample.connected else { return sample }
        let keys = ["TCXC","TC0P","TC0D","TC0F","TC0E","TCGC","TG0D","TG0P","TG0H",
                    "Tp01","Tp05","Tp09","Tp0D","Tp0H","Tp0L","Tp0P","Tp0T","Tg05","Tg0D","Tg0L","Tg0T"]
            + (1...9).map { "TC\($0)C" }
        for key in keys {
            if let t = smc.readDouble(key), t.isFinite, t > 0 && t < 130 { sample.temps[key] = t }
        }
        for i in 0..<min(8, max(0, smc.readInt("FNum") ?? 0)) {
            let prefix = "F\(i)"
            guard let actual = smc.readDouble(prefix + "Ac"), (0...30000).contains(actual) else { continue }
            let low = smc.readDouble(prefix + "Mn") ?? 0
            let high = smc.readDouble(prefix + "Mx") ?? 0
            guard (0...30000).contains(low), (0...30000).contains(high) else { continue }
            sample.fans.append(FanReading(id: i, min: Int(ceil(low)), max: Int(floor(high)),
                actual: Int(actual.rounded()), mode: smc.readInt(prefix + "Md") ?? smc.readInt(prefix + "md") ?? -1))
        }
        return sample
    }
}

struct Curve: Codable {
    let fan: Int // -1 applies to every fan
    let focus: String
    let low: Double
    let high: Double
    let minRPM: Int
    let maxRPM: Int
    func targets(_ sample: Sample) -> [Int: Int]? {
        let fans = sample.fans.filter { fan == -1 || $0.id == fan }
        guard !fans.isEmpty, !sample.thermalAlert, sample.connected,
              sample.temps.keys.contains(where: { $0.hasPrefix("TC") && $0 != "TCGC" }),
              sample.temps.values.allSatisfy({ $0 > 0 && $0 < 90 }),
              low >= 0, high <= (focus == "load" ? 100 : 125), low < high,
              minRPM >= 500, maxRPM <= 30000, minRPM < maxRPM,
              let value = focus == "load" ? sample.load : sample.temps[focus], value.isFinite,
              fans.allSatisfy({ $0.min > 0 && minRPM >= $0.min && maxRPM <= $0.max }) else { return nil }
        let t = min(1, max(0, (value - low) / (high - low)))
        let rpm = minRPM + Int((t * Double(maxRPM - minRPM)).rounded())
        return Dictionary(uniqueKeysWithValues: fans.map { ($0.id, rpm) })
    }
}

let serviceID = "com.phucle.aryber.fans"
@objc(AryberFanService) protocol FanService {
    func apply(_ profile: Data, reply: @escaping (String) -> Void)
    func heartbeat(_ reply: @escaping (String) -> Void)
    func releaseFans(_ reply: @escaping (String) -> Void)
}

private func signingInfo() -> [String: Any]? {
    var code: SecCode?
    var info: CFDictionary?
    var signed: SecStaticCode?
    guard SecCodeCopySelf([], &code) == errSecSuccess, let code = code,
          SecCodeCopyStaticCode(code, [], &signed) == errSecSuccess, let signed = signed,
          SecCodeCopySigningInformation(signed, SecCSFlags(rawValue: kSecCSSigningInformation), &info) == errSecSuccess,
          let values = info as? [String: Any] else { return nil }
    return values
}

func teamID() -> String? {
    guard let team = signingInfo()?[kSecCodeInfoTeamIdentifier as String] as? String,
          team.range(of: "^[A-Z0-9]{10}$", options: .regularExpression) != nil else { return nil }
    return team
}

// Identifies one exact build. Used when a personal build has no signing team.
func codeHash() -> String? {
    (signingInfo()?[kSecCodeInfoUnique as String] as? Data)?.map { String(format: "%02x", $0) }.joined()
}

func signature(_ id: String, _ team: String) -> String {
    "anchor apple generic and identifier \"\(id)\" and certificate leaf[subject.OU] = \"\(team)\""
}

func signature(_ id: String, hash: String) -> String? {
    guard hash.range(of: "^[0-9a-f]{40}$", options: .regularExpression) != nil else { return nil }
    return "identifier \"\(id)\" and cdhash H\"\(hash)\""
}
