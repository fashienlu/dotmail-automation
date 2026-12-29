"""Small durable threshold gate. No external side effect without dispatch."""
import argparse
import ctypes
import json
import math
import os
import re
import sqlite3
import time
from pathlib import Path

SCHEMA = """CREATE TABLE IF NOT EXISTS tasks (
id TEXT PRIMARY KEY, config TEXT NOT NULL, expires REAL NOT NULL,
state TEXT NOT NULL DEFAULT 'waiting', first_ok REAL, last_sample REAL,
value REAL, event_id TEXT, receipt TEXT)"""

def connect(path):
    db = sqlite3.connect(path, timeout=10)
    db.row_factory = sqlite3.Row
    db.execute(SCHEMA)
    db.executescript("""
    CREATE TABLE IF NOT EXISTS events (
        seq INTEGER PRIMARY KEY, task TEXT, state TEXT,
        recorded_utc TEXT DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
    CREATE TRIGGER IF NOT EXISTS task_added AFTER INSERT ON tasks BEGIN
        INSERT INTO events(task,state) VALUES(new.id,new.state);
    END;
    CREATE TRIGGER IF NOT EXISTS task_changed AFTER UPDATE OF state ON tasks
    WHEN old.state <> new.state BEGIN
        INSERT INTO events(task,state) VALUES(new.id,new.state);
    END;
    """)
    return db

def validate(c):
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", c["id"]):
        raise ValueError("invalid id")
    if type(c["revision"]) is not int or c["revision"] < 1:
        raise ValueError("invalid revision")
    if not isinstance(c["checkpoint"], str) or not 1 <= len(c["checkpoint"]) <= 1000:
        raise ValueError("invalid checkpoint")
    for name in ("below", "hold_seconds", "max_gap_seconds", "ttl_seconds"):
        if type(c[name]) not in (int, float) or not math.isfinite(c[name]):
            raise ValueError("invalid " + name)
    if c["hold_seconds"] < 0 or c["max_gap_seconds"] <= 0 or not 0 < c["ttl_seconds"] <= 31*86400:
        raise ValueError("invalid duration")
    s = c["source"]
    if s["type"] == "number_file":
        s["path"] = str(Path(s["path"]).resolve())
    elif s["type"] != "windows_commit_percent":
        raise ValueError("unsupported source")
    return c

def add(db, config, now=None):
    c = validate(config)
    with db:
        db.execute("INSERT INTO tasks(id,config,expires) VALUES(?,?,?)",
                   (c["id"], json.dumps(c), (time.time() if now is None else now)+c["ttl_seconds"]))

def sample(c):
    try:
        if c["source"]["type"] == "number_file":
            with open(c["source"]["path"], "r", encoding="utf-8-sig") as f:
                text = f.read(129)
                if len(text) > 128:
                    return None
                value = float(text.strip())
        elif os.name == "nt":
            class PERF(ctypes.Structure):
                _fields_ = [("cb", ctypes.c_ulong)] + [(n, ctypes.c_size_t) for n in
                    ("CommitTotal","CommitLimit","CommitPeak","PhysicalTotal","PhysicalAvailable",
                     "SystemCache","KernelTotal","KernelPaged","KernelNonpaged","PageSize")] + [
                    (n, ctypes.c_ulong) for n in ("HandleCount","ProcessCount","ThreadCount")]
            p = PERF()
            p.cb = ctypes.sizeof(p)
            get = ctypes.WinDLL("psapi", use_last_error=True).GetPerformanceInfo
            get.argtypes = [ctypes.POINTER(PERF), ctypes.c_ulong]
            get.restype = ctypes.c_int
            if not get(ctypes.byref(p), p.cb) or p.CommitLimit == 0:
                return None
            value = 100 * p.CommitTotal / p.CommitLimit
        else:
            return None
        return value if math.isfinite(value) else None
    except (OSError, ValueError, ZeroDivisionError):
        return None

def tick(db, task_id=None, now=None, reader=sample):
    now = time.time() if now is None else now
    with db:
        db.execute("BEGIN IMMEDIATE")
        sql = "SELECT * FROM tasks WHERE state IN ('waiting','ready')"
        rows = db.execute(sql + (" AND id=?" if task_id else ""), (task_id,) if task_id else ()).fetchall()
        for row in rows:
            if now >= row["expires"]:
                db.execute("UPDATE tasks SET state='expired' WHERE id=?", (row["id"],))
                continue
            c = json.loads(row["config"])
            value = reader(c)
            good = value is not None and math.isfinite(value) and value < c["below"]
            continuous = row["last_sample"] is not None and 0 <= now-row["last_sample"] <= c["max_gap_seconds"]
            first = (row["first_ok"] if continuous and row["first_ok"] is not None else now) if good else None
            state = "ready" if first is not None and now-first >= c["hold_seconds"] else "waiting"
            db.execute("UPDATE tasks SET state=?,first_ok=?,last_sample=?,value=? WHERE id=?",
                       (state, first, now, value, row["id"]))

