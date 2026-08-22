-- migrations/0012_create_user_vehicle.sql
-- Simple vehicle record for driver self-registration (driver app redesign).
-- Distinct from the existing `vehicle` + `vehicle_owner` tables used by dispatch;
-- this captures the driver's own vehicle info without requiring plate validation.

CREATE TABLE IF NOT EXISTS user_vehicle (
    id            uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id       uuid        NOT NULL REFERENCES app_user(id),
    plate         text        NOT NULL,
    vehicle_class text        NOT NULL,
    fuel          text        NOT NULL DEFAULT 'nafta',
    transmission  text        NOT NULL DEFAULT 'manual',
    is_default    boolean     NOT NULL DEFAULT true,
    dttm_created  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_user_vehicle_user_id ON user_vehicle (user_id);
