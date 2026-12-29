import contextlib
import io
import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"dotmail-automation"/"scripts"))
import monitor as m
import gmail_sender as g


class Recovery(unittest.TestCase):
    def test_interrupted_claim(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)/"db"
            with contextlib.closing(m.connect(path)) as db:
                m.add(db, dict(id="demo", revision=1, checkpoint="test", below=1,
                               source=dict(type="number_file", path="x"),
                               hold_seconds=0, max_gap_seconds=2, ttl_seconds=60), 0)
                m.tick(db, now=1, reader=lambda _: 0)
                with self.assertRaises(KeyboardInterrupt):
                    m.dispatch(db, "demo", Mock(side_effect=KeyboardInterrupt), 2, lambda _: 0)
            with contextlib.closing(m.connect(path)) as db:
                sender = Mock()
                m.dispatch(db, "demo", sender, 3, lambda _: 0)
                sender.assert_not_called()
                m.close_task(db, "demo", "cancelled")
                self.assertEqual([r[0] for r in db.execute("SELECT state FROM events ORDER BY seq")],
                                 ["waiting", "ready", "sending", "cancelled"])

    def test_cadence(self):
        times = []
        now = 0
        def advance(seconds):
            nonlocal now
            now += seconds
        def step(db):
            times.append(now)
            advance(1.2 if len(times) == 2 else .25)
        m.watch(Mock(), 1, 5, lambda: now, advance, step)
        self.assertEqual(times, [0, 1, 3, 4])

    @unittest.skipUnless(importlib.util.find_spec("google_auth_oauthlib"), "optional Gmail")
    def test_setup(self):
        address = "demo@example.org"
        app = dict(auth_uri="https://accounts.google.com/o/oauth2/auth",
                   token_uri="https://oauth2.googleapis.com/token")
        store = Mock()
        output = io.StringIO()
        with tempfile.TemporaryDirectory() as folder, patch.object(g, "secure_store", return_value=store),                 patch.object(g, "getpass", return_value=address), contextlib.redirect_stdout(output),                 patch("google_auth_oauthlib.flow.InstalledAppFlow.from_client_config") as create:
            client = Path(folder)/"app.json"
            client.write_text(json.dumps({"web": app}))
            with self.assertRaises(ValueError):
                g.setup(client, address)
            create.assert_not_called()
            client.write_text(json.dumps({"installed": app}))
            run = create.return_value.run_local_server
            creds = run.return_value
            creds.granted_scopes = ["unexpected"]
            with self.assertRaises(RuntimeError):
                g.setup(client, address)
            store.set_password.assert_not_called()
            creds.granted_scopes = ["https://www.googleapis.com/auth/gmail.send"]
            creds.to_json.return_value = "{}"
            g.setup(client, address)
            self.assertEqual(create.call_args.kwargs["scopes"], creds.granted_scopes)
            self.assertIsNone(run.call_args.kwargs["authorization_prompt_message"])
            store.set_password.assert_called_once()
            self.assertNotIn(address, output.getvalue())

class Installation(unittest.TestCase):
    def test_skill_identity(self):
        root = Path(g.__file__).resolve().parents[1]
        self.assertEqual(root.name, "dotmail-automation")
        self.assertIn("name: " + root.name, (root/"SKILL.md").read_text(encoding="utf8").splitlines())
        self.assertEqual((g.SERVICE, g.PROFILE), ("dot-automation-skill", "gmail-sender-v1"))
        self.assertEqual(g.SCOPE, ["https://www.googleapis.com/auth/gmail.send"])

    def test_no_fallback_store(self):
        with patch.object(sys, "platform", "linux"), self.assertRaises(RuntimeError):
            g.secure_store()
