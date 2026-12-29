-- RAVEL schema v2 (PHASE-02): persist the normalised entry-point RVA per
-- image (PLAN App. F.2 binary_image). NULL = format provides no entry
-- (e.g. raw firmware, object files) or entry is unknown.

ALTER TABLE binary_image ADD COLUMN entry_rva INTEGER;
