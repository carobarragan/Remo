-- migrations/0001_create_service.sql
-- First table: `service`, one row per dispatch job (tow/assistance).
-- Status is stored as canonical text (see src/enums/service_status_enum.rs). Actor columns
-- and the geospatial fields land in later migrations, alongside §7.1 and §5.5.

CREATE TABLE IF NOT EXISTS service (
    id            uuid        PRIMARY KEY,
    plate         text        NOT NULL,
    status        text        NOT NULL,
    dttm_created  timestamptz NOT NULL DEFAULT now(),
    dttm_updated  timestamptz NOT NULL DEFAULT now()
);

-- Plate is the operational lookup key (§6.2 explains why it is not the primary key).
CREATE INDEX IF NOT EXISTS idx_service_plate ON service (plate);
