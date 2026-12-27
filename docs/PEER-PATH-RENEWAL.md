# Ømid peer path renewal / 2 — development preview

The objective is to prove that an established two-party relationship can expand its usable paths without a third application participant. This is a new application control exchange, not a claim of a novel cryptographic or transport primitive.

ALPN: `omid-continuity/2`. Mutual TLS 1.3 and exact certificate pinning precede all control data. v1 remains supported separately.

1. Client connects using explicit numeric endpoints in the verified contact card.
2. Bootstrap request `OMJ2` (4), mode (1 byte: 0=bootstrap, 1=attach), session ID (16), token (32; zero only for bootstrap).
3. Server accepts exactly one bootstrap per live ledger, binds the random session ID, responds `OMH2` (4), session ID (16), random receiver token (32), hint count (1; 0..8), then each hint as one-byte length (1..80) followed by numeric UTF-8 SocketAddr. Hints are explicitly bound listener addresses; unspecified and other forbidden addresses are excluded. No DNS.
4. Client validates response, applies local hint policy and independently authenticates each additional connection. An attach request must supply the same session ID and token. The receiver must have an active matching ledger; attach response repeats the token and has zero hints. A fresh receiver with the same certificate cannot accept an old token.
5. Reuse OMC1 frames, OMR1 receipts, deduplication and adaptive path ranking. No data on a new path before successful attach; no new session after ambiguous delivery. A single bootstrap expansion, not dynamic monitoring. At most eight live sockets; at most eight new hints. Control and connection phases have explicit time budgets.

Default hint policy permits new ports on initial-card IPs only. Explicit PeerAdvertised policy permits bounded new unicast IP attempts; this is not proof the peer owns those addresses. The recipient learns the initiator's connection IP as in any direct transport. No traffic relay.

Acceptance proof: supply only endpoint A; recipient advertises A+B over A, client joins B, deliberately close A after memory commit before receipt, retransmit the exact frame over B, verify three ordered unique messages and one duplicate suppressed. A second process with identical certificate but different ledger must refuse attachment. Test uses loopback, not independent physical network links.

Known limits: explicit initial reachable endpoint, recipient must stay online, no hidden fallback, no recovery if both parties disappear, no durable ledger, no full-duplex live conversation, no automatic interface discovery, no public NAT traversal claim.
