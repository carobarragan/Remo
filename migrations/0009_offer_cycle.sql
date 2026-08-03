-- Add operator_user_id to tow_unit (links unit to its operator)
ALTER TABLE tow_unit ADD COLUMN operator_user_id UUID REFERENCES app_user(id);

-- Offer table: one row per offer sent to an operator
CREATE TABLE offer (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    dispatch_id  UUID NOT NULL REFERENCES dispatch(id),
    unit_id      UUID NOT NULL REFERENCES tow_unit(id),
    offered_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at   TIMESTAMPTZ NOT NULL,
    outcome      TEXT NOT NULL DEFAULT 'pending',
    responded_at TIMESTAMPTZ,
    UNIQUE(dispatch_id, unit_id)
);

-- Offer cycle: tracks retry state per dispatch
CREATE TABLE offer_cycle (
    dispatch_id UUID PRIMARY KEY REFERENCES dispatch(id),
    attempt     INT NOT NULL DEFAULT 1,
    candidates  UUID[] NOT NULL DEFAULT '{}',
    position    INT NOT NULL DEFAULT 0,
    started_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
