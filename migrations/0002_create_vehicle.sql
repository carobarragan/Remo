-- migrations/0002_create_vehicle.sql
-- Vehicle table + wire `service` to reference it. required_tow_types/capabilities_needed are
-- NOT columns: they are derived (see src/models/vehicle_models.rs). See docs/DOMINIO.md §2.

CREATE TABLE IF NOT EXISTS vehicle (
    id            uuid        PRIMARY KEY,
    plate         text        NOT NULL UNIQUE,
    class         text        NOT NULL,
    fuel          text        NOT NULL,
    drivetrain    text        NOT NULL,
    transmission  text        NOT NULL,
    low_clearance boolean     NOT NULL,
    dttm_created  timestamptz NOT NULL DEFAULT now(),
    dttm_updated  timestamptz NOT NULL DEFAULT now()
);

-- Existing service rows are disposable dev data; clear them before adding the NOT NULL FK.
TRUNCATE service;

ALTER TABLE service DROP COLUMN plate;
ALTER TABLE service ADD COLUMN vehicle_id uuid NOT NULL REFERENCES vehicle (id);
CREATE INDEX IF NOT EXISTS idx_service_vehicle_id ON service (vehicle_id);
