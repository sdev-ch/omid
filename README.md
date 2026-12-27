# Ømid · Zero Middleman

**Just you. Just them.** Open-source, local-first direct communication.

AIO · Human engineering · AI augmented · Open source

## Version 0.1.0 — development preview

The first browser client implements a two-party direct session with manually exchanged, signed invitations; local cryptographic identity; encrypted WebRTC text and optional audio/video; and a local connection inspector. No account, signaling endpoint, STUN server, TURN server, analytics, or runtime CDN is configured by the application.

**Not a production-security release.** Browser and network behavior varies. Direct connectivity is not universal. Verify the full peer fingerprint over an independent trusted channel before accepting. Invitations contain network metadata. A malicious host or compromised browser/device can defeat application security.

## Run

From the repository root, with Python 3 installed:

    python -m http.server 8000 --bind 127.0.0.1

Open http://localhost:8000/ in a current WebRTC-capable browser. HTTPS or localhost is required for Web Crypto and media access. For two physical devices use a trusted HTTPS origin serving these static files; ordinary HTTP on a LAN IP is not a secure context. GitHub Pages may be enabled by the repository owner (main branch, root). It is not required for a locally served copy.

1. Both people open Ømid. Compare identity fingerprints independently.
2. A selects text, audio or video, creates an invitation, and shares it privately.
3. B pastes it, checks A's fingerprint, explicitly accepts, creates a reply, and shares the reply.
4. A pastes the reply and checks B's fingerprint.
5. When a direct data channel opens, send text. Audio/video requires explicit browser permission.
6. Disconnect to release camera/microphone and clear the session's messages.

Accepted invitations are single-use within their validity window in a browser profile. The inspector must observe a permitted selected candidate pair before text sending is enabled. This stricter policy can reduce compatibility on browsers that omit candidate statistics.

For a first smoke test, use two separate browser profiles on the same machine or two devices on the same LAN. Some browsers conceal host candidates with mDNS; this can prevent remote connections. No server fallback is attempted.

## Development

    node --test tests/protocol.test.mjs

Node.js 22+ recommended for protocol tests. The application has no package-install step. The planned native core (Rust), shared UI evaluation, direct IPv4/IPv6 alternatives, multi-path continuity, persistent encrypted conversations, QR pairing, file transfers and native packaging are not implemented in this preview. EN/FR/AR are initial UI catalogs; Arabic needs native review.

Read [architecture](docs/ARCHITECTURE.md), [protocol](docs/PROTOCOL.md), [security](SECURITY.md) and [roadmap](docs/ROADMAP.md). See [LICENSE](LICENSE).

The name is Ømid; technical ASCII paths use omid. Canonical project: https://github.com/sdev-ch/omid.

## Native direct transport preview

A separate Rust TCP/TLS 1.3 vertical slice is described in [native/README.md](native/README.md). It exercises explicitly supplied, authenticated endpoints and pre-send fallback. It is not yet a replacement for the Web client, and does not provide active multipath or native calls. The CI matrix validates native builds separately.
