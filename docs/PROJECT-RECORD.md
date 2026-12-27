# Engineering decisions and recovery of project context
2026-12-27 · AIO / SDEV · Product 0.1.0

## Product contract
Free open-source communication without mandatory application intermediaries: no remote account, directory, signaling endpoint, STUN/TURN server, application relay, cloud history, mandatory push or tracking. Network routers/operators still exist; direct communication exposes peer IPs. Human-chosen invitation exchange and optional download hosting are not runtime relay services. No hidden downgrade. Local identity, portable contacts, accessibility and internationalization are core requirements. Brand Ømid, ASCII repo omid; protocol family ØMP. AIO is discreet, human-led and AI-assisted. Canonical GitHub repository; custom IDN domain deferred.

## Decision record
| ID | Decision and rationale | Status |
|---|---|---|
| ADR-01 | Reject DHT, community/personal relays and external discovery dependencies; simplify architecture. | Accepted |
| ADR-02 | Use established WebRTC/TLS and standard crypto; innovation in direct path orchestration, not a homemade cipher. | Accepted |
| ADR-03 | Web first for low-friction validation; Rust native core for direct sockets; shared GUI framework not fixed. | Accepted |
| ADR-04 | Manual independent identity verification, local vaults and bounded untrusted input. | Implemented in preview |
| ADR-05 | Concurrent dial, then retain authenticated paths, one ledger, sequence-bound receipts and explicit ambiguity. | v1 validated |
| ADR-06 | Peer supplies new addresses; new socket must join the same recipient-issued session token; known-IP default, new-IP opt-in. | v2 validated |
| ADR-07 | DATA receipt carries address snapshot; local owner can bind an endpoint during transfer; no extra signaling service. | v3 validated |
| ADR-08 | Recover all-socket failure by redialing previously attached endpoints with same token; no new wire format. | Development cycle, see CI |
| ADR-09 | Maintain one product version 0.1.0; compatibility of wire versions is explicit; no version proliferation for policy-only changes. | Accepted |
| ADR-10 | Strong copyleft for new combined distribution, preserve historical MIT rights, document AIO provenance separately from brand and patent rights. | Owner-directed transition |
| ADR-11 | English code/docs, EN/FR reference locales, RTL support, other languages only when reviewed. | Web EN/FR/AR catalogs; review pending |
| ADR-12 | Branch/PR, CI before merge, exact tested tree, independent audit before production. | Applied by maintainer; branch enforcement pending |

## Rejected claims and limits
No guarantee of communication without a reachable address; two restrictive NATs or simultaneous unknown address changes may prevent direct connection. No universal availability, anonymity, physical interface diversity or offline delivery claim. Existing local tests are not market performance benchmarks; comparison against other stacks on identical physical networks remains open. Novelty requires prior-art search and independent assessment. No AIO service is required at runtime; no AI model is required.

## Resume work
Clone main, read INDEX and PROTOCOLS, run locked Rust and Web tests, inspect recent pull requests and CI, then implement the next PRODUCT-GATES item without compromising invariants. Keep historical specs and append changes. Record failure cases and not-tested hardware. Do not disclose private user data in the public repository.

ADR-13 (2026-12-27): User prioritizes Android and Web for physical trials, Rust from first Android build. Keep the proven browser profile and native ØMP chat distinct; expose no JNI to JavaScript. Add an explicit field-test harness and reproducible APK before expanding UI or claiming cross-profile interoperability. No runtime local HTTP service.

ADR-15: explore recipient-bound split invitations with short acoustic share and scalable visual ciphertext, optional user-chosen independent channels for remote pairing, and offline portable identity without telephone or central account. No acoustic-only plaintext in product UX. Local carrier proof is distinct from sensor/device validation. See SPLIT-AND-IDENTITY.md.
