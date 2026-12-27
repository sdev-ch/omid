# ØMP / 1 (preview envelope specification)

Transport-independent invitation envelope: prefix OMP1. followed by base64url of UTF-8 JSON. The JSON object has exactly keys p (payload) and s (base64url ECDSA signature).

Payload is an ordered JSON array: [1, kind, session, issued, expires, mode, publicKey, sdp]. kind is offer or answer; session is a 128-bit random base64url value; timestamps are Unix milliseconds; mode is text/audio/video; publicKey is base64url DER SPKI P-256; SDP is the gathered local WebRTC description. Expiry equals issued + 600000. Clock skew allowance: 60000 ms. Sign UTF-8 JSON.stringify(p) with ECDSA P-256 SHA-256, Web Crypto raw r||s signature. Verify before applying any remote SDP; require SHA-256 DTLS fingerprints, expected media sections, secure media transports and host candidates; reject duplicate candidate type tokens and non-host candidates. Accept an offer at most once per local browser profile until its expiry. Answers must match the outstanding session and mode.

Identity fingerprint = SHA-256 of DER SPKI, uppercase hexadecimal displayed in groups of four. Compare the complete fingerprint through an independent trusted channel. This is a manual verification step, not a CA or identity directory.

Data channel label omid-v1, ordered reliable. Message JSON: {t:"text",id:UUID,body:string} or {t:"ack",id:UUID}. Body length <= 4000 UTF-16 code units. A receipt means the other client accepted the message into memory, not that the person read it or that it was durably stored.

No trickle signaling server. Wait for complete candidate gathering, then manually exchange envelopes. No relay fallback. Native path negotiation, identity export, contact pinning, files, and protocol evolution require further design and tests.
