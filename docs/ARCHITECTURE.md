# Architecture

## Invariants
Zero mandatory application intermediaries: no account, remote directory, external signaling, STUN/TURN service, relay fallback, cloud messages, or mandatory telemetry. Internet routing, operating systems and the chosen download host are outside this application-level claim. Invitation exchange is an explicit human action; an external channel selected by a user is not an Ømid dependency.

## Shipped vertical slice
Static UI -> session controller -> versioned signed envelope (OMP/1) -> browser WebRTC direct transport. Identity storage uses IndexedDB and non-extractable ECDSA P-256 keys. UI dictionaries are local and independent of the wire format. No backend. Browser transport is limited to host candidates and does not implement native multipath. Text sending is gated on an observed host/peer-reflexive selected pair. Unverifiable paths time out; invalid observed paths close the session. This is an application policy, not a network-layer attestation.

## Native core and remaining target
The native TCP/TLS preview implements mutually authenticated numeric endpoints, concurrent bounded path establishment, encrypted persistent identity and manually verified public contact cards. A separate native continuity text-batch protocol now retains multiple authenticated sockets and switches to a surviving path after a failed transaction. A shared bounded receiver ledger deduplicates by random session ID and sequence. This supports application-level text continuity within one live recipient process, not transparent migration of arbitrary media streams or recovery after both endpoints disappear.
Rust core owns identity, versioned wire protocol, contacts, session state, message receipts, encrypted storage and reachability policy. Platform adapters own sockets, interface discovery, allowed router mappings, media permissions and secure key stores. Native direct QUIC/TLS and TCP alternatives will be evaluated alongside WebRTC interoperability; do not claim that QUIC is interoperable with WebRTC automatically. A shared UI and localization resources are preferred; avoid duplicating policy. Flutter is a candidate, not a locked dependency.

The differentiator is direct-path orchestration and transparent failure, not a new cipher. The opt-in native continuity v2 protocol exchanges bounded reachability hints directly through its authenticated bootstrap path, and attaches newly dialed sockets to the same live receiver ledger using a recipient-issued token. A future living contact record will persist authenticated, expiring reachability hints; it cannot discover arbitrary new IP addresses without a surviving path or new invitation. Both peers may initiate connections. Multipath requires actual separately reachable paths, not multiple protocol labels on one interface.

## Release boundary
Web preview first; native work after a repeatable browser smoke test and review of protocol boundaries. No universal-connectivity promise. No AI runtime required.
