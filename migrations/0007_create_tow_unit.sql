-- migrations/0007_create_tow_unit.sql
-- Fleet units available for dispatch matching (§5.1). Location is stored as plain lat/lon for
-- now; the PostGIS `geography` upgrade and Redis hot positions land in the geo infra session.

CREATE TABLE IF NOT EXISTS tow_unit (
    id           uuid             PRIMARY KEY,
    plate        text             NOT NULL,
    tow_type     text             NOT NULL,
    capabilities text[]           NOT NULL DEFAULT '{}',
    lat          double precision NOT NULL,
    lon          double precision NOT NULL,
    status       text             NOT NULL DEFAULT 'available',
    dttm_created timestamptz      NOT NULL DEFAULT now(),
    dttm_updated timestamptz      NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_tow_unit_status ON tow_unit (status);
