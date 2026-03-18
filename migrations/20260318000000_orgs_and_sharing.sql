-- Org invite tokens
CREATE TABLE org_invites (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    org_id      UUID NOT NULL REFERENCES organisations(id) ON DELETE CASCADE,
    email       TEXT NOT NULL,
    token       TEXT UNIQUE NOT NULL,
    invited_by  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at  TIMESTAMPTZ NOT NULL,
    accepted_at TIMESTAMPTZ
);

CREATE INDEX idx_org_invites_token ON org_invites(token);

-- Report visibility: which orgs can see a report (many-to-many)
CREATE TABLE report_org_visibility (
    report_id   UUID NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
    org_id      UUID NOT NULL REFERENCES organisations(id) ON DELETE CASCADE,
    PRIMARY KEY (report_id, org_id)
);

CREATE INDEX idx_report_org_visibility_org ON report_org_visibility(org_id);
