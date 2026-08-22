-- migrations/0013_add_delivery_code.sql
-- 4-digit code the driver gives the tow operator before loading.

ALTER TABLE dispatch ADD COLUMN IF NOT EXISTS delivery_code VARCHAR(4);
