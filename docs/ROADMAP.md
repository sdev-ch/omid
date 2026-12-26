# 0.1.0 development roadmap

- [x] Public repository and architecture contract.
- [x] Browser vertical slice: signed manual pairing, identity, text, optional media, inspector, initial catalogs.
- [ ] Independent security review and real-device cross-browser test matrix.
- [ ] Native Rust vertical slice with direct QUIC and TCP/TLS, authenticated endpoints, explicit IPv4/IPv6 and consented router mappings.
- [ ] Living contacts, local encrypted outbox, reconnection, multiple interfaces and bounded path selection.
- [ ] QR exchange and accessible native UI with localization parity.
- [ ] Reproducible native builds and distribution: Android, Windows, Linux. Validate platform background behavior honestly.
- [ ] Native translations and accessibility testing; do not advertise untranslated locales.
- [ ] Performance and failure benchmarks vs ICE without relays on identical networks.

Gate each stage on tests. No mandatory intermediaries, no custom cryptography, no invented compatibility percentage. Version remains 0.1.0 until release decisions are made.
