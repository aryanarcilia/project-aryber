# Aryber native macOS components

The default `yarn mac:build:app` build compiles the Swift bridge with the Rust app and includes the [SMCKit MIT notice](SMCKit/LICENSE). It supports display switching, read-only SMC monitoring, CPU usage and curve preview. No daemon is registered by the normal build.

## Test locally

Run `./scripts/test-native.sh` from the project root. Pass `--read-only` to inspect this Mac. The test executable never commands the real display or fans. Tests inject simulated readings and fan writes into the helper controller, including a missing heartbeat, high GPU temperature, failed target writes and restart after a failed restoration.

The standalone DisplayOff project has a copy of Display.swift alongside its own menu and build script. Keep both copies synchronized when changing display policy. Restoring the last choice at launch is opt-in through `start(resuming:)`, which only Aryber uses. That change has not been copied to DisplayOff yet. Never start a second controller to override one already running.

## Personal install

`./scripts/install-local.sh` builds Aryber, copies it to Applications and installs the helper as a root LaunchDaemon. Everything is signed ad hoc. The installer writes the app's code hash (cdhash) to the root-owned launchd plist, and the helper only accepts a client with that hash. A rebuilt app shows as unpaired until the script runs again. `--check` compiles the helper and validates the plist without installing. `--uninstall` stops the helper, which releases its fans, then removes it.

Physical fan takeover and recovery are still untested. Supervise the first session and follow step 4 below.

## Qualification bundle

This is an experimental hardware test path for macOS 13+ and Intel MacBookPro16,2 with two directly controlled fans. No actual fan takeover or physical recovery test has been completed. Keep the standard build for everyday use until hardware testing is complete.

1. Build the normal macOS app and run the native tests.
2. In a developer signing environment, set `ARYBER_SIGN_IDENTITY` to the selected Apple signing identity, then run `./scripts/package-fan-helper.sh`. It creates a separate bundle under `src-tauri/target/qualification.*` and verifies its signature. The script does not modify the standard app or install a service.
3. For supervised testing, put the signed bundle in Applications. Restore automatic mode in all other fan utilities, quit them, verify both fans report Auto, then select **Install helper** in Aryber. Approve the daemon in System Settings when prompted. Check that both fan readings, hardware limits, CPU package temperature and integrated GPU temperature are present before applying a profile.
4. Check the measured mode and target on each fan, then use **System Auto**. Verify recovery on sleep, quit, loss of heartbeat, controller failure and helper restart with independent monitoring. Leave the machine in Auto. Disable the service in Login Items & Extensions after testing.

The helper uses [SMAppService](https://developer.apple.com/documentation/servicemanagement/smappservice) and [XPC peer signature checks](https://developer.apple.com/documentation/foundation/nsxpclistener/setconnectioncodesigningrequirement(_:)). Both processes verify the signing team and expected identifier. The client sends a curve or releases control. The helper reads its own sensors and enforces input and RPM limits. The heartbeat expires after four seconds. Failure to verify automatic mode leaves a recovery marker in /var/db and triggers retries.

The preview shows the instantaneous unfiltered curve. The helper smooths CPU usage and limits downward speed changes. The experimental cutoff of 90 °C, serious or critical thermal pressure, missing required sensors or failed write confirmation triggers a return to automatic mode. The cutoff is a provisional application policy and has not been qualified as a hardware limit. Machines requiring firmware overrides are unsupported.
