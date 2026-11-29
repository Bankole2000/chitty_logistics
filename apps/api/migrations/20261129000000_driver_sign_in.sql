-- Driver sign-in with a Nigerian phone number and a one-time SMS code (TASK-010; FT-029;
-- FR-015). Nothing secret is stored in usable form: codes as a keyed SHA-256 hash, session
-- tokens as the SHA-256 hash of 256 random bits (as for staff).

-- A driver account, created on the first successful sign-in. The phone number is verified
-- (a code sent to it was entered) and stored in E.164 form.
CREATE TABLE drivers (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    phone      text NOT NULL UNIQUE CHECK (phone ~ '^\+234[789][0-9]{9}$'),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Sign-in codes sent by SMS, keyed by phone number (not driver: the number may be new).
-- A code is used up when it signs in, when a newer code is requested for the number, or
-- after DRIVER_OTP_MAX_ATTEMPTS wrong tries; it expires after DRIVER_OTP_TTL_SECONDS.
CREATE TABLE driver_sign_in_codes (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    phone      text NOT NULL,
    code_hash  bytea NOT NULL CHECK (octet_length(code_hash) = 32),
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL,
    attempts   integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    used_at    timestamptz
);
CREATE INDEX driver_sign_in_codes_phone ON driver_sign_in_codes (phone, created_at);

-- Opaque driver sessions, separate from staff_sessions so a token of one kind never
-- authenticates the other. expires_at moves forward on every use (idle timeout).
CREATE TABLE driver_sessions (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    token_hash   bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    driver_id    uuid NOT NULL REFERENCES drivers (id) ON DELETE CASCADE,
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz NOT NULL DEFAULT now(),
    expires_at   timestamptz NOT NULL,
    revoked_at   timestamptz
);
CREATE INDEX driver_sessions_driver ON driver_sessions (driver_id);

-- The sign-in rate limits (auth::rate_limit) now count several scopes in one table:
-- staff_sign_in (existing rows), driver_code_request and driver_sign_in.
ALTER TABLE staff_sign_in_failures
    ADD COLUMN scope text NOT NULL DEFAULT 'staff_sign_in';
ALTER TABLE staff_sign_in_failures ALTER COLUMN scope DROP DEFAULT;
DROP INDEX staff_sign_in_failures_account;
DROP INDEX staff_sign_in_failures_ip;
DROP INDEX staff_sign_in_failures_created_at;
CREATE INDEX staff_sign_in_failures_scope_account ON staff_sign_in_failures (scope, account_key, created_at);
CREATE INDEX staff_sign_in_failures_scope_ip ON staff_sign_in_failures (scope, ip, created_at);
CREATE INDEX staff_sign_in_failures_scope_created_at ON staff_sign_in_failures (scope, created_at);
