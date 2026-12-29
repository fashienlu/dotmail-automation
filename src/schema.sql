CREATE TABLE IF NOT EXISTS tasks (
 id TEXT PRIMARY KEY, config TEXT NOT NULL, expires REAL NOT NULL,
 state TEXT NOT NULL DEFAULT 'waiting', first_ok REAL, last_sample REAL,
 value REAL, event_id TEXT, receipt TEXT);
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
