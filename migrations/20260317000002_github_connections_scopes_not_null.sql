-- Make scopes non-nullable with an empty-array default.
-- Any existing NULL values (none expected in dev) become '{}'.
UPDATE github_connections SET scopes = '{}' WHERE scopes IS NULL;
ALTER TABLE github_connections
    ALTER COLUMN scopes SET NOT NULL,
    ALTER COLUMN scopes SET DEFAULT '{}';
