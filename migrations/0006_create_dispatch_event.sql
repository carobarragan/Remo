-- migrations/0006_create_dispatch_event.sql
-- Append-only event log of dispatch state transitions (the outbox record half). Each row is one
-- transition, with the actor who performed it. See docs/DOMINIO.md §5-6.

CREATE TABLE IF NOT EXISTS dispatch_event (
    id           uuid        PRIMARY KEY,
    dispatch_id  uuid        NOT NULL REFERENCES dispatch (id) ON DELETE CASCADE,
    from_status  text        NOT NULL,
    to_status    text        NOT NULL,
    actor_id     uuid        NOT NULL REFERENCES app_user (id),
    actor_role   text        NOT NULL,
    dttm_created timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_dispatch_event_dispatch_id ON dispatch_event (dispatch_id);
