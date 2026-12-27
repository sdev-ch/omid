# Ømid DevSecOps policy
SDEV / AIO · AGPL-3.0-only · 0.1.0

Security is part of every PR, not a final-only check. No new product feature until outstanding high findings have a reviewed fix or an explicit non-production isolation decision. Production requires all SEC findings closed, independent assessment, device evidence and signed release provenance. No acceptance by test count alone.

Workflow: threat model and explicit acceptance criteria; code review; negative/abuse tests; locked builds; security-policy check; RustSec scan for both lockfiles; dependency inventory; Web/Windows/Linux and Android emulator regressions; debug artifact uploaded only after the emulator and security-policy job. The debug artifact remains non-production. `python3 security/check.py --release` deliberately fails while any finding is not closed. It is a local release-policy gate, not evidence of GitHub branch enforcement. GitHub administrator must make required checks mandatory. Dependency updates via Dependabot require review and CI; no automatic merge.

Pins recorded from GitHub tag resolution, including annotated tags; no floating action refs, checkout credentials not persisted. Vendor blob inventory blocks silent changes, but is not independent upstream authenticity verification. RustSec is a point-in-time known-advisory scan, not a full SBOM or vulnerability proof. The scanner itself is version-pinned and locked. Gradle and test JS dependency scanning, secret scanning, CodeQL/fuzzing, build attestation, dependency licenses and full SBOM remain open. Review changes to the checker/registry/pins with heightened scrutiny. Do not set a finding closed without linked adversarial evidence and human review.

Standards: https://csrc.nist.gov/pubs/sp/800/218/final (SSDF); https://mas.owasp.org/MASVS/ ; https://owasp.org/www-project-application-security-verification-standard/ ; https://rustsec.org/ ; https://docs.github.com/en/actions/security-for-github-actions/security-guides/security-hardening-for-github-actions .

Source of truth: security/findings.json and SECURITY-REVIEW-2026-12-27.md. Existing WebRTC and ØMP wire profiles unchanged in this cycle. No runtime security service or relay.

Windows regression in CI 52126067252: cross-thread socket shutdown did not satisfy the cancellation latency test. Replace it with 100ms cancellable I/O slices and keep the 2-second test bound. A missing import in transcript test (CI 52126240791) is corrected; both failures remain part of evidence. New run required.

## Second hardening cycle
Android debug job now depends on every preceding functional and security job (both platform matrices, browser, bridge, security-policy), not just RustSec. Negative policy tests intentionally tamper with vendor blobs, mutable action refs, CSP, JNI exposure and false finding closure in temporary copies. Release flag must fail while any finding is unresolved; closure requires evidence links (not sufficient by itself for review). Gradle runtime and instrumentation inventories are captured; dependency inventories are not a vulnerability scan. No production workflow or branch-protection claim.
