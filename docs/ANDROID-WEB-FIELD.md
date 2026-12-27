# Android / Web field-test kit — Ømid 0.1.0
SDEV / AIO · AGPL-3.0-only

Android and Web take priority for physical validation. The APK includes the exact static Web client and the existing Rust core (not a reimplementation) for arm64-v8a and x86_64. Two deliberately distinct modes: WebRTC text/media interoperable with Web browsers when the platform permits it; ØMP Rust direct-chat profile for authenticated two-device diagnostic exchanges. Rust is not used for WebRTC media; there is no wire interoperability or shared identity between these modes yet. No localhost HTTP server, no JavaScript-native bridge, no automatic downgrade, no mandatory signaling or relay. The local WebView serves allowlisted bundled assets on the reserved HTTPS origin appassets.androidplatform.net. See https://developer.android.com/privacy-and-security/risks/webview-unsafe-file-inclusion and https://developer.android.com/guide/practices/page-sizes.

## Get the development APK
Open the relevant successful GitHub Actions run, Artifacts, omid-android-0.1.0-field-preview. Unzip, check SHA256SUMS.txt, install the debug APK on a supported Android device (Android 8+, 64-bit ARM or x86; WebView version matters). This is a debug-signed development artifact, not a Play Store release. Corresponding source archive is included. CI artifact retention 14 days. Only trust builds from the official repository. No publication of real invitations, certificates, IP addresses or cards.

## Build on Linux
JDK 17, Gradle 8.9, Android SDK platform/build-tools 35, NDK 28.2.13676358, Rust 1.101.0. Run bash android/build-rust.sh then gradle -p android :app:assembleDebug. The JNI adapter is a narrow native byte-array interface; its unsafe boundary is separate from the safe Rust core. No extra Rust crate dependencies. Verify debug signature and 16 KiB APK alignment with SDK tools. Alignment alone is not a 16 KiB device execution test.

## Experiment A: Android Rust ↔ Android Rust
1. Install on two phones on the same non-isolated Wi-Fi. Open ØMP Rust. Execute local proof on both. PASS proves the core actually ran locally; it does NOT prove two-device connectivity.
2. Read each phone's own Wi-Fi IP from Android settings. Enter explicit IP:9042 (IPv6 in brackets); create public card. Exchange cards privately and compare full 64-character SHA-256 fingerprint independently on each device. The identities are process-local; if either process restarts regenerate and reverify cards.
3. On phone B tap Listen (90 seconds), then on A tap Connect and test. The real Rust chat profile sends one fixed test message in each direction and acknowledges both, then closes. Keep both apps visible; the listener has a bounded lifetime and no immediate native cancellation yet.
4. Copy only the test result (not card, IP or fingerprint). Record OS/WebView versions, network class, result and build SHA separately. A failure is valid evidence; do not add a relay.

## Experiment B: Android WebRTC ↔ Web
1. Owner enables GitHub Pages from main/root or serves matching trusted HTTPS static assets. The APK has no runtime dependency on that host. Open the Web client on a second device. Ordinary HTTP on a LAN IP is not a secure origin.
2. Select Text. Exchange signed invitation and answer manually and verify both full fingerprints independently. Use the same Wi-Fi first. Check message and receipt in both directions, then copy Local test report while connected. Report includes no IP, SDP, identity fingerprint, invitation or message. Disconnect.
3. Test audio/video separately only with consenting test participants. Verify signed media mode before accepting; Android grants camera/microphone only for the bundled origin and requested supported resource. The wrapper clears active media sessions when backgrounded or switched to Rust mode, so a cross-app exchange during media setup may cancel it. Record actual behavior; no background calling support.

## Evidence matrix
Android emulator: JNI local proof only. ARM64 APK build: cross-compilation only until real execution. Android↔Android and Android↔Web physical results: pending. Test isolated Wi-Fi, separate reachable networks, then Wi-Fi/mobile transitions; failure with restrictive NAT expected, no universal reachability. Browser WebRTC does not yet use native v3 multipath. Physical test metadata: build SHA, device model (optional), Android/WebView version, network class (not IP), mode, direction, confirmed receipts, failure stage. Do not count simulated proofs as physical tests.

## Split manual laboratory (new CI required)
Web and the bundled Android WebView expose the same laboratory under Connect. On B create a signed challenge. A creates a normal text invitation, pastes B's challenge, inspects it and enters B's independently verified fingerprint. A protects the invitation and privately transfers both text fragments to B; B recovers into its received invitation field, then verifies A and confirms as usual. Transfer reply using existing pairing. This tests cryptographic composition, not optical/audio hardware. Use two foreground devices; backgrounding clears lab material. New palette and official AIO SVG are bundled. No production use or sensor-ready claim.

Security revision: regenerate both Rust contact cards after upgrading; version 1 cards are refused. Signed version 2 cards expire after 24 hours. Signature protects address integrity, not physical ownership. Compare full fingerprint independently before testing. APK requires all automated gates; still debug, not a production release.

## Simple pairing guide
See [French quick start](QUICKSTART-FR.md). The same guide is visible in the WebRTC client in all three languages. Do not create an invitation on both devices. Only A creates, B verifies and replies, A verifies the reply. The Split laboratory is optional. Sensor pairing remains unavailable.

The initial ee2c62a validated APK is distributed permanently at https://github.com/sdev-ch/omid/releases/tag/v0.1.0-field-ee2c62a ; publication run https://github.com/sdev-ch/omid/actions/runs/52132011639 verified exact CI source and SHA256. This is the older preview; new blue UX requires new validated build. Native pane follows language/theme selected in WebRTC on entry.
