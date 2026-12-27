# ØMP protocol family — compatibility map
ØMP is an application protocol family, not an IETF standard or a replacement for IP/TLS. Product version remains 0.1.0. Existing wire identifiers are preserved.

| Surface | Wire identifier | Role | Spec |
|---|---|---|---|
| Browser | OMP1., omid-v1 | signed invitation, WebRTC text and media | [Web](PROTOCOL.md) |
| Native legacy | omid-native/1 | one message, mutual TLS, direct path selection | [Native guide](../native/README.md) |
| Continuity v1 | omid-continuity/1 | retained sockets, OMC1 frames, OMR1 receipts, common ledger | [v1](NATIVE-CONTINUITY.md) |
| Continuity v2 | omid-continuity/2 | OMJ2/OMH2 session token and bootstrap hints | [v2](PEER-PATH-RENEWAL.md) |
| Continuity v3 | omid-continuity/3 | DATA receipt carries bounded address snapshot, live local listener registration | [v3](LIVE-PATH-GROWTH.md) |

Same-epoch recovery is sender policy over v3; no wire change. TLS pins the exact remote certificate; session token binds the live receiver ledger. Each receipt is tied to kind, session and sequence. A receipt is an in-memory commit, not durable storage or a read receipt. No downgrade or automatic new session after ambiguity. Browser and native implementations are not mutually interoperable yet. Test vectors and negative cases reside in tests/ and native/src/continuity/. Stable cross-language conformance fixtures remain a product gate.

| Direct chat | omid-chat/1 | OMQ1/OMS1 two-way exchanges over attached paths; idle polls, reverse receipts | [chat](DIRECT-CHAT.md) |

The chat profile is distinct because it changes wire semantics; it reuses the v3 path machinery, not a fourth continuity generation.
