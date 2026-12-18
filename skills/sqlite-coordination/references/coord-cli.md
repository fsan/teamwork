# SQLite coordination reference

Complete schema, helper CLI source, and raw `python3` snippets for the `sqlite-coordination`
skill. The Herdr image has `python3` with stdlib `sqlite3` but no `sqlite3` CLI.

This file is documentation. If the team wants the reusable helper, read this reference and use the
`write` tool to create `/workspace/.coord/coord.py` with the source in the last section (create the
directory first with `mkdir -p /workspace/.coord`). Nothing needs to be executed from the skill
directory. All commands below assume:

```bash
COORD=/workspace/.coord/coord.py
# DB path: --db, $COORD_DB, or /workspace/.coord/<STORMO_TEAM_ID|HERDR_PANE_ID|default>.db
# Agent:   --agent/--by/--from, $COORD_AGENT, $STORMO_AGENT_NAME, $HERDR_PANE_ID, or "agent"
```

## Schema (v1)

```sql
-- PRAGMAs on every connection: journal_mode=WAL, busy_timeout=5000, synchronous=NORMAL, foreign_keys=ON
CREATE TABLE agents (
  name TEXT PRIMARY KEY,
  role TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'active',
  current_task_id INTEGER,
  last_seen TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_read_message_id INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE tasks (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  key TEXT UNIQUE,                       -- idempotency key (nullable)
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'pending'
    CHECK (status IN ('pending','in_progress','blocked','done','failed','cancelled')),
  priority INTEGER NOT NULL DEFAULT 0,    -- higher first
  owner TEXT,
  result TEXT,
  artifacts TEXT NOT NULL DEFAULT '[]',   -- JSON array of paths/keys
  attempts INTEGER NOT NULL DEFAULT 0,
  created_by TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  claimed_at TEXT,
  lease_expires_at TEXT
);
CREATE TABLE messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  key TEXT UNIQUE,                        -- idempotency key (nullable)
  ts TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  sender TEXT NOT NULL,
  recipient TEXT NOT NULL DEFAULT '*',    -- agent name, '*', 'all', or 'master'
  topic TEXT,
  body TEXT NOT NULL,
  ref_task_id INTEGER,
  ref_path TEXT
);
CREATE TABLE artifacts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  key TEXT NOT NULL UNIQUE,
  kind TEXT NOT NULL DEFAULT 'file',
  path TEXT,
  url TEXT,
  title TEXT NOT NULL DEFAULT '',
  summary TEXT NOT NULL DEFAULT '',
  created_by TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  sha256 TEXT,
  meta TEXT NOT NULL DEFAULT '{}'
);
CREATE TABLE kv (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_by TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TABLE locks (
  name TEXT PRIMARY KEY,
  owner TEXT NOT NULL,
  acquired_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  expires_at TEXT NOT NULL,
  note TEXT
);
PRAGMA user_version = 1;
```

Indexes: `tasks(status, priority DESC, id)` and `messages(recipient, id)`.

## How the concurrency works

- WAL lets readers run during a write; only one writer at a time. `busy_timeout=5000` makes SQLite
  wait before returning `SQLITE_BUSY`; the helper retries with backoff up to 12 times.
- Every mutating command wraps its statements in `BEGIN IMMEDIATE` (acquires the write lock at
  once, avoiding deferred-transaction upgrade failures) and commits immediately. No transaction is
  held while the agent thinks or calls tools.
- `claim` is a single `UPDATE ... WHERE id=(SELECT ...) RETURNING *` statement inside
  `BEGIN IMMEDIATE`, so two agents cannot claim the same task. Priority is `priority DESC, id`.
- Leases: claims set `lease_expires_at = now + minutes`. `heartbeat` extends it only when
  `owner` matches and `status='in_progress'`. `reap` returns expired `in_progress` tasks to
  `pending` (keeping `attempts`) and deletes expired locks.
- Ownership checks: `done`/`fail` and `heartbeat` require `owner=<agent>` and
  `status='in_progress'`; otherwise exit non-zero and report the conflict.
- Inbox cursors: `agents.last_read_message_id` stores the last message each agent consumed.
  `inbox` selects `id > cursor` where `recipient IN (agent,'*','all')` or `recipient='master'` and
  the agent is `$STORMO_MASTER_AGENT`, then updates the cursor in the same write transaction. Use
  `--peek` to read without advancing.
