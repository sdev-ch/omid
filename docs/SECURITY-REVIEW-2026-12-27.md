# Ømid security review — 2026-12-27
SDEV / AIO · AGPL-3.0-only · 0.1.0
Scope: targeted source review of Web pairing, Split/identity lab, native chat and Android boundary at 6178dc335bf11cc0c5a3773c7df3ed152241a89e. Findings are engineering review, not external penetration test. Changes in this cycle require fresh CI; release blocked until retest and independent review.

| ID | Severity | Finding | Disposition |
|---|---|---|---|
| SEC-01 | High | Unsigned recipient ECDH challenge can be substituted before encryption, revealing invitation metadata to attacker. | Signed OMSC2 plus independent full fingerprint required in new UI. Raw OMSC1 remains internal lab. Tests substitute key, challenge and signature. |
| SEC-02 | High | Web media tracks were live before selected-path validation. | Disable real media tracks until authenticated peer and direct selected path confirmed; detach remote playback until gate. Gate on disconnection; preserve user mute. Browser may still negotiate media and transmit silence/black frames; periodic path observation is not continuous attestation. |
| SEC-03 | High | Async pairing operations could complete after reset or backgrounding. | Generation guards, always-available reset, initial preparation deadline. Browser permission dialogs themselves are OS-controlled. Test cancellation still required on physical devices. |
| SEC-04 | Medium | Split validity checked only before asynchronous operations. | Recheck TTL before returning, wipe copied acoustic secret on mismatch; simultaneous decode and cancellation tests. |
| SEC-05 | High | Native listener continues after activity background or destruction until bounded timeout; no immediate cancellation. | Open. Block private/production use; explicit field mode only. |
| SEC-06 | High | Portable identity backup plus recovery secret enables impersonation; no independent secure provisioning/revocation/rotation flow. | Open. Keep API laboratory-only; no import into live identity without reviewed consent and migration design. |
| SEC-07 | High | Native TCP accept/handshake limits can be exhausted by unauthenticated connections; address hint probing remains possible. | Open. Rate limits, isolation, per-listener fairness and adversarial load tests required. |
| SEC-08 | Medium | Web answer signed session/mode but not exact offer transcript/intended recipient; manual fingerprint mitigation is not transcript binding. | Open. Versioned transcript-bound handshake and compatibility test required. |
| SEC-09 | High | Dependency/build provenance and software supply-chain controls incomplete; mutable CI actions, native and vendored dependencies not independently audited. | Open. SBOM, advisories, license inventory, action SHA pins, reproducible build/signature verification. |
| SEC-10 | Medium | Image decompression and microphone acquisition parsers not physically validated; untrusted image decoding may allocate before dimensions checked. | Open. No image/microphone import in this UI cycle. Fuzz and bound before decoding. |
| SEC-11 | Medium | Contact card addresses not signed, peer IP disclosed, selected path stats sampled not packet capture. | Open. Independent fingerprint remains necessary; explicit consent and physical capture tests. |
| SEC-12 | High | Native CLI passphrase visible; Android Rust identity temporary; local storage and platform keystore lifecycle unreviewed. | Open. No production claim. |

## Verification plan
Unit tests for invalid signatures, challenge substitution, wrong recipient, missing shares, replay, expiry, cancellation and key restoration; browser tests for mute-before-connection, enable after verification, user mute and teardown. Android emulator only proves Rust JNI local execution, not acoustic or optical security. Next: two physical devices, separate networks, adversarial media and packet observation, fuzz parsers, dependency vulnerability scans, independent cryptographic review, signed release builds. Post-quantum not implemented. Pseudonymous identity does not hide IP.

References: https://mas.owasp.org/MASVS/ ; https://owasp.org/www-project-application-security-verification-standard/ ; https://csrc.nist.gov/pubs/fips/203/final ; https://developer.android.com/privacy-and-security/risks/webview-unsafe-file-inclusion . No global novelty claim. Do not disclose real contact cards or secrets in public test evidence.

## DevSecOps remediation cycle (pending new CI)
SEC-05: register accepted sockets and shutdown on cancel; Android operation ticket prevents a queued listener starting after cancellation. Connector active dialing is still bounded, not interruptible. SEC-07: isolate up to four concurrent chat sockets per listener, limit to 64 accepts, 25ms accept pacing. Test a stalled unauthenticated connection followed by a valid peer, and cancellation while stalled. A sustained flood can still exhaust limits; other native profiles remain open. SEC-09: verified action pins, dependency advisory scanning, vendor integrity check and dependency inventory. SEC-12: reject interactive visible passphrase rather than claim no-echo implementation. No finding marked closed; registry and release gate added. No new product functions. See DEVSECOPS.md.

Second remediation: SEC-08 answer signs SHA-256 of exact offer and offer identity, mandatory on live client; legacy answers fail closed. SEC-03 browser regression cancels while media permission is pending and checks late tracks stop. SEC-10 custom PNG preflight bounds dimensions before bitmap decode; QR import and real microphone remain laboratory-only. Tests pending CI. No closed findings yet.

Cross-platform correction: Windows cancellation test failed on cross-thread shutdown; use cancellation-aware 100ms read/write slices preserving absolute deadlines and TLS byte stream. This replaces the prior shutdown approach, not the acceptance limit. Transcript test missing import fixed. See CI history for both failures.
