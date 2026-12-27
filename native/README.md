# Native direct transport — 0.1.0 development preview

This is a real Rust TCP/TLS vertical slice, not a finished messenger. Legacy listen/send commands generate an ephemeral identity. Persistent commands use an encrypted local vault. Peers exchange the full public certificate through an independently authenticated channel and explicitly provide numeric addresses. TLS 1.3 uses rustls and mutual certificate authentication, exact DER pin checks and ALPN. No public CA store, DNS lookup, external service, signaling or relay. The native framing is OMN1 and is not yet interoperable with browser ØMP/1.

## Build and test

    cargo +1.101.0 test --locked --manifest-path native/Cargo.toml
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- listen 127.0.0.1:9041
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- send 127.0.0.1:9041

Run the two commands in separate terminals; copy each printed public certificate to the other terminal only after independently authenticating it. Send one UTF-8 message and receive a receipt. For a reachable LAN peer use its explicitly supplied numeric IP and a permitted listening address. Do not expose the preview to untrusted internet traffic.

The legacy sender can receive up to eight candidate addresses, races them concurrently under a shared establishment deadline and selects the first successfully authenticated path. Losing attempts may authenticate but receive no application message. It never retries after starting the application message, since a lost acknowledgment leaves delivery ambiguous. A receipt is an in-memory acknowledgment, not durable storage or human reading.

Tests exercise TCP/TLS on loopback, failed first endpoint, wrong server and client certificate, bounded frames and candidates. IPv6 loopback is exercised when available. The legacy single-message mode does not maintain active multipath. No background receive, UI integration, file transfer, calls or Android packaging. An absolute deadline bounds handshake and message operations; the accept call still waits for a connection. No hostile-network resilience or independent security audit is claimed. The protocol does not solve unknown peer addresses or restrictive NATs. No custom cryptography.

CI pins Rust 1.101.0 and the resolved Cargo.lock; install with `rustup toolchain install 1.101.0 --profile minimal`. This ensures a locked dependency resolution, not a claim of bit-identical builds. The ring provider currently emits a post-quantum-support deprecation warning; this preview uses classical TLS 1.3, not post-quantum cryptography. Review dependencies and cryptographic provider before production.

## Persistent identity and contacts (development preview)

    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- identity-create alice.omid
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- card-export alice.omid alice.omid-contact 127.0.0.1:9041
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- identity-show alice.omid

