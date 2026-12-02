# macOS builds

Every macOS release is a single universal DMG. The app, the pinned stock Mihomo 1.19.34 core, and the Clashfork launchd service tools all contain native `arm64` and `x86_64` slices, so the same download runs natively on Apple silicon and Intel Macs. Do not pick an architecture-specific build; there is no separate Intel or Apple silicon DMG.

Move `Clashfork.app` into `/Applications` before connecting; the protected service only accepts cores from that trusted app location or its own root-owned install directory. The first Connect action asks for administrator approval to install or repair the protected service and core. That approval is only needed when the service or core is missing, outdated, or replaced, not on every launch. If the service is missing, the Dashboard banner and Settings → TUN service also offer an **Install service** action. Clashfork itself continues to run as the signed-in user; credentials are stored in that user's macOS Keychain.

The app configures Mihomo's TUN device as `utun1000` and checks the kernel's best route for two public addresses against that exact interface. Connection status requires the authenticated Mihomo controller's requested mode and TUN state plus successful route ownership checks, unless the route API is indeterminate. Disconnect retains the core only when controller and route checks confirm TUN is off; otherwise it stops the owned service session.

## Unsigned preview builds

The DMGs are ad-hoc signed, not Developer ID signed or notarized. Gatekeeper therefore asks for approval the first time each downloaded version launches: open **System Settings → Privacy & Security**, scroll to the Clashfork notice, and choose **Open Anyway**. The ad-hoc signature keeps the app's identity stable within a release, which is what the Keychain and the service installer check. A re-downloaded or updated app is a new signed artifact and will ask again until releases are notarized with a Developer ID certificate.

The bundled core and service helper binaries are signed before packaging. Never move a core into the app by hand: the app hashes its bundled core at connect time and the service verifies the installed copy against that digest. Replace the whole app to update.

## Uninstall

To remove the privileged service and its installed core, run `Uninstall Clashfork Service.command` inside `Clashfork.app/Contents/Resources/resources`. macOS asks for administrator approval. After it finishes, move the app to the Trash.

GitHub CI builds the universal DMG on Apple silicon, asserts that every bundled Mach-O contains both slices, verifies the ad-hoc signature, launches the GUI, installs the service with a pinned core digest, exercises authenticated Rule and Global TUN lifecycle checks, and removes the service. This does not replace testing with a signed build on a supported end-user Mac before public release.
