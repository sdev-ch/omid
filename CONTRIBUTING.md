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

Every material change must update the documentation index as needed, protocol contract if relevant, project decision record, evidence and remaining release gates. Link exact commits and CI runs. Record failed tests and limits. English technical documentation; maintain a French project summary. Contributions must be authorized by the contributor and offered under AGPL-3.0-only for incorporation, unless separately agreed. Contributors retain their own copyrights; no assignment or retroactive withdrawal of MIT rights is implied. Identify third-party code and its license. See LICENSING.md.

Security changes require a finding ID, negative test, recorded result and explicit residual risk. Run security/check.py and the locked test suite; do not bypass security-policy failures. Do not close findings solely on a green build. See docs/DEVSECOPS.md.
