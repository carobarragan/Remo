-- migrations/0003_rename_service_to_dispatch.sql
-- The `service` entity was renamed to `dispatch` for naming clarity (the entity no longer
-- collides with the service layer). Append-only rename of the table and its index.

ALTER TABLE service RENAME TO dispatch;
ALTER INDEX idx_service_vehicle_id RENAME TO idx_dispatch_vehicle_id;
