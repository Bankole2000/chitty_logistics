-- Audit log search (TASK-009; FT-067, FR-023): GET /audit-entries filters by actor, record
-- and time, newest first, paginated by (created_at, id). Each filter gets an index ending in
-- (created_at, id), so the database reads one page straight off the index (scanning it
-- backwards) instead of sorting every match.
--
-- The three indexes of 20261127000000_staff_rbac.sql end in created_at alone; the new ones
-- cover the same lookups and more, so they replace them (no data changes).

CREATE INDEX audit_entries_staff_page ON audit_entries (staff_id, created_at, id);
CREATE INDEX audit_entries_record_page ON audit_entries (record_type, record_id, created_at, id);
CREATE INDEX audit_entries_record_type_page ON audit_entries (record_type, created_at, id);
CREATE INDEX audit_entries_page ON audit_entries (created_at, id);

DROP INDEX audit_entries_staff;
DROP INDEX audit_entries_record;
DROP INDEX audit_entries_created_at;
