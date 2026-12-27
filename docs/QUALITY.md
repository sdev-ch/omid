# Quality gates — 0.1.0

| Gate | Required evidence |
| --- | --- |
| Protocol | Windows and Linux automated positive/negative cases |
| Web | Two independent Chromium profiles: text, audio, video and teardown |
| Privacy | No external HTTP requests in controlled test; allowed selected candidate pair; no configured ICE servers |
| Physical LAN | Two separate physical devices; capture and record results |
| Remote | Two distinct networks with known reachable paths; document failures |
| Native | Actual Android, Windows and Linux builds and device tests |
| Security | Independent review and remediation before production claims |

Do not conflate same-host fake-media testing with real cross-network connectivity or physical camera testing. Do not claim a gate passes without a linked run or documented result.

Native transport CI: require Windows and Linux compilation, mutual authentication, wrong-peer rejection, pre-send fallback, bounded frames and candidate validation. Do not mark physical networking, active multipath or native application gates as passed from loopback tests.

### Native continuity gate

Require explicit receipt-loss fault injection after recipient memory commit; confirm sender switches to another already authenticated socket, the receiver returns an ordered non-duplicated batch, and all-path loss reports ambiguity. Reject wrong peer certificate, invalid frames, sequence gaps, conflicting duplicate content and cross-session frames. These are loopback tests, not evidence of Wi-Fi/mobile handover.

### Peer path renewal gate

Start with one known endpoint, learn an additional endpoint through authenticated TLS, attach it to the same session token, inject loss of the bootstrap receipt after commit, and verify ordered non-duplicated delivery through the learned endpoint. Test invalid hints, unknown-IP opt-in and a distinct receiver ledger with the same certificate. No claim of physical interface migration or unrestricted NAT traversal from this experiment.

### Live path growth gate

Execute `prove-live` and the native unit tests: establish a single endpoint; confirm first DATA; bind a new listener only then; learn it via a later DATA receipt; inject loss on the original socket after a subsequent commit; confirm four unique ordered messages, one suppressed duplicate, one failed path, and FINISH. Validate registration limits and stop on ambiguity. Run on Windows and Linux. Loopback evidence only.

### Same-epoch recovery gate
Execute `prove-recovery` on both CI operating systems. The only socket closes after the recipient commits DATA; a replacement must authenticate, join the same ledger, suppress the duplicate and confirm two ordered unique messages. Permanent receipt failure must stop within the recovery limit. Existing different-ledger, pin, wire bounds and browser regressions remain required. Controlled loopback only.
