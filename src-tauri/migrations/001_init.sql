-- Blink Assist history, schema 1 (SPEC.md section 6). Everything stays on this PC.

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL            -- JSON scalar, validated in Rust on read and write
);

-- One row per reminder outcome.
CREATE TABLE breaks (
  id          INTEGER PRIMARY KEY,
  due_at      INTEGER NOT NULL,  -- unix ms when it came due
  shown_at    INTEGER,           -- null if it was never shown
  ended_at    INTEGER NOT NULL,
  outcome     TEXT NOT NULL CHECK (outcome IN ('taken','snoozed','skipped','missed')),
  held_ms     INTEGER NOT NULL DEFAULT 0 CHECK (held_ms >= 0),
  paused_ms   INTEGER NOT NULL DEFAULT 0 CHECK (paused_ms >= 0)
);
CREATE INDEX breaks_due_at ON breaks(due_at);

-- Stretches of active screen time.
CREATE TABLE active_spans (
  id        INTEGER PRIMARY KEY,
  start_at  INTEGER NOT NULL,
  end_at    INTEGER NOT NULL CHECK (end_at >= start_at)
);
CREATE INDEX active_spans_start ON active_spans(start_at);
