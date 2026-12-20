-- Finding a job by posting URL (`get` with a URL) compares it with each job's
-- canonical URL, its apply URL and every listing's source URL; without these
-- two indexes the last two read every row.
CREATE INDEX IF NOT EXISTS source_jobs_url ON source_jobs (source_url);
CREATE INDEX IF NOT EXISTS canonical_jobs_apply_url ON canonical_jobs (json_extract(job, '$.applyUrl'));
