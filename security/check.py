"""Fail closed on security policy regression. No network, no third-party Python dependencies."""
import argparse, json, pathlib, re, subprocess, sys
root=pathlib.Path(__file__).resolve().parent.parent
def read(p): return (root/p).read_text(encoding="utf-8")
def require(ok, message):
    if not ok: raise SystemExit(message)
inv=json.loads(read("security/inventory.json"))
for item in inv["vendor"]:
    actual=subprocess.check_output(["git","hash-object",str(root/item["path"])],text=True,cwd=root).strip()
    require(actual==item["gitBlob"],"Unreviewed vendor/brand blob: "+item["path"])
allowed=set(inv["actions"].values())
for p in (root/".github/workflows").glob("*.yml"):
    s=p.read_text(encoding="utf-8")
    for a in re.findall(r"(?m)^\s*(?:-\s*)?uses:\s*(\S+)",s):
        require(a in allowed and bool(re.fullmatch(r"[^@]+@[0-9a-f]{40}",a)),"Unpinned action: "+a)
    require("pull_request_target:" not in s,"Privileged untrusted PR trigger")
    require("contents: write" not in s,"Unexpected repository write permission")
html=read("index.html")
require("connect-src 'none'" in html and "script-src 'self'" in html,"CSP weakened")
require(not re.search(r'<script[^>]+src=["\x27]https?://',html),"Remote script")
java=read("android/app/src/main/java/ch/sdev/omid/MainActivity.java")
require("addJavascriptInterface(" not in java and "setAllowFileAccess(false)" in java and "setAllowContentAccess(false)" in java,"WebView boundary weakened")
findings=json.loads(read("security/findings.json"))["findings"]
require({f["id"] for f in findings}=={f"SEC-{n:02}" for n in range(1,13)} and len(findings)==12,"Finding registry incomplete")
require(all(f["status"] in {"open","partial","mitigated","closed"} and f["severity"] in {"high","medium","low"} and isinstance(f["detail"],str) and f["detail"].strip() for f in findings),"Invalid finding state")
require(all(f["status"]!="closed" or isinstance(f.get("evidence"),list) and len(f["evidence"])>0 and all(isinstance(e,str) and e.startswith("https://github.com/sdev-ch/omid/") for e in f["evidence"]) for f in findings),"Closed finding without linked evidence")
parser=argparse.ArgumentParser();parser.add_argument("--release",action="store_true");args=parser.parse_args()
pending=[f["id"] for f in findings if f["status"]!="closed"]
print("Tracked unresolved findings:",", ".join(pending))
if args.release: require(not pending,"Production release blocked: unresolved findings")
print("Security policy checks passed; this does not certify absence of vulnerabilities.")
