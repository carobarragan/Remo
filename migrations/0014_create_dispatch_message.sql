-- Persistent chat messages between driver and tow operator during a dispatch.
-- Append-only log: messages are never updated or deleted.
CREATE TABLE dispatch_message (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    dispatch_id   UUID NOT NULL REFERENCES dispatch(id) ON DELETE CASCADE,
    sender_id     UUID NOT NULL REFERENCES app_user(id),
    sender_role   TEXT NOT NULL,
    body          TEXT,
    photo_data    JSONB,
    dttm_created  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_dispatch_message_dispatch_id ON dispatch_message(dispatch_id);
