# Security policy

0.1.0 is a development preview, not independently audited. Do not rely on it for high-risk communications. Use a trusted copy of the client and a secure origin. The host can change JavaScript; an independent distribution and reproducible-build process are future work.

Report vulnerabilities privately through GitHub private vulnerability reporting if enabled; otherwise contact the repository owner without including secrets or exploit material in public issues.

## Threat model
- WebRTC DTLS/SRTP protects content in transit. Signed envelopes bind the SDP and therefore its fingerprints to the advertised identity. Signatures do not prove a real-world identity. Compare full fingerprints independently, every new session.
- The local signing key is non-extractable via Web Crypto and persisted in IndexedDB; origin scripts can still use it. Device compromise and malicious origin updates are outside the protection boundary.
- Offer/answer codes expose SDP, public key, session nonce, timing and possibly IP addresses. Share privately. No anonymity guarantee. Expiry is 10 minutes; no durable replay database in this preview. Answers are bound to a fresh offer nonce; accepting a replayed offer is still possible before expiry.
- No external ICE servers are configured. Incoming relay/server-reflexive candidates are rejected, and observed selected pairs are inspected when stats expose them. This is not proof against OS proxies, VPNs, browser services or network-layer observation.
- Messages are in memory only; the remote participant can copy them. No offline delivery. Closing the tab or disconnecting clears the local UI history.
- Camera and mic are requested only on an explicit offer/accept action. Stop tracks on disconnect. No background reception.
- Untrusted text is rendered with textContent, not HTML. Invitation and message size limits are enforced.
