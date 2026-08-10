-- Add assigned_unit_id to dispatch (set when an operator accepts an offer).
ALTER TABLE dispatch ADD COLUMN IF NOT EXISTS assigned_unit_id UUID REFERENCES tow_unit(id);
