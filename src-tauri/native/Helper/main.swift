// Optional, separately signed XPC daemon. Only direct Intel mode is supported.
// Never enable firmware test mode or accept arbitrary SMC keys from the client.
import Foundation

// A team-signed helper trusts its own team. A personal build trusts only the app build whose
// hash scripts/install-local.sh wrote to the root-owned launchd plist.
func clientRequirement() -> String? {
    if let team = teamID() { return signature("com.phucle.aryber", team) }
    let args = CommandLine.arguments
    guard args.count == 3, args[1] == "--client" else { return nil }
    return signature("com.phucle.aryber", hash: args[2])
}

guard getuid() == 0, machineModel() == "MacBookPro16,2", let requirement = clientRequirement() else { exit(1) }
let controller = Controller(sensors: Sensors(), marker: URL(fileURLWithPath: "/var/db/com.phucle.aryber.fans.json"))
controller.recover()
let timer = DispatchSource.makeTimerSource(queue: controller.queue)
timer.schedule(deadline: .now() + 1, repeating: 1)
timer.setEventHandler { controller.step() }
timer.resume()
signal(SIGTERM, SIG_IGN)
let termination = DispatchSource.makeSignalSource(signal: SIGTERM, queue: controller.queue)
termination.setEventHandler { controller.reset("Shutdown"); exit(controller.held.isEmpty ? 0 : 1) }
termination.resume()
let listener = NSXPCListener(machServiceName: serviceID)
listener.setConnectionCodeSigningRequirement(requirement)
listener.delegate = controller
listener.resume()
dispatchMain()
