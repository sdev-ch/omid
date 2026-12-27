"""Exercise the real policy gate in a temporary repository copy."""
import json,pathlib,shutil,subprocess,sys,tempfile,unittest
ROOT=pathlib.Path(__file__).resolve().parent.parent
class PolicyTest(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory()
  self.addCleanup(self.tmp.cleanup)
  self.root=pathlib.Path(self.tmp.name)
  for folder in ["security",".github","vendor","assets","android/app/src/main/java/ch/sdev/omid"]:
   shutil.copytree(ROOT/folder,self.root/folder)
  shutil.copy2(ROOT/"index.html",self.root/"index.html")
 def run_check(self,*args):
  return subprocess.run([sys.executable,str(self.root/"security/check.py"),*args],capture_output=True,text=True)
 def test_valid_dev_and_blocked_release(self):
  self.assertEqual(self.run_check().returncode,0)
  result=self.run_check("--release")
  self.assertNotEqual(result.returncode,0)
  self.assertIn("Production release blocked",result.stderr)
 def test_tampered_vendor_and_unpinned_action(self):
  p=self.root/"vendor/qrcode.js";original=p.read_bytes();p.write_bytes(original+b"\n// tamper")
  self.assertNotEqual(self.run_check().returncode,0);p.write_bytes(original)
  p=self.root/".github/workflows/ci.yml";p.write_text(p.read_text().replace("actions/checkout@11d5960a326750d5838078e36cf38b85af677262","actions/checkout@v4"))
  self.assertIn("Unpinned action",self.run_check().stderr)
 def test_false_closure_rejected(self):
  p=self.root/"security/findings.json";f=json.loads(p.read_text());f["findings"][0]["status"]="closed";p.write_text(json.dumps(f))
  self.assertIn("Closed finding without linked evidence",self.run_check().stderr)
 def test_csp_and_javascript_bridge_fail_closed(self):
  p=self.root/"index.html";original=p.read_text();p.write_text(original.replace("connect-src 'none'","connect-src *"))
  self.assertIn("CSP weakened",self.run_check().stderr);p.write_text(original)
  p=self.root/"android/app/src/main/java/ch/sdev/omid/MainActivity.java";p.write_text(p.read_text()+"\n// addJavascriptInterface(")
  self.assertIn("WebView boundary weakened",self.run_check().stderr)
if __name__=="__main__": unittest.main()
