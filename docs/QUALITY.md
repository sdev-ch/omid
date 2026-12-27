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
