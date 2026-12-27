# Contribution and release discipline

Keep 0.1.0 as the product version until a release is explicitly approved. Work on a branch and open a pull request. Never merge a failing or unverified change.

## Required checks
- All protocol tests on Windows and Linux.
- Browser regression for text, audio and video, identity persistence, localized UI, consent, teardown and privacy policy.
- Negative tests for untrusted input and state transitions.
- No runtime external application service, hidden relay, analytics, or dependency on AIO.
- Clearly identify tested environments and untested hardware, networks and browsers.
- Changes to security guarantees require corresponding SECURITY.md and protocol documentation updates.

Use standard cryptography, least privilege and bounded resources. Prefer fail-closed behavior to silently weakening the zero-middleman policy. Native multi-interface and cross-network testing remain separate release gates. CI success is not independent certification.

A maintainer must configure GitHub branch protection to enforce required checks at repository level; this document by itself does not enforce them.
