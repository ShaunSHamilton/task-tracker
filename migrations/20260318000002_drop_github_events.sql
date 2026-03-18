-- github_events is no longer needed; events are fetched on demand at report generation time.
DROP TABLE IF EXISTS github_events;

ALTER TABLE github_connections DROP COLUMN IF EXISTS last_fetched_at;
