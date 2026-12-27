# Native direct transport — 0.1.0 development preview

This is a real Rust TCP/TLS vertical slice, not a finished messenger. Each execution creates an ephemeral identity. Peers exchange the full public certificate through an independently authenticated channel and explicitly provide numeric addresses. TLS 1.3 uses rustls and mutual certificate authentication, exact DER pin checks and ALPN. No public CA store, DNS lookup, external service, signaling or relay. The native framing is OMN1 and is not yet interoperable with browser ØMP/1.

## Build and test

    cargo +1.101.0 test --locked --manifest-path native/Cargo.toml
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- listen 127.0.0.1:9041
    cargo +1.101.0 run --locked --manifest-path native/Cargo.toml -- send 127.0.0.1:9041

Run the two commands in separate terminals; copy each printed public certificate to the other terminal only after independently authenticating it. Send one UTF-8 message and receive a receipt. For a reachable LAN peer use its explicitly supplied numeric IP and a permitted listening address. Do not expose the preview to untrusted internet traffic.

The sender can receive up to eight candidate addresses, tries them sequentially, and selects the first successfully authenticated path. It never retries after starting the application message, since a lost acknowledgment leaves delivery ambiguous. A receipt is an in-memory acknowledgment, not durable storage or human reading.

Tests exercise TCP/TLS on loopback, failed first endpoint, wrong server and client certificate, bounded frames and candidates. IPv6 parsing is tested, not real IPv6 connectivity. No active multipath, path migration, persistent identity, background receive, UI integration, file transfer, calls or Android packaging. Socket IO timeout is per operation; the accept call waits for a connection. No hostile-network resilience or independent security audit is claimed. The protocol does not solve unknown peer addresses or restrictive NATs. No custom cryptography.

CI pins Rust 1.101.0 and the resolved Cargo.lock; install with `rustup toolchain install 1.101.0 --profile minimal`. This ensures a locked dependency resolution, not a claim of bit-identical builds. The ring provider currently emits a post-quantum-support deprecation warning; this preview uses classical TLS 1.3, not post-quantum cryptography. Review dependencies and cryptographic provider before production.