Create a separate vault/card for Bob. Exchange public cards privately, and independently compare the full SHA-256 certificate fingerprints. Then run the following in separate terminals (Bob's card must contain the address on which Bob listens):

    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- listen-with bob.omid alice.omid-contact 127.0.0.1:9042
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- send-with alice.omid bob.omid-contact

The encrypted vault uses AES-256-GCM, PBKDF2-HMAC-SHA256 (600,000 iterations), random salt and nonce, bounded parsing and exclusive file creation. Use a strong unique passphrase. There is no password recovery. **The preview CLI visibly echoes interactive passphrase input**; do not use a shared/recorded terminal. No OS keychain integration or memory-erasure guarantee. Unix vault creation requests mode 0600; Windows permissions depend on the containing directory. Contact cards are plaintext public certificates and explicit numeric addresses, not signed address claims. They must be shared privately; never publish real user cards or vaults. Each persistent send/listen requires independently verified fingerprint entry. No automatic address update or directory.

## Direct continuity session (native only)

The new `omid-continuity/1` ALPN is separate from the legacy one-message protocol. Exchange verified cards with two or more reachable addresses on the **same recipient process**. For a local test, put `127.0.0.1:9042` and `127.0.0.1:9043` in Bob's contact card, then use:

    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- listen-session bob.omid alice.omid-contact 127.0.0.1:9042 127.0.0.1:9043
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- send-session alice.omid bob.omid-contact

Enter a finite batch of up to 256 text messages, then a blank line to send. The listener has a 60-second lifetime, receives one logical session, and prints its accepted prefix after closing. It does not implement interactive duplex chat. All authenticated sockets remain available until dropped or session close. Path order adapts to measured handshake/receipt latency; timeouts are bounded per frame, split across remaining paths. No automatic redial after a failure. Each recipient listener uses the same pinned peer and shared in-memory ledger: commit before receipt, duplicate suppression, reject conflicting duplicates and out-of-order frames. A sender retries the identical frame on another live path when a receipt is lost. If all paths fail, show the confirmed prefix and explicitly ambiguous message; do not create a new session automatically. A separate finish receipt confirms session termination. The recipient process must remain alive: no durable exactly-once or crash-recovery promise. Distinct sockets do not prove distinct physical links. Local tests deliberately close a path after commit but before receipt.

## Peer path renewal — `omid-continuity/2`

The new opt-in mode learns additional numeric addresses directly from the pinned peer over an authenticated bootstrap socket. The receiver advertises its explicit bound addresses and issues a random session join token. Each extra path must independently pass mutual TLS and attach to the same live ledger before data. A receiver with the same certificate but a fresh process cannot accept a previous token. No DNS, public discovery, external signaling or relay. No changes to the v1 mode.

For a local test, export Bob's card with **only** 127.0.0.1:9042, then start Bob with two explicit listeners:

    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- listen-renew bob.omid alice.omid-contact 127.0.0.1:9042 127.0.0.1:9043
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- send-renew alice.omid bob.omid-contact

The second endpoint is learned in-band and attached before the first data frame. Default policy accepts new ports only on initial card IPs. The optional sender flag `--allow-new-ip` explicitly permits new unicast IP hints from the verified peer; this can cause bounded connection attempts to addresses claimed by that peer, including other LAN hosts. TLS pinning and token checking prevent sending conversation data to those hosts. Do not enable it for untrusted contacts. Loopback is excluded unless initially selected; wildcard, multicast, broadcast, link-local and IPv4-mapped IPv6 hints are rejected. At most eight active sockets. No automatic address discovery, dynamic interface monitoring or continual replenishment yet; this is one expansion after session bootstrap. Both processes must remain online; no crash recovery. See [protocol](../docs/PEER-PATH-RENEWAL.md).

## Live path growth — `omid-continuity/3`

Run the controlled executable proof, no accounts or configuration needed:

    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- prove-live

This creates two ephemeral identities, connects on one loopback endpoint, sends and confirms one message, binds a genuinely new listener, learns it in the next DATA receipt, then deliberately closes the original path after a later commit but before its receipt. Four ordered unique messages must arrive; one duplicate must be suppressed. Fault selection is deterministic in this local proof only. No external service.

`listen-live VAULT PEER_CARD BIND...` and `send-live VAULT PEER_CARD [--allow-new-ip]` use the v3 protocol. Sender enters and transmits one line at a time; recipient prints the accepted prefix on completion. A local platform adapter may add already-bound listeners during the session through `ListenerControl::add`; CLI listeners are fixed at launch. Each DATA receipt carries an authenticated snapshot of explicit bound addresses; newly permitted endpoints are dialed and attached to the current receiver token. Default known-IP policy is unchanged. Eight listener registrations total; eight new connection attempts total; eight active paths maximum. No continuous discovery, withdrawal, full duplex or background process. Bounded same-epoch redial is supported for DATA only. The receiver window is at most 120 seconds, and each DATA/attachment operation is separately bounded. See [specification](../docs/LIVE-PATH-GROWTH.md).

### Same-epoch recovery
Run `cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- prove-recovery`. The sole socket is closed after commit, a new socket joins the same recipient ledger, and two unique ordered messages must be confirmed. Only previously attached addresses may be retried, once each, at most eight recovery attempts. The receiver must still be listening and retain its ledger. No recovery of a lost FINISH on a new socket. No new wire version.

## Bidirectional direct chat

Run the controlled proof: `cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- prove-chat`.

With independently verified persistent identities and cards, run `chat-listen bob.omid alice.omid-contact 127.0.0.1:9042` and `chat-connect alice.omid bob.omid-contact` (prefix each with the usual cargo run command). Type messages at either terminal; `/quit` requests closure. The connector polls while idle, so Bob can speak first without a new inbound connection to Alice. One reachable Bob endpoint is enough. The receiving window is 120 seconds. The listener CLI binds fixed addresses; platform API can add listeners. Terminal input may echo secrets as noted above. Text is printed escaped to avoid terminal control sequences. No persistence, no GUI, no true full-duplex media. See [direct chat](../docs/DIRECT-CHAT.md).

Security gate update: interactive TTY passphrase entry now fails closed until a secure no-echo provider is implemented; use only a trusted non-logging stdin secret pipe for development. The chat receiver supports local abort, including blocked socket I/O. Android connector cancellation remains bounded, not immediate.

Signed contact revision (v2): `card-export` now signs all addresses and timestamps with the existing identity. Recreate old v1 cards, which are refused. Cards expire after 24 hours. Both endpoints must verify fingerprints independently; no automatic directory, ownership proof or relay.
