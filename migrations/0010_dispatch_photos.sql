-- Add photos JSONB column to dispatch for storing intake photos.
-- MVP: stores base64 directly. Production: migrate to S3/R2 URLs.
ALTER TABLE dispatch ADD COLUMN IF NOT EXISTS photos jsonb DEFAULT '[]'::jsonb;
