-- The D1 database behind /api/usage and /api/stats (bound as USAGE_DB).
-- Create it once: wrangler d1 execute opendj-usage --remote --file=usage-schema.sql
CREATE TABLE IF NOT EXISTS reports (
  id INTEGER PRIMARY KEY,
  week TEXT NOT NULL,
  version TEXT NOT NULL,
  channel TEXT NOT NULL,
  os TEXT NOT NULL,
  arch TEXT NOT NULL,
  install_age TEXT NOT NULL,
  minutes_played TEXT NOT NULL,
  long_sets INTEGER NOT NULL,
  buffer INTEGER,
  sample_rate INTEGER,
  graphics TEXT,
  dropouts TEXT NOT NULL,
  crashes TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS reports_week ON reports (week);
CREATE TABLE IF NOT EXISTS report_items (
  report INTEGER NOT NULL REFERENCES reports (id),
  week TEXT NOT NULL,
  kind TEXT NOT NULL,
  name TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS report_items_week ON report_items (week, kind);
