# Verified engineering evidence
Baseline 2026-12-27. Historic CI links are evidence of automated tests on runners, not independent certification or permanent log retention. Archive future proof summaries in this file with exact SHA and environment.

| Milestone | Public record | Verified CI |
|---|---|---|
| First project commit | [eeb65e4](https://github.com/sdev-ch/omid/commit/eeb65e4b999d68b2164d8710b756cd4e8a97d5c4) | 2026-12-26 22:04:41 UTC |
| Web initial | [source history](https://github.com/sdev-ch/omid/commits/main/) | [52016198450](https://github.com/sdev-ch/omid/actions/runs/52016198450) |
| Security | [PR 1](https://github.com/sdev-ch/omid/pull/1) | [52082816637](https://github.com/sdev-ch/omid/actions/runs/52082816637) |
| Native foundation | [PR 2](https://github.com/sdev-ch/omid/pull/2) | [52086056507](https://github.com/sdev-ch/omid/actions/runs/52086056507) |
| Vault, contacts, parallel dial | [PR 4](https://github.com/sdev-ch/omid/pull/4) | [52092376771](https://github.com/sdev-ch/omid/actions/runs/52092376771) |
| Continuity v1 | [PR 5](https://github.com/sdev-ch/omid/pull/5) | [52103518802](https://github.com/sdev-ch/omid/actions/runs/52103518802) |
| In-band bootstrap hints v2 | [PR 6](https://github.com/sdev-ch/omid/pull/6) | [52107091144](https://github.com/sdev-ch/omid/actions/runs/52107091144) |
| Live path growth v3 | [PR 7](https://github.com/sdev-ch/omid/pull/7) | [52108828920](https://github.com/sdev-ch/omid/actions/runs/52108828920) |
| Main v3 after merge | [e5ffbff](https://github.com/sdev-ch/omid/commit/e5ffbffe2e61a83a68a3bd6b4ced36068d335174) | [52108997364](https://github.com/sdev-ch/omid/actions/runs/52108997364) |

## v3 baseline measured outputs
Windows and Linux: 23 native tests and 9 Web protocol tests each; 64 successful test executions, not 64 distinct tests. Chromium same-host independent profiles, fake media. Native executable proof on both OS: initial=1, learned=1, confirmed=4, failed_paths=1, duplicates=1, unique=4, finished=true. Actual loopback TCP/TLS, not physical handover. v2 first compilation failed due to typed stream references and was corrected before merge. No external HTTP requests observed in controlled browser test; not independent network attestation.

## New recovery proof
Verified on both Windows and Linux: initial=1, recovered=1, recovery_attempts=1, confirmed=2, duplicates=1, unique=2, finished=true. [PR 8](https://github.com/sdev-ch/omid/pull/8), [CI](https://github.com/sdev-ch/omid/actions/runs/52111746287), [main commit](https://github.com/sdev-ch/omid/commit/4753d93527ab46843cc47fb4dcf5e186467d5c50). 24 Rust + 9 Web tests per OS, Chromium passed. A lost receipt after the only socket is closed must not result in a second delivery. The merged tree was identical to the tested tree.

## Benchmark discipline
Separate feature comparisons from measured benchmark results. No measured competitive latency, reliability or real-network success rate yet. Compare same network conditions and policies (including disabling relays) with ICE/WebRTC and relevant P2P stacks. Record denominators, failed cases, network topology, OS, build SHA, test version and metrics. Do not claim market uniqueness based on feature comparison.

## Direct chat proof (verified)
Verified on Windows and Linux ([PR 9](https://github.com/sdev-ch/omid/pull/9), [CI](https://github.com/sdev-ch/omid/actions/runs/52114716174), [main](https://github.com/sdev-ch/omid/commit/1e2d67ed857966d5ec00dc2fb1693397c8116e63), [main CI](https://github.com/sdev-ch/omid/actions/runs/52114864087)): 28 Rust and 9 Web protocol tests per OS, Chromium passed. Listener speaks first without connector DATA; idle growth adds one socket; first connector DATA committed before injected response loss; one duplicate suppressed, 1 forward + 2 reverse messages, orderly close. Also test last-socket recovery and invalid request/receipt. Actual ChatProof: sent=1, received=2, reverse_confirmed=2, duplicates=1, learned=1, recovered=0, finished=true. No physical network claim.

## Android field preview (new CI required)
Separate gates: host bridge tests, native ARM64/x86_64 cross-compilation, APK signing and alignment, Android emulator JNI local execution, then physical Android/Android and Android/Web trials. See ANDROID-WEB-FIELD.md. No result until the relevant run or physical report is recorded.

Android preview CI [52119095850](https://github.com/sdev-ch/omid/actions/runs/52119095850): seven jobs passed; APK includes ARM64/x86-64 Rust libraries, signature and alignment checked, Android emulator instrumentation job passed. [PR 10](https://github.com/sdev-ch/omid/pull/10) merged. [Development artifact](https://github.com/sdev-ch/omid/actions/runs/52119095850/artifacts/17980197245) (temporary CI retention). No physical-device result yet.

[Split and portable identity lab CI](https://github.com/sdev-ch/omid/actions/runs/52123676804): seven jobs succeeded, 17 protocol tests on Linux and Windows (including 8 carrier/identity tests), existing Rust/Android/browser gates passed. These modules were not yet wired into the UI at that SHA. No physical sound or camera evidence.

[Manual Split/Cobalt baseline](https://github.com/sdev-ch/omid/actions/runs/52124914764): seven jobs passed; 19 Web protocol tests per OS, Chromium complete signed Split UI, native and Android emulator passed. Debug artifact 17982680861, no physical testing. New DevSecOps cycle requires separate results.

DevSecOps baseline [CI 52126382720](https://github.com/sdev-ch/omid/actions/runs/52126382720): all eight jobs successful (Rust 30/OS, Web 21/OS, browser, bridge, RustSec and Android emulator). Source 9a849dfd833e638921f0de14be8f6b41d8d1e765; physical tests not performed. New signed contact and negative policy tests require separate CI evidence.
