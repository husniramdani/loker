-- Languages a job requires (derived::Derived::languages as JSON), derived
-- with seniority, visa and experience; NULL when the posting says nothing.
-- The derived stamp changes with this rule, so every row is derived again
-- when the store opens.
ALTER TABLE canonical_jobs ADD COLUMN languages TEXT;
