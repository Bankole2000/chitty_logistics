-- Vehicle classes and fare rules (TASK-008; FT-065; FR-028). Money is integer kobo.
--
-- Prices are versioned: changing a price ends the current version (valid_to) and inserts a
-- new one, so a booking can keep the version it was priced with. Nothing here is deleted.
-- No vehicle classes are seeded: admins add the ones Chitty offers.

CREATE TABLE vehicle_classes (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- A stable identifier for clients, e.g. `sedan`; never changes.
    key        text NOT NULL UNIQUE CHECK (key ~ '^[a-z][a-z0-9_]*$' AND length(key) <= 50),
    name       text NOT NULL CHECK (name <> ''),
    -- The fewest passenger seats a vehicle of the class has.
    seats_min  integer NOT NULL CHECK (seats_min >= 1),
    active     boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER vehicle_classes_set_updated_at BEFORE UPDATE ON vehicle_classes
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- R-07 Fare rule: the price of rides of one vehicle class within one served city.
CREATE TABLE fare_rules (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    vehicle_class_id uuid NOT NULL REFERENCES vehicle_classes (id) ON DELETE RESTRICT,
    city_id          uuid NOT NULL REFERENCES service_cities (id) ON DELETE RESTRICT,
    created_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (vehicle_class_id, city_id)
);

CREATE TABLE fare_rule_versions (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    rule_id          uuid NOT NULL REFERENCES fare_rules (id) ON DELETE RESTRICT,
    base_fare        bigint NOT NULL CHECK (base_fare >= 0),
    per_km           bigint NOT NULL CHECK (per_km >= 0),
    per_minute       bigint NOT NULL CHECK (per_minute >= 0),
    minimum_fare     bigint NOT NULL CHECK (minimum_fare >= 0),
    cancellation_fee bigint NOT NULL CHECK (cancellation_fee >= 0),
    valid_from       timestamptz NOT NULL,
    -- Null while in force.
    valid_to         timestamptz,
    created_by       uuid REFERENCES staff (id) ON DELETE RESTRICT,
    CHECK (valid_to IS NULL OR valid_to >= valid_from)
);
CREATE UNIQUE INDEX fare_rule_versions_current ON fare_rule_versions (rule_id)
    WHERE valid_to IS NULL;
CREATE INDEX fare_rule_versions_rule_from ON fare_rule_versions (rule_id, valid_from);

-- The price of a ride of one vehicle class on one inter-state route.
CREATE TABLE route_prices (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    vehicle_class_id uuid NOT NULL REFERENCES vehicle_classes (id) ON DELETE RESTRICT,
    route_id         uuid NOT NULL REFERENCES service_routes (id) ON DELETE RESTRICT,
    created_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (vehicle_class_id, route_id)
);

CREATE TABLE route_price_versions (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    route_price_id   uuid NOT NULL REFERENCES route_prices (id) ON DELETE RESTRICT,
    price            bigint NOT NULL CHECK (price >= 0),
    valid_from       timestamptz NOT NULL,
    valid_to         timestamptz,
    created_by       uuid REFERENCES staff (id) ON DELETE RESTRICT,
    CHECK (valid_to IS NULL OR valid_to >= valid_from)
);
CREATE UNIQUE INDEX route_price_versions_current ON route_price_versions (route_price_id)
    WHERE valid_to IS NULL;
CREATE INDEX route_price_versions_price_from ON route_price_versions (route_price_id, valid_from);
