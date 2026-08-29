-- Add available toggle for tow units (operator can go offline without changing status)
ALTER TABLE tow_unit ADD COLUMN IF NOT EXISTS available BOOLEAN NOT NULL DEFAULT true;
