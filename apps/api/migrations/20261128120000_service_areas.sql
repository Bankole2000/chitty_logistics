-- Service areas (TASK-007; FT-068; FR-028): imported official boundaries, the states and
-- cities served and the inter-state routes offered.
--
-- admin_areas is filled by `api import-boundaries` (geoBoundaries, CC BY 4.0). A city is a
-- named group of LGAs of one state; its boundary is the union of theirs. Nothing here is
-- deleted: cities and routes are deactivated.

-- Nigeria's states and the FCT (level 'state', geoBoundaries ADM1) and its LGAs (level
-- 'lga', ADM2). Rows are owned by the import; re-importing upserts by code.
CREATE TABLE admin_areas (
    code           text PRIMARY KEY CHECK (code <> ''),
    name           text NOT NULL CHECK (name <> ''),
    level          text NOT NULL CHECK (level IN ('state', 'lga')),
    -- The state an LGA lies in; null for states.
    parent_code    text REFERENCES admin_areas (code) ON DELETE RESTRICT,
    boundary       geometry(MultiPolygon, 4326) NOT NULL,
    source         text NOT NULL CHECK (source <> ''),
    source_version text NOT NULL CHECK (source_version <> ''),
    imported_at    timestamptz NOT NULL DEFAULT now(),
    CHECK ((level = 'state') = (parent_code IS NULL))
);
CREATE INDEX admin_areas_parent ON admin_areas (parent_code);
CREATE INDEX admin_areas_level_name ON admin_areas (level, name);
CREATE INDEX admin_areas_boundary ON admin_areas USING gist (boundary);

-- Whether Chitty operates in a state. A state without a row is not served.
CREATE TABLE service_states (
    state_code text PRIMARY KEY REFERENCES admin_areas (code) ON DELETE RESTRICT,
    served     boolean NOT NULL DEFAULT false,
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER service_states_set_updated_at BEFORE UPDATE ON service_states
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- R-18 Service area: a city, served while it is active and its state is served.
CREATE TABLE service_cities (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name       text NOT NULL CHECK (name <> ''),
    state_code text NOT NULL REFERENCES admin_areas (code) ON DELETE RESTRICT,
    active     boolean NOT NULL DEFAULT true,
    -- The union of the city's LGAs, kept current by the api and by re-imports.
    boundary   geometry(MultiPolygon, 4326) NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
-- Active cities of a state have distinct names, regardless of case.
CREATE UNIQUE INDEX service_cities_active_name ON service_cities (state_code, lower(name))
    WHERE active;
CREATE INDEX service_cities_boundary ON service_cities USING gist (boundary) WHERE active;
CREATE TRIGGER service_cities_set_updated_at BEFORE UPDATE ON service_cities
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- The LGAs of each city. city_active mirrors the city's `active`, so the database itself
-- guarantees that an LGA is in at most one active city.
CREATE TABLE service_city_lgas (
    city_id     uuid NOT NULL REFERENCES service_cities (id) ON DELETE CASCADE,
    lga_code    text NOT NULL REFERENCES admin_areas (code) ON DELETE RESTRICT,
    city_active boolean NOT NULL,
    PRIMARY KEY (city_id, lga_code)
);
CREATE UNIQUE INDEX service_city_lgas_one_active_city ON service_city_lgas (lga_code)
    WHERE city_active;

-- An inter-state route offered from one state to another; the reverse is a separate route.
CREATE TABLE service_routes (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    from_state text NOT NULL REFERENCES admin_areas (code) ON DELETE RESTRICT,
    to_state   text NOT NULL REFERENCES admin_areas (code) ON DELETE RESTRICT,
    active     boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (from_state <> to_state),
    UNIQUE (from_state, to_state)
);
CREATE TRIGGER service_routes_set_updated_at BEFORE UPDATE ON service_routes
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
