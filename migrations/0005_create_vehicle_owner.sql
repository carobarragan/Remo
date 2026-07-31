-- migrations/0005_create_vehicle_owner.sql
-- Links a driver to the vehicles they own, so the `driver` access scope can filter dispatches
-- to only their vehicles (§7.1, sub-project 2b).

CREATE TABLE IF NOT EXISTS vehicle_owner (
    id           uuid        PRIMARY KEY,
    user_id      uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    vehicle_id   uuid        NOT NULL REFERENCES vehicle (id) ON DELETE CASCADE,
    dttm_created timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, vehicle_id)
);

CREATE INDEX IF NOT EXISTS idx_vehicle_owner_vehicle_id ON vehicle_owner (vehicle_id);
