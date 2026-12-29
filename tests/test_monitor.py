import base64
import email
import importlib.util
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"dotmail-automation"/"scripts"))
import monitor as m
import gmail_sender as g

class GateTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.path=Path(self.temp.name)/"state.sqlite"
        self.db=m.connect(self.path)
        self.c={"id":"x","revision":1,"checkpoint":"demo", "source":{"type":"number_file","path":str(Path(self.temp.name)/"value")},"below":85,"hold_seconds":10,"max_gap_seconds":6,"ttl_seconds":100}
        m.add(self.db,self.c,0)
    def tearDown(self):
        self.db.close()
        self.temp.cleanup()
    def state(self):
        return self.db.execute("SELECT state FROM tasks").fetchone()[0]
    def tick(self,t,value):
        m.tick(self.db,now=t,reader=lambda _:value)
    def ready(self):
        for t in (1,6,11): self.tick(t,70)
        self.assertEqual(self.state(),"ready")
    def test_stable_window(self):
        self.tick(1,70); self.tick(6,70); self.assertEqual(self.state(),"waiting")
        self.tick(11,70); self.assertEqual(self.state(),"ready")
        self.tick(12,90); self.assertEqual(self.state(),"waiting")
    def test_unknown_and_gap(self):
        self.tick(1,70); self.tick(10,70); self.tick(11,None)
        self.tick(16,70); self.tick(21,70); self.assertEqual(self.state(),"waiting")
        self.tick(26,70); self.assertEqual(self.state(),"ready")
    def test_restart(self):
        self.tick(1,70); self.db.close(); self.db=m.connect(self.path)
        self.tick(6,70); self.tick(11,70); self.assertEqual(self.state(),"ready")
    def test_expiration(self):
        self.ready(); self.tick(100,70); self.assertEqual(self.state(),"expired")
    def test_cancel(self):
        self.ready(); m.close_task(self.db,"x","cancelled")
        self.assertIsNone(m.dispatch(self.db,"x",lambda *_:self.fail("sent"),12,lambda _:70))
    def test_dedup(self):
        self.ready(); calls=[]
        def send(*args): calls.append(args); return "receipt"
        self.assertEqual(m.dispatch(self.db,"x",send,12,lambda _:70),"receipt")
        self.assertIsNone(m.dispatch(self.db,"x",send,13,lambda _:70))
        self.assertEqual(len(calls),1); self.assertEqual(self.state(),"accepted")
        self.assertTrue(m.close_task(self.db,"x","completed")); self.assertEqual(self.state(),"completed")
    def test_unknown_delivery(self):
        self.ready()
        def bad(*_): raise TimeoutError()
        self.assertIsNone(m.dispatch(self.db,"x",bad,12,lambda _:70))
        self.assertEqual(self.state(),"unknown")
        self.assertIsNone(m.dispatch(self.db,"x",lambda *_:self.fail("retry"),13,lambda _:70))
    def test_stale_ready(self):
        self.ready()
        self.assertIsNone(m.dispatch(self.db,"x",lambda *_:self.fail("sent"),30,lambda _:70))
        self.assertEqual(self.state(),"waiting")
    def test_revalidation(self):
        self.ready()
        self.assertIsNone(m.dispatch(self.db,"x",lambda *_:self.fail("sent"),12,lambda _:90))
    def test_file(self):
        path=Path(self.c["source"]["path"]); path.write_text("70",encoding="utf-8")
        self.assertEqual(m.sample(self.c),70)
        path.write_text("nan",encoding="utf-8"); self.assertIsNone(m.sample(self.c))
    @unittest.skipUnless(os.name=="nt","Windows commit sensor")
    def test_commit(self):
        self.assertTrue(0<=m.sample({"source":{"type":"windows_commit_percent"}})<=100)

class MailTests(unittest.TestCase):
    def test_mime(self):
        raw=g.build_message("owner@example.com","测试","正文")
        msg=email.message_from_bytes(base64.urlsafe_b64decode(raw),policy=email.policy.default)
        self.assertEqual(msg["To"],"owner@example.com")
        self.assertEqual(msg["Subject"],"测试")
        self.assertEqual(msg.get_content().strip(),"正文")
    def test_recipient_injection(self):
        with self.assertRaises(ValueError): g.build_message("a@example.com\nBcc: x@example.com","x","y")

if __name__=="__main__":
    unittest.main()
