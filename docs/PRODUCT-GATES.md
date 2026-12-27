# Product completion gates
Goal: an everyday, accessible Zero Middleman product, not endless protocol experiments.

| Gate | Required evidence | Status |
|---|---|---|
| Direct core | mutual identity, bounds, receipts, failover, growth | loopback CI passed baseline |
| Same-epoch recovery | executable proof and bounded permanent failure | loopback CI passed; see EVIDENCE.md |
| Real network | two devices on LAN, separate reachable IPv6/IPv4 networks, Wi-Fi/mobile transition, restrictive NAT negative cases | pending |
| Native experience | two-way chat and immediate receive events in development; pairing QR, contact management, accessible UI | partial, new CI required |
| Security | no-echo secret input/OS keystore, review Rustls provider including post-quantum migration assessment, dependency/notice audit, independent threat and security review | pending |
| Privacy | independent captures, no third-party relay, no mandatory external application services | pending |
| Localization | EN/FR parity, RTL and native language review, accessible keyboard and screen reader | partial Web only |
| Interop and media | Web/native interoperability plan, calls, files and explicit capability negotiation | pending |
| Packaging | signed Android/Windows/Linux builds, documented reproducibility and corresponding source | pending |
| Release | all critical blockers remediated, transparent reachability limitations, branch protection, version decision | pending |

Next engineering priority after recovery: bidirectional usable session and physical-device test harness, then platform adapters and UI. No extra protocol version unless needed to change wire semantics. Use external standards; no external application middleman. Protect branch main (issue 3). No claim of release-ready or world-first before evidence.

Android and Web now take precedence over Windows GUI for physical testing. Android preview: bundled WebRTC and Rust JNI, dual-mode test harness, debug APK and corresponding source in CI. Physical tests remain pending; no Play Store readiness claim. See ANDROID-WEB-FIELD.md.

Release security gate: all high findings from SECURITY-REVIEW-2026-12-27.md resolved and regression-tested on the release SHA, independent review, dependency and build provenance verification, physical-device privacy/sensor tests. No public production release on green CI alone.

DevSecOps: `python3 security/check.py --release` must pass before production packaging. The CI security-policy job is required by the Android debug job; repository-wide required checks still need administrator enforcement. Open findings prevent production.