- Locks: `INSERT ... ON CONFLICT(name) DO UPDATE ... WHERE locks.expires_at < now OR
  locks.owner=excluded.owner`. Expired or self-owned locks are stealable/renewable; otherwise exit 6.

## Raw Python snippets (no helper required)

Set the same path logic first (export `COORD_DB` in your shell before running snippets):

```bash
python3 - <<'PY'
import os, re
base = os.environ.get("COORD_DIR", "/workspace/.coord")
scope = os.environ.get("STORMO_TEAM_ID") or os.environ.get("HERDR_PANE_ID") or "default"
path = os.environ.get("COORD_DB") or os.path.join(base, re.sub(r"[^A-Za-z0-9._-]", "_", scope) + ".db")
os.makedirs(os.path.dirname(path), exist_ok=True)
os.environ["COORD_DB"] = path
print(path)
PY
# Then: export COORD_DB=<printed path>
```

### Connect helper (paste at top of any snippet)

```python
import os, sqlite3, time

def connect():
    con = sqlite3.connect(os.environ["COORD_DB"], timeout=10, isolation_level=None)
    con.row_factory = sqlite3.Row
    con.execute("PRAGMA busy_timeout=5000")
    con.execute("PRAGMA journal_mode=WAL")
    con.execute("PRAGMA synchronous=NORMAL")
    return con

def tx(con, fn, attempts=12):
    for i in range(attempts):
        try:
            con.execute("BEGIN IMMEDIATE")
            out = fn(con)
            con.execute("COMMIT")
            return out
        except sqlite3.OperationalError as e:
            try: con.execute("ROLLBACK")
            except Exception: pass
            if ("locked" in str(e).lower() or "busy" in str(e).lower()) and i < attempts - 1:
                time.sleep(min(0.05 * (2 ** i), 1.0))
                continue
            raise
```

### Create schema (idempotent)

Materialize the helper below and run `python3 /workspace/.coord/coord.py init`, or extract the
`SCHEMA` string from the helper source and run `con.executescript(SCHEMA)`. It uses
`CREATE TABLE IF NOT EXISTS` and sets `PRAGMA user_version = 1`.

### Claim next task atomically

```python
agent = os.environ.get("STORMO_AGENT_NAME") or os.environ.get("HERDR_PANE_ID") or "agent"
def claim(con):
    con.execute(
        "INSERT INTO agents(name) VALUES(?) ON CONFLICT(name) DO UPDATE "
        "SET last_seen=strftime('%Y-%m-%dT%H:%M:%fZ','now')", (agent,))
    row = con.execute(
        "UPDATE tasks SET status='in_progress', owner=?, "
        "claimed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'), "
        "lease_expires_at=strftime('%Y-%m-%dT%H:%M:%fZ','now','+15 minutes'), "
        "attempts=attempts+1, updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') "
        "WHERE id=(SELECT id FROM tasks WHERE status='pending' ORDER BY priority DESC, id LIMIT 1) "
        "RETURNING *", (agent,)).fetchone()
    return dict(row) if row else None
con = connect()
print(tx(con, claim))  # None means nothing to claim
```

### Add task idempotently

```python
def add(con):
    cur = con.execute(
        "INSERT INTO tasks(key,title,description,priority,created_by) VALUES(?,?,?,?,?) "
        "ON CONFLICT(key) DO NOTHING", ("research-x", "Research X", "Deliverable: ...", 5, "lead"))
    return cur.rowcount  # 1 inserted, 0 duplicate
```

### Post and read messages

```python
def send(con):
    con.execute("INSERT INTO messages(sender,recipient,topic,body,ref_task_id) VALUES(?,?,?,?,?)",
                ("lead", "*", "plan", "Kickoff: claim your tasks", None))

def inbox(con, agent):
    cur = con.execute("SELECT last_read_message_id FROM agents WHERE name=?", (agent,)).fetchone()
    cursor = cur["last_read_message_id"] if cur else 0
    master = os.environ.get("STORMO_MASTER_AGENT") or ""
    msgs = con.execute(
        "SELECT * FROM messages WHERE id > ? AND (recipient IN (?, '*', 'all') "
        "OR (recipient='master' AND ? != '' AND ? = ?)) ORDER BY id",
        (cursor, agent, master, master, agent)).fetchall()
    if msgs:
        con.execute("UPDATE agents SET last_read_message_id=? WHERE name=?", (msgs[-1]["id"], agent))
    return [dict(m) for m in msgs]
```

