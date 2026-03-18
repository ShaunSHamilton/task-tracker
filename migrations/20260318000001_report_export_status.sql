-- Add status tracking and make storage_key nullable (set only on completion)
ALTER TABLE report_exports
    ALTER COLUMN storage_key DROP NOT NULL,
    ADD COLUMN status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'completed', 'failed')),
    ADD COLUMN error_message TEXT;
