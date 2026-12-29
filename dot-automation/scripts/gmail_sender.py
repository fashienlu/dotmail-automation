"""Optional Gmail API adapter. Requires a user-authorized secure OS keyring."""
import argparse
from getpass import getpass
import base64
import json
import mimetypes
import re
from email.message import EmailMessage
from pathlib import Path

SCOPE = ["https://www.googleapis.com/auth/gmail.send"]
SERVICE = "dot-automation-skill"
PROFILE = "gmail-sender-v1"

def secure_store():
    import keyring
    backend = keyring.get_keyring()
    # Fail closed: reject plaintext, fail/null and unreviewed alternative backends.
    allowed = ("keyring.backends.Windows", "keyring.backends.macOS",
               "keyring.backends.SecretService", "keyring.backends.kwallet")
    if not type(backend).__module__.startswith(allowed):
        raise RuntimeError("Select a supported encrypted OS keyring backend")
    return keyring

def build_message(recipient, subject, body, attachments=()):
    if not re.fullmatch(r"[^@\s<>]+@[^@\s<>]+\.[^@\s<>]+", recipient):
        raise ValueError("invalid single recipient")
    msg = EmailMessage()
    msg["To"] = recipient
    msg["Subject"] = subject
    msg.set_content(body)
    total = 0
    for item in attachments:
        path = Path(item)
        if not path.is_file():
            raise ValueError("attachment is not a file")
        with path.open("rb") as f:
            data = f.read(8*1024*1024-total+1)
        total += len(data)
        if total > 8*1024*1024:
            raise ValueError("attachment size exceeds 8 MiB")
        kind = mimetypes.guess_type(path.name)[0] or "application/octet-stream"
        main, sub = kind.split("/",1)
        msg.add_attachment(data, maintype=main, subtype=sub, filename=path.name)
    return base64.urlsafe_b64encode(msg.as_bytes()).decode("ascii")

def setup(client, recipient):
    build_message(recipient, "setup", "")
    if getpass("Type the exact recipient to confirm: ").strip() != recipient:
        raise RuntimeError("confirmation mismatch")
    from google_auth_oauthlib.flow import InstalledAppFlow
    store = secure_store()
    config = json.loads(Path(client).read_text(encoding="utf-8-sig"))
    if set(config) != {"installed"}:
        raise ValueError("Desktop client required")
    app = config["installed"]
    if (app["auth_uri"] != "https://accounts.google.com/o/oauth2/auth" or
            app["token_uri"] != "https://oauth2.googleapis.com/token"):
        raise ValueError("Unexpected OAuth endpoints")
    flow = InstalledAppFlow.from_client_config(config, scopes=SCOPE, autogenerate_code_verifier=True)
    creds = flow.run_local_server(host="127.0.0.1",port=0,access_type="offline",prompt="consent",
                                  authorization_prompt_message=None, timeout_seconds=180)
    if set(creds.granted_scopes or creds.scopes or ()) != set(SCOPE):
        raise RuntimeError("Unexpected grant")
    if not creds.refresh_token:
        raise RuntimeError("OAuth did not return a refresh token")
    store.set_password(SERVICE,PROFILE,json.dumps({"recipient":recipient,"credentials":json.loads(creds.to_json())}))

def send(subject, body, attachments=()):
    from google.auth.transport.requests import AuthorizedSession, Request
    from google.oauth2.credentials import Credentials
    store = secure_store()
    data = store.get_password(SERVICE,PROFILE)
    if not data:
        raise RuntimeError("Run setup first")
    profile = json.loads(data)
    creds = Credentials.from_authorized_user_info(profile["credentials"], scopes=SCOPE)
    if not creds.valid:
        creds.refresh(Request())
        profile["credentials"] = json.loads(creds.to_json())
        store.set_password(SERVICE,PROFILE,json.dumps(profile))
    recipient = profile["recipient"]
    raw = build_message(recipient,subject,body,attachments)
    # Disable auth-triggered automatic resend for a potentially non-idempotent POST.
    with AuthorizedSession(creds,max_refresh_attempts=0) as session:
        result = session.post("https://gmail.googleapis.com/gmail/v1/users/me/messages/send",
                              json={"raw":raw},timeout=30,allow_redirects=False)
        if result.status_code != 200:
            raise RuntimeError("Gmail API HTTP "+str(result.status_code))
        return result.json()["id"]

def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="action", required=True)
    s = sub.add_parser("setup"); s.add_argument("--client",required=True)
    s = sub.add_parser("send"); s.add_argument("--subject",required=True); s.add_argument("--body",required=True); s.add_argument("--attachment",action="append",default=[])
    sub.add_parser("revoke-local")
    a = p.parse_args()
    if a.action=="setup":
        try:
            setup(a.client, getpass("Your verified Dotmail address: ").strip())
        except Exception:
            p.exit(1,"Setup failed. Check Desktop JSON, recipient confirmation, OS keyring and browser consent within 180s.\n")
        print("Gmail send-only profile saved.")
    elif a.action=="send":
        try:
            print("Gmail accepted:",send(a.subject,a.body,a.attachment))
        except Exception:
            p.exit(1,"Delivery failed or uncertain; inspect Gmail before retrying.\n")
    else:
        store=secure_store()
        if store.get_password(SERVICE,PROFILE):
            store.delete_password(SERVICE,PROFILE)
        print("Local credential removed. Revoke server authorization separately.")

if __name__ == "__main__":
    main()
