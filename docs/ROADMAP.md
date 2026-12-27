# 0.1.0 development roadmap

- [x] Public repository and architecture contract.
- [x] Browser vertical slice: signed manual pairing, identity, text, optional media, inspector, initial catalogs.
- [ ] Independent security review and real-device cross-browser test matrix.
- [x] Native TCP/TLS vertical slice with authenticated endpoints, encrypted identity vaults, manual contact cards and concurrent direct candidate selection.
- [x] Native bounded text-batch continuity across multiple retained authenticated sockets, with receipt-loss fault injection and duplicate suppression.
- [x] Native in-band peer path expansion at session bootstrap; live ledger attachment and explicit address-hint policy.
- [x] Stateful native sender and in-session path expansion from locally registered listeners, with runnable controlled failure proof.
- [ ] Interactive duplex sessions, automatic interface monitoring/withdrawal and replenishment beyond known endpoints, native QUIC, consented router mappings, secure platform credential stores and media migration.
- [ ] Living contacts, local encrypted outbox, reconnection, multiple interfaces and bounded path selection.
- [ ] QR exchange and accessible native UI with localization parity.
- [ ] Reproducible native builds and distribution: Android, Windows, Linux. Validate platform background behavior honestly.
- [ ] Native translations and accessibility testing; do not advertise untranslated locales.
- [ ] Performance and failure benchmarks vs ICE without relays on identical networks.

Gate each stage on tests. No mandatory intermediaries, no custom cryptography, no invented compatibility percentage. Version remains 0.1.0 until release decisions are made.

- Same-epoch DATA recovery: implemented in the recovery development cycle; consult associated PR and CI for validation.
- Converge on the product: duplex UI, real-device and cross-network proof, secure credential entry, independent audit, signed distribution. Do not add a wire version without a necessary compatibility change.

- Native bidirectional application chat profile, idle path growth, incremental receive events and CLI: implemented in direct-chat cycle; consult associated CI before marking validated. True simultaneous media streaming and native GUI remain pending.

- Android and Web first: compile Rust for Android from the first APK; dual-profile field validation without a new intermediary. Windows GUI deferred, desktop Rust regression coverage retained.