### Register an artifact and finish a task

```python
import hashlib, json
def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

def finish(con, task_id, agent, result, artifact_paths):
    cur = con.execute(
        "UPDATE tasks SET status='done', result=?, artifacts=?, lease_expires_at=NULL, "
        "updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') "
        "WHERE id=? AND owner=? AND status='in_progress'",
        (result, json.dumps(artifact_paths), task_id, agent))
    if cur.rowcount != 1:
        raise RuntimeError("not owner or not in_progress")

def register(con, key, path, agent, title="", summary=""):
    con.execute(
        "INSERT INTO artifacts(key,kind,path,title,summary,created_by,sha256) VALUES(?,?,?,?,?,?,?) "
        "ON CONFLICT(key) DO UPDATE SET path=excluded.path, title=excluded.title, "
        "summary=excluded.summary, sha256=excluded.sha256, "
        "updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        (key, "file", os.path.abspath(path), title, summary, agent, sha256(path)))
```

### Backup and export

```bash
# Live backup while agents are working (uses SQLite backup API)
python3 - <<'PY'
import os, sqlite3, time
src = sqlite3.connect(os.environ["COORD_DB"])
dst_path = os.path.join(os.path.dirname(os.environ["COORD_DB"]), "backups",
                        time.strftime("%Y%m%dT%H%M%SZ", time.gmtime()) + ".db")
os.makedirs(os.path.dirname(dst_path), exist_ok=True)
dst = sqlite3.connect(dst_path)
with dst:
    src.backup(dst)
dst.close(); src.close()
print(dst_path)
PY

# Read-only checks
python3 - <<'PY'
import os, sqlite3
con = sqlite3.connect(os.environ["COORD_DB"])
print("integrity:", con.execute("PRAGMA integrity_check").fetchone()[0])
print("journal:", con.execute("PRAGMA journal_mode").fetchone()[0])
for r in con.execute("SELECT id,status,owner,title FROM tasks ORDER BY id"):
    print(r)
PY
```

### Export tasks/artifacts as JSON for the user

```bash
python3 - <<'PY'
import json, os, sqlite3
con = sqlite3.connect(os.environ["COORD_DB"])
con.row_factory = sqlite3.Row
out = {t: [dict(r) for r in con.execute(f"SELECT * FROM {t} ORDER BY rowid")]
       for t in ("tasks", "messages", "artifacts", "kv", "agents", "locks")}
print(json.dumps(out, indent=2, ensure_ascii=False))
PY
```

## Helper CLI reference

| Command | Purpose |
|---|---|
| `init` | Create schema if missing, register agent |
| `agent NAME [--role R]` | Register/update an agent |
| `add-task --title T [--desc D] [--key K] [--priority N]` | Add task; duplicate `key` is ignored |
| `list-tasks [--status S] [--owner A]` | List tasks (in_progress first, then priority) |
| `claim [--id N] [--minutes 15]` | Atomically claim next pending (or specific) task; exit 3 if none |
| `heartbeat [--id N] [--minutes 15]` | Update agent last_seen and renew task lease |
| `done --id N --result R [--artifact PATH ...]` | Mark owned task done |
| `fail --id N --result R [--artifact PATH ...]` | Mark owned task failed |
| `send --to T --body B [--topic T] [--key K] [--task N] [--path P]` | Post a durable message |
| `inbox [--peek]` | Read unread messages and advance cursor |
| `artifact --key K --path P [--title T] [--summary S] [--kind K] [--url U]` | Upsert artifact with SHA-256 |
| `artifacts` | List artifacts |
| `kv-set --key K --value V` / `kv-get --key K` | Shared key-value state |
| `lock --name N [--minutes 10] [--note X]` / `unlock --name N` / `locks` | Expiring resource locks; exit 6 if held |
| `reap` | Requeue expired task leases, delete expired locks |
| `status` | DB path, task counts, agents, locks, message/artifact counts |
| `events [--limit N]` | Recent tasks by update time |

Global options before the subcommand: `--db PATH`, `--agent NAME`. Environment: `COORD_DB`,
`COORD_DIR`, `COORD_AGENT`, `STORMO_TEAM_ID`, `HERDR_PANE_ID`, `STORMO_AGENT_NAME`,
`STORMO_MASTER_AGENT`.

