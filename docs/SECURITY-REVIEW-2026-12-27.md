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
