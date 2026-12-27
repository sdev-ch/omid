# Ømid · Zero Middleman

**Just you. Just them.** Open-source, local-first direct communication.

AIO · Human engineering · AI augmented · Open source

## Version 0.1.0 — development preview

The first browser client implements a two-party direct session with manually exchanged, signed invitations; local cryptographic identity; encrypted WebRTC text and optional audio/video; and a local connection inspector. No account, signaling endpoint, STUN server, TURN server, analytics, or runtime CDN is configured by the application.

**Not a production-security release.** Browser and network behavior varies. Direct connectivity is not universal. Verify the full peer fingerprint over an independent trusted channel before accepting. Invitations contain network metadata. A malicious host or compromised browser/device can defeat application security.

## Android-first testing
See [Android / Web field-test kit](docs/ANDROID-WEB-FIELD.md) for the APK build, exact source archive and two-device test instructions. The Android preview includes both the bundled Web client and the actual ØMP Rust core; their identities and wire profiles are separate.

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

Node.js 22+ recommended for protocol tests. The application has no package-install step. The native Rust preview implements mutually authenticated TCP/TLS, local encrypted identity, explicit IPv4/IPv6 contacts, bounded parallel paths, continuity and live path growth. Native two-way text chat is validated on desktop CI; the Android field-test UI is in development. Full GUI, persistent encrypted conversations, QR pairing, files and production packaging remain pending. EN/FR/AR are initial UI catalogs; Arabic needs native review.

Read [architecture](docs/ARCHITECTURE.md), [protocol](docs/PROTOCOL.md), [security](SECURITY.md) and [roadmap](docs/ROADMAP.md). See [LICENSE](LICENSE).

The name is Ømid; technical ASCII paths use omid. Canonical project: https://github.com/sdev-ch/omid.

## Native direct transport preview

A separate Rust TCP/TLS 1.3 vertical slice is described in [native/README.md](native/README.md). It exercises explicitly supplied authenticated endpoints, active text-path failover, in-band path growth and bounded same-epoch recovery. It is not yet a replacement for the Web client and does not provide native calls. The CI matrix validates native builds separately.

## Project origin and permanent engineering record

**ØMP — Ømid Protocol**, initiated by the SDEV/AIO project in December 2026. Original project repository: https://github.com/sdev-ch/omid. AIO · Human engineering · AI augmented · Open source.

Start with [documentation index](docs/INDEX.md), [project record](docs/PROJECT-RECORD.md), [protocol family](docs/PROTOCOLS.md), [reproducible evidence](docs/EVIDENCE.md), [product completion plan](docs/PRODUCT-GATES.md), [French overview](docs/FR.md) and [origin and attribution](ORIGIN.md). These documents allow work to resume without any chat history. Worldwide novelty is not established.

This new combined distribution is offered under GNU AGPL v3 only, subject to third-party licenses and preservation of prior MIT grants. See [licensing policy](LICENSING.md), [LICENSE](LICENSE), [legacy MIT notice](LICENSES/MIT-legacy.txt) and [brand policy](TRADEMARKS.md).

### Official distribution policy
Only the current AGPL-3.0-only combined distribution is maintained and promoted; no alternative MIT release is offered for new project work. Historical MIT notices and commit evidence are retained solely to respect existing grants and provenance. See [authors](AUTHORS.md). Do not confuse a historical license grant with the current project license.
