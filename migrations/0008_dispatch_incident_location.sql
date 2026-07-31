-- migrations/0008_dispatch_incident_location.sql
-- Where the stranded vehicle is, captured at dispatch creation. Plain lat/lon for now; the
-- PostGIS `geography(Point, 4326)` upgrade lands with the geo infra session. See §5.5.

ALTER TABLE dispatch ADD COLUMN IF NOT EXISTS incident_lat double precision;
ALTER TABLE dispatch ADD COLUMN IF NOT EXISTS incident_lon double precision;