def dispatch(db, task_id, sender, now=None, reader=sample):
    now = time.time() if now is None else now
    tick(db, task_id, now, reader)
    with db:
        db.execute("BEGIN IMMEDIATE")
        row = db.execute("SELECT * FROM tasks WHERE id=?", (task_id,)).fetchone()
        if row is None or row["state"] != "ready" or now >= row["expires"]:
            return None
        c = json.loads(row["config"])
        event = f'{task_id}:r{c["revision"]}'
        db.execute("UPDATE tasks SET state='sending',event_id=? WHERE id=?", (event, task_id))
    # The committed claim prevents duplicates even after a crash.
    try:
        body = json.dumps({"event_id":event,"task_id":task_id,"revision":c["revision"],
                           "observed_at_unix":now,"expires_at_unix":row["expires"],
                           "value":row["value"],"checkpoint":c["checkpoint"],
                           "instruction":"Signal only. Verify local facts and standing authorization before acting."},
                          ensure_ascii=False)
        receipt = sender("Automation event: "+event, body)
        if not receipt:
            raise RuntimeError("missing receipt")
    except Exception:
        with db:
            db.execute("UPDATE tasks SET state='unknown' WHERE id=? AND state='sending'", (task_id,))
        return None
    with db:
        db.execute("UPDATE tasks SET state='accepted',receipt=? WHERE id=? AND state='sending'", (str(receipt),task_id))
    return receipt

def close_task(db, task_id, state):
    with db:
        if state == "completed":
            # Explicit operator acknowledgment after actual task verification.
            cur = db.execute("UPDATE tasks SET state=? WHERE id=? AND state IN ('ready','accepted','unknown','sending')",(state,task_id))
        else:
            cur = db.execute("UPDATE tasks SET state=? WHERE id=? AND state IN ('waiting','ready','accepted','unknown','sending')",(state,task_id))
        return cur.rowcount == 1

def watch(db, interval, duration, clock=time.monotonic, sleep=time.sleep, step=tick):
    due = clock()
    end = due + duration
    while clock() < end:
        step(db)
        if not db.execute("SELECT 1 FROM tasks WHERE state='waiting' LIMIT 1").fetchone():
            return
        due += interval
        now = clock()
        if due < now:
            due += math.ceil((now - due) / interval) * interval
        if due >= end:
            return
        sleep(max(0, due - now))

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--db", required=True)
    sub = p.add_subparsers(dest="action", required=True)
    sub.add_parser("list")
    sub.add_parser("events")
    a = sub.add_parser("add"); a.add_argument("config")
    sub.add_parser("tick")
    w = sub.add_parser("watch"); w.add_argument("--interval",type=float,default=5); w.add_argument("--duration",type=float,default=120)
    for name in ("dispatch","complete","cancel"):
        sub.add_parser(name).add_argument("id")
    a = p.parse_args()
    db = connect(a.db)
    try:
        if a.action == "add":
            add(db,json.loads(Path(a.config).read_text(encoding="utf-8-sig")))
        elif a.action == "tick":
            tick(db)
        elif a.action == "watch":
            if not 0.1 <= a.interval <= 3600 or not 0 < a.duration <= 86400:
                p.error("bounded interval/duration required")
            watch(db, a.interval, a.duration)
        elif a.action == "events":
            for row in db.execute("SELECT * FROM events ORDER BY seq"):
                print(json.dumps(dict(row)))
        elif a.action == "dispatch":
            from gmail_sender import send
            print("accepted" if dispatch(db,a.id,send) else "not sent or delivery uncertain; inspect list")
        elif a.action in ("complete","cancel"):
            if not close_task(db,a.id,"completed" if a.action=="complete" else "cancelled"):
                p.error("task not found or already terminal")
        else:
            print(json.dumps([dict(r) for r in db.execute("SELECT id,state,expires,value,last_sample,event_id,receipt FROM tasks ORDER BY id")],indent=2))
    finally:
        db.close()

if __name__ == "__main__":
    main()