## Helper source (`/workspace/.coord/coord.py`)

Documentation source — write this to `/workspace/.coord/coord.py` with the `write` tool when the
team wants a shared CLI. It is Python 3 stdlib only, tested with SQLite 3.40+ (`RETURNING`).

```python
#!/usr/bin/env python3
"""Shared SQLite coordination CLI for multi-agent teams (Python stdlib only).

DB path: --db or $COORD_DB, else /workspace/.coord/<STORMO_TEAM_ID|HERDR_PANE_ID|default>.db
Agent name: --agent/--by/--from or $STORMO_AGENT_NAME, else $HERDR_PANE_ID, else "agent".
Timestamps are UTC ISO-8601 strings and compare lexicographically.
"""
import argparse
import json
import os
import re
import sqlite3
import sys
import time

SCHEMA = """
CREATE TABLE IF NOT EXISTS agents (
  name TEXT PRIMARY KEY,
  role TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'active',
  current_task_id INTEGER,
  last_seen TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  last_read_message_id INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS tasks (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  key TEXT UNIQUE,
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'pending'
    CHECK (status IN ('pending','in_progress','blocked','done','failed','cancelled')),
  priority INTEGER NOT NULL DEFAULT 0,
  owner TEXT,
  result TEXT,
  artifacts TEXT NOT NULL DEFAULT '[]',
  attempts INTEGER NOT NULL DEFAULT 0,
  created_by TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  claimed_at TEXT,
  lease_expires_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_tasks_status ON tasks(status, priority DESC, id);
CREATE TABLE IF NOT EXISTS messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  key TEXT UNIQUE,
  ts TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  sender TEXT NOT NULL,
  recipient TEXT NOT NULL DEFAULT '*',
  topic TEXT,
  body TEXT NOT NULL,
  ref_task_id INTEGER,
  ref_path TEXT
);
CREATE INDEX IF NOT EXISTS idx_messages_recipient ON messages(recipient, id);
CREATE TABLE IF NOT EXISTS artifacts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  key TEXT NOT NULL UNIQUE,
  kind TEXT NOT NULL DEFAULT 'file',
  path TEXT,
  url TEXT,
  title TEXT NOT NULL DEFAULT '',
  summary TEXT NOT NULL DEFAULT '',
  created_by TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  sha256 TEXT,
  meta TEXT NOT NULL DEFAULT '{}'
);
CREATE TABLE IF NOT EXISTS kv (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_by TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TABLE IF NOT EXISTS locks (
  name TEXT PRIMARY KEY,
  owner TEXT NOT NULL,
  acquired_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  expires_at TEXT NOT NULL,
  note TEXT
);
PRAGMA user_version = 1;
"""

NOW = "strftime('%Y-%m-%dT%H:%M:%fZ','now')"
FUTURE = "strftime('%Y-%m-%dT%H:%M:%fZ','now','+{m} minutes')"


def default_db():
    if os.environ.get("COORD_DB"):
        return os.environ["COORD_DB"]
    base = os.environ.get("COORD_DIR", "/workspace/.coord")
    scope = os.environ.get("STORMO_TEAM_ID") or os.environ.get("HERDR_PANE_ID") or "default"
    safe = re.sub(r"[^A-Za-z0-9._-]", "_", scope)
    return os.path.join(base, safe + ".db")


def default_agent():
    return (os.environ.get("COORD_AGENT") or os.environ.get("STORMO_AGENT_NAME")
            or os.environ.get("HERDR_PANE_ID") or "agent")


def connect(path):
    parent = os.path.dirname(os.path.abspath(path))
    os.makedirs(parent, exist_ok=True)
    con = sqlite3.connect(path, timeout=10, isolation_level=None)
    con.row_factory = sqlite3.Row
    con.execute("PRAGMA busy_timeout=5000")
    con.execute("PRAGMA journal_mode=WAL")
    con.execute("PRAGMA synchronous=NORMAL")
    con.execute("PRAGMA foreign_keys=ON")
    return con


def with_retry(fn, attempts=12):
    for i in range(attempts):
        try:
            return fn()
        except sqlite3.OperationalError as exc:
            msg = str(exc).lower()
            if ("locked" in msg or "busy" in msg) and i < attempts - 1:
                time.sleep(min(0.05 * (2 ** i), 1.0))
                continue
            raise


def write_tx(con, fn):
    def run():
        con.execute("BEGIN IMMEDIATE")
        try:
            result = fn(con)
            con.execute("COMMIT")
            return result
        except Exception:
            try:
                con.execute("ROLLBACK")
            except Exception:
                pass
            raise
    return with_retry(run)


def emit(obj):
    print(json.dumps(obj, ensure_ascii=False, indent=2))


def rows_to_list(rows):
    return [dict(r) for r in rows]


def ensure_agent(con, name, role=""):
    """Raw upsert; callers must already be inside write_tx()."""
    con.execute(
        "INSERT INTO agents(name, role) VALUES(?, ?) "
        "ON CONFLICT(name) DO UPDATE SET last_seen=strftime('%Y-%m-%dT%H:%M:%fZ','now'), "
        "role=CASE WHEN excluded.role != '' THEN excluded.role ELSE agents.role END",
        (name, role),
    )


def cmd_init(con, args):
    def run(con):
        con.executescript(SCHEMA)
    # executescript issues its own transaction handling; run with retry directly
    with_retry(lambda: con.executescript(SCHEMA))
    write_tx(con, lambda c: ensure_agent(c, args.agent))
    emit({"ok": True, "db": con.execute("PRAGMA database_list").fetchone()["file"],
          "agent": args.agent, "schema_version": con.execute("PRAGMA user_version").fetchone()[0]})


def cmd_agent(con, args):
    write_tx(con, lambda c: ensure_agent(c, args.name, args.role or ""))
    emit(dict(con.execute("SELECT * FROM agents WHERE name=?", (args.name,)).fetchone()))


def cmd_add_task(con, args):
    def run(con):
        cur = con.execute(
            f"INSERT INTO tasks(key, title, description, priority, created_by) VALUES(?, ?, ?, ?, ?) "
            f"ON CONFLICT(key) DO NOTHING",
            (args.key, args.title, args.desc or "", args.priority, args.by),
        )
        if cur.rowcount == 0 and args.key:
            row = con.execute("SELECT * FROM tasks WHERE key=?", (args.key,)).fetchone()
            return {"duplicate": True, "task": dict(row)}
        row = con.execute("SELECT * FROM tasks WHERE id=?", (cur.lastrowid,)).fetchone()
        return {"duplicate": False, "task": dict(row)}
    emit(write_tx(con, run))


def cmd_list_tasks(con, args):
    q = "SELECT * FROM tasks WHERE 1=1"
    params = []
    if args.status:
        q += " AND status=?"
        params.append(args.status)
    if args.owner:
        q += " AND owner=?"
        params.append(args.owner)
    q += " ORDER BY CASE status WHEN 'in_progress' THEN 0 WHEN 'pending' THEN 1 ELSE 2 END, priority DESC, id"
    emit(rows_to_list(con.execute(q, params).fetchall()))


def cmd_claim(con, args):
    def run(con):
        ensure_agent(con, args.agent)
        future = FUTURE.format(m=args.minutes)
        if args.id:
            row = con.execute(
                "UPDATE tasks SET status='in_progress', owner=?, claimed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'), "
                "lease_expires_at=" + future + ", attempts=attempts+1, updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') "
                "WHERE id=? AND (status IN ('pending','blocked') OR (status='in_progress' AND lease_expires_at < strftime('%Y-%m-%dT%H:%M:%fZ','now'))) "
                "RETURNING *",
                (args.agent, args.id),
            ).fetchone()
        else:
            row = con.execute(
                "UPDATE tasks SET status='in_progress', owner=?, claimed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'), "
                "lease_expires_at=" + future + ", attempts=attempts+1, updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') "
                "WHERE id=(SELECT id FROM tasks WHERE status='pending' ORDER BY priority DESC, id LIMIT 1) "
                "RETURNING *",
                (args.agent,),
            ).fetchone()
        if not row:
            return {"ok": False, "reason": "no_claimable_task"}
        con.execute("UPDATE agents SET status='busy', current_task_id=?, "
                    "last_seen=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE name=?",
                    (row["id"], args.agent))
        return {"ok": True, "task": dict(row)}
    res = write_tx(con, run)
    emit(res)
    if not res.get("ok"):
        sys.exit(3)


def cmd_heartbeat(con, args):
    def run(con):
        future = FUTURE.format(m=args.minutes)
        con.execute("UPDATE agents SET last_seen=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE name=?", (args.agent,))
        if args.id:
            cur = con.execute(
                "UPDATE tasks SET lease_expires_at=" + future + ", updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') "
                "WHERE id=? AND owner=? AND status='in_progress'",
                (args.id, args.agent),
            )
            return {"ok": cur.rowcount == 1, "task_id": args.id, "renewed": cur.rowcount == 1}
        return {"ok": True, "agent": args.agent}
    res = write_tx(con, run)
    emit(res)
    if not res.get("ok"):
        sys.exit(4)


def cmd_finish(con, args, status):
    def run(con):
        arts = json.dumps(args.artifact or [])
        cur = con.execute(
            "UPDATE tasks SET status=?, result=?, artifacts=?, lease_expires_at=NULL, "
            "updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') "
            "WHERE id=? AND owner=? AND status='in_progress'",
            (status, args.result or "", arts, args.id, args.agent),
        )
        if cur.rowcount == 1:
            con.execute(
                "UPDATE agents SET status='active', current_task_id=NULL, "
                "last_seen=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE name=? AND current_task_id=?",
                (args.agent, args.id),
            )
            return {"ok": True, "task": dict(con.execute("SELECT * FROM tasks WHERE id=?", (args.id,)).fetchone())}
        row = con.execute("SELECT id, status, owner FROM tasks WHERE id=?", (args.id,)).fetchone()
        return {"ok": False, "reason": "not_owner_or_not_in_progress", "task": dict(row) if row else None}
    res = write_tx(con, run)
    emit(res)
    if not res.get("ok"):
        sys.exit(5)


def cmd_send(con, args):
    def run(con):
        ensure_agent(con, args.sender)
        cur = con.execute(
            "INSERT INTO messages(key, sender, recipient, topic, body, ref_task_id, ref_path) "
            "VALUES(?, ?, ?, ?, ?, ?, ?) ON CONFLICT(key) DO NOTHING",
            (args.key, args.sender, args.to, args.topic, args.body, args.task, args.path),
        )
        if cur.rowcount == 0 and args.key:
            row = con.execute("SELECT * FROM messages WHERE key=?", (args.key,)).fetchone()
            return {"duplicate": True, "message": dict(row)}
        row = con.execute("SELECT * FROM messages WHERE id=?", (cur.lastrowid,)).fetchone()
        return {"duplicate": False, "message": dict(row)}
    emit(write_tx(con, run))


def cmd_inbox(con, args):
    def run(con):
        ensure_agent(con, args.agent)
        row = con.execute("SELECT last_read_message_id FROM agents WHERE name=?", (args.agent,)).fetchone()
        cursor = row["last_read_message_id"] if row else 0
        master = os.environ.get("STORMO_MASTER_AGENT") or ""
        msgs = con.execute(
            "SELECT * FROM messages WHERE id > ? AND (recipient IN (?, '*', 'all') "
            "OR (recipient='master' AND ? != '' AND ? = ?)) ORDER BY id",
            (cursor, args.agent, master, master, args.agent),
        ).fetchall()
        if not args.peek and msgs:
            con.execute("UPDATE agents SET last_read_message_id=?, "
                        "last_seen=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE name=?",
                        (msgs[-1]["id"], args.agent))
        return {"agent": args.agent, "cursor": cursor, "count": len(msgs),
                "peek": bool(args.peek), "messages": rows_to_list(msgs)}
    emit(write_tx(con, run))


def cmd_artifact(con, args):
    sha = None
    if args.path and os.path.isfile(args.path):
        import hashlib
        h = hashlib.sha256()
        with open(args.path, "rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h.update(chunk)
        sha = h.hexdigest()
    path = os.path.abspath(args.path) if args.path else None

    def run(con):
        ensure_agent(con, args.by)
        row = con.execute(
            "INSERT INTO artifacts(key, kind, path, url, title, summary, created_by, sha256, meta) "
            "VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?) "
            "ON CONFLICT(key) DO UPDATE SET kind=excluded.kind, path=excluded.path, url=excluded.url, "
            "title=excluded.title, summary=excluded.summary, created_by=excluded.created_by, "
            "sha256=excluded.sha256, meta=excluded.meta, updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') "
            "RETURNING *",
            (args.key, args.kind, path, args.url, args.title or "", args.summary or "",
             args.by, sha, args.meta or "{}"),
        ).fetchone()
        return {"ok": True, "artifact": dict(row)}
    emit(write_tx(con, run))


def cmd_list_artifacts(con, args):
    emit(rows_to_list(con.execute("SELECT * FROM artifacts ORDER BY updated_at DESC, id DESC").fetchall()))


def cmd_kv_set(con, args):
    def run(con):
        ensure_agent(con, args.by)
        row = con.execute(
            "INSERT INTO kv(key, value, updated_by) VALUES(?, ?, ?) "
            "ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_by=excluded.updated_by, "
            "updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') RETURNING *",
            (args.key, args.value, args.by),
        ).fetchone()
        return {"ok": True, "entry": dict(row)}
    emit(write_tx(con, run))


def cmd_kv_get(con, args):
    row = con.execute("SELECT * FROM kv WHERE key=?", (args.key,)).fetchone()
    emit(dict(row) if row else {"key": args.key, "missing": True})


def cmd_lock(con, args):
    def run(con):
        ensure_agent(con, args.agent)
        future = FUTURE.format(m=args.minutes)
        cur = con.execute(
            "INSERT INTO locks(name, owner, expires_at, note) VALUES(?, ?, " + future + ", ?) "
            "ON CONFLICT(name) DO UPDATE SET owner=excluded.owner, "
            "acquired_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'), expires_at=excluded.expires_at, note=excluded.note "
            "WHERE locks.expires_at < strftime('%Y-%m-%dT%H:%M:%fZ','now') OR locks.owner=excluded.owner",
            (args.name, args.agent, args.note),
        )
        if cur.rowcount == 1:
            return {"ok": True, "lock": dict(con.execute("SELECT * FROM locks WHERE name=?", (args.name,)).fetchone())}
        return {"ok": False, "reason": "locked_by_other",
                "lock": dict(con.execute("SELECT * FROM locks WHERE name=?", (args.name,)).fetchone())}
    res = write_tx(con, run)
    emit(res)
    if not res.get("ok"):
        sys.exit(6)


def cmd_unlock(con, args):
    def run(con):
        cur = con.execute("DELETE FROM locks WHERE name=? AND owner=?", (args.name, args.agent))
        return {"ok": cur.rowcount == 1, "name": args.name, "owner": args.agent}
    emit(write_tx(con, run))


def cmd_locks(con, args):
    emit(rows_to_list(con.execute("SELECT * FROM locks ORDER BY name").fetchall()))


def cmd_reap(con, args):
    def run(con):
        tasks = con.execute(
            "UPDATE tasks SET status='pending', owner=NULL, claimed_at=NULL, lease_expires_at=NULL, "
            "updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') "
            "WHERE status='in_progress' AND lease_expires_at < strftime('%Y-%m-%dT%H:%M:%fZ','now') "
            "RETURNING id, title, owner, attempts"
        ).fetchall()
        locks = con.execute(
            "DELETE FROM locks WHERE expires_at < strftime('%Y-%m-%dT%H:%M:%fZ','now') RETURNING name, owner"
        ).fetchall()
        return {"requeued_tasks": rows_to_list(tasks), "expired_locks": rows_to_list(locks)}
    emit(write_tx(con, run))


def cmd_status(con, args):
    out = {"db": con.execute("PRAGMA database_list").fetchone()["file"], "tasks": {}, "agents": [], "locks": []}
    for r in con.execute("SELECT status, COUNT(*) AS n FROM tasks GROUP BY status"):
        out["tasks"][r["status"]] = r["n"]
    out["agents"] = rows_to_list(con.execute("SELECT * FROM agents ORDER BY name").fetchall())
    out["locks"] = rows_to_list(con.execute("SELECT * FROM locks ORDER BY name").fetchall())
    out["messages"] = con.execute("SELECT COUNT(*) AS n FROM messages").fetchone()["n"]
    out["artifacts"] = con.execute("SELECT COUNT(*) AS n FROM artifacts").fetchone()["n"]
    emit(out)


def cmd_events(con, args):
    emit(rows_to_list(con.execute(
        "SELECT * FROM tasks ORDER BY updated_at DESC, id DESC LIMIT ?", (args.limit,)
    ).fetchall()))


def build_parser():
    p = argparse.ArgumentParser(description="Shared SQLite coordination CLI")
    p.add_argument("--db", default=None, help="database path (else $COORD_DB or /workspace/.coord/<scope>.db)")
    p.add_argument("--agent", default=None, help="agent name (else $STORMO_AGENT_NAME/$HERDR_PANE_ID)")
    sub = p.add_subparsers(dest="cmd", required=True)

    s = sub.add_parser("init"); s.set_defaults(fn=cmd_init)

    s = sub.add_parser("agent"); s.add_argument("name"); s.add_argument("--role", default=""); s.set_defaults(fn=cmd_agent)

    s = sub.add_parser("add-task")
    s.add_argument("--title", required=True); s.add_argument("--desc", default="")
    s.add_argument("--key", default=None); s.add_argument("--priority", type=int, default=0)
    s.add_argument("--by", default=None); s.set_defaults(fn=cmd_add_task)

    s = sub.add_parser("list-tasks"); s.add_argument("--status"); s.add_argument("--owner"); s.set_defaults(fn=cmd_list_tasks)

    s = sub.add_parser("claim"); s.add_argument("--id", type=int); s.add_argument("--minutes", type=int, default=15)
    s.set_defaults(fn=cmd_claim)

    s = sub.add_parser("heartbeat"); s.add_argument("--id", type=int); s.add_argument("--minutes", type=int, default=15)
    s.set_defaults(fn=cmd_heartbeat)

    for name, st in (("done", "done"), ("fail", "failed")):
        s = sub.add_parser(name)
        s.add_argument("--id", type=int, required=True); s.add_argument("--result", default="")
        s.add_argument("--artifact", action="append", default=[])
        s.set_defaults(fn=lambda con, a, st=st: cmd_finish(con, a, st))

    s = sub.add_parser("send")
    s.add_argument("--to", default="*"); s.add_argument("--body", required=True)
    s.add_argument("--topic", default=None); s.add_argument("--key", default=None)
    s.add_argument("--task", type=int); s.add_argument("--path", default=None)
    s.add_argument("--from", dest="sender", default=None); s.set_defaults(fn=cmd_send)

    s = sub.add_parser("inbox"); s.add_argument("--peek", action="store_true"); s.set_defaults(fn=cmd_inbox)

    s = sub.add_parser("artifact")
    s.add_argument("--key", required=True); s.add_argument("--path"); s.add_argument("--url")
    s.add_argument("--kind", default="file"); s.add_argument("--title", default="")
    s.add_argument("--summary", default=""); s.add_argument("--meta", default="{}")
    s.add_argument("--by", default=None); s.set_defaults(fn=cmd_artifact)

    s = sub.add_parser("artifacts"); s.set_defaults(fn=cmd_list_artifacts)

    s = sub.add_parser("kv-set"); s.add_argument("--key", required=True); s.add_argument("--value", required=True)
    s.add_argument("--by", default=None); s.set_defaults(fn=cmd_kv_set)
    s = sub.add_parser("kv-get"); s.add_argument("--key", required=True); s.set_defaults(fn=cmd_kv_get)

    s = sub.add_parser("lock"); s.add_argument("--name", required=True); s.add_argument("--minutes", type=int, default=10)
    s.add_argument("--note", default=None); s.set_defaults(fn=cmd_lock)
    s = sub.add_parser("unlock"); s.add_argument("--name", required=True); s.set_defaults(fn=cmd_unlock)
    s = sub.add_parser("locks"); s.set_defaults(fn=cmd_locks)

    s = sub.add_parser("reap"); s.set_defaults(fn=cmd_reap)
    s = sub.add_parser("status"); s.set_defaults(fn=cmd_status)
    s = sub.add_parser("events"); s.add_argument("--limit", type=int, default=20); s.set_defaults(fn=cmd_events)
    return p


def main():
    args = build_parser().parse_args()
    args.agent = args.agent or default_agent()
    if getattr(args, "by", None) is None and hasattr(args, "by"):
        args.by = args.agent
    if getattr(args, "sender", None) is None and hasattr(args, "sender"):
        args.sender = args.agent
    con = connect(args.db or default_db())
    try:
        args.fn(con, args)
    finally:
        con.close()


if __name__ == "__main__":
    main()
```
