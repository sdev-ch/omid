# Security policy

0.1.0 is a development preview, not independently audited. Do not rely on it for high-risk communications. Use a trusted copy of the client and a secure origin. The host can change JavaScript; an independent distribution and reproducible-build process are future work.

Report vulnerabilities privately through GitHub private vulnerability reporting if enabled; otherwise contact the repository owner without including secrets or exploit material in public issues.

## Threat model
- WebRTC DTLS/SRTP protects content in transit. Signed envelopes bind the SDP and therefore its fingerprints to the advertised identity. Signatures do not prove a real-world identity. Compare full fingerprints independently, every new session.
- The local signing key is non-extractable via Web Crypto and persisted in IndexedDB; origin scripts can still use it. Device compromise and malicious origin updates are outside the protection boundary.
- Offer/answer codes expose SDP, public key, session nonce, timing and possibly IP addresses. Share privately. No anonymity guarantee. Expiry is 10 minutes. Accepted offers are consumed atomically in a local IndexedDB store, retaining only a digest and expiry; the store is capped at 2048 live entries and refuses new offers if full. Clearing browser data removes replay history. The answer remains bound to the fresh offer nonce and mode.
- No external ICE servers are configured. Incoming relay/server-reflexive candidates and mismatched media modes are rejected. The text composer stays disabled until both candidate types are observed as host or peer-reflexive; missing statistics trigger a bounded timeout. Browser media may start before statistics are available, because WebRTC negotiates transport internally. An unacceptable observed path closes the entire session. This is not proof against OS proxies, VPNs, browser services or network-layer observation.
- Messages are in memory only; the remote participant can copy them. No offline delivery. Closing the tab or disconnecting clears the local UI history.
- Camera and mic are requested only on an explicit offer/accept action. Stop tracks on disconnect, connection failure and invitation expiry. Outgoing data channel buffering is bounded by a 256 KiB threshold. No background reception.
- Untrusted text is rendered with textContent, not HTML. Invitation and message size limits are enforced.

## Native preview

The Rust preview uses TLS 1.3 mutual authentication and exact peer-certificate pinning, with optional encrypted persistent keys and explicit numeric addresses. Obtain the certificate via an independently authenticated channel. No automatic retry after application data begins; acknowledgment failure leaves delivery unknown. It is a single-message CLI with bounded input and socket timeouts, not a hardened Internet listener. Native vaults use AES-256-GCM and PBKDF2-HMAC-SHA256 with 600,000 iterations, random salt/nonce and exclusive creation. Interactive CLI passphrases are visibly echoed; production requires secure input and platform key stores. Contact cards are plaintext public certificates and address hints, requiring independent fingerprint verification. Concurrent direct dialing sends application data only on the winning authenticated path. No Web interoperability, active multipath or production listener resilience yet.
