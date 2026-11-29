// Generated from packages/api-contract/openapi.json by scripts/generate.mjs
// (openapi-typescript). Do not edit by hand: run `pnpm --filter @chitty/api-client-ts generate`.
/* eslint-disable */

export interface paths {
    "/admin-areas": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List the imported states and local government areas
         * @description The official boundaries imported with `api import-boundaries` (geoBoundaries, CC BY 4.0: credit it wherever boundaries are shown). `state=<code>` lists that state's LGAs. `geometry=true` adds each boundary as GeoJSON, which is large for LGAs. Needs `service_area.edit` or `fare_rule.edit`.
         */
        get: operations["admin_areas_list"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/audit-entries": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Search the audit log by staff member, record and date
         * @description Audit entries newest first (by time, then id), optionally filtered by the staff member who made the change (`actor_id`), the kind of record (`record_type`), one record (`record_type` with `record_id`) and a time range (`from` and `to`, both inclusive, ISO 8601 date-times with a time zone). Filters combine. Paginated with `limit` (default 50, at most `AUDIT_PAGE_MAX`, default 200) and `cursor` (the previous page's `next_cursor`); across pages every entry appears once. Entries cannot be changed or deleted. Needs `audit.view`.
         */
        get: operations["audit_entries_list"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/driver/sign-in": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Sign a driver in with their phone number and code
         * @description Checks the code sent by `POST /driver/sign-in/code` and returns a driver session token, once. Send it as `Authorization: Bearer <token>` to driver endpoints; it is refused after `DRIVER_SESSION_IDLE_TIMEOUT_MINUTES` without use (default 43200, 30 days). The first sign-in with a number creates the driver; later ones reach the same driver. Each code works once and stops working after `DRIVER_OTP_MAX_ATTEMPTS` wrong tries (default 5); wrong codes are also limited per number and per IP address. Needs no authentication.
         */
        post: operations["driver_sign_in"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/driver/sign-in/code": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Send a sign-in code to a driver's phone
         * @description Sends a 6-digit code by SMS to a Nigerian mobile number (normalised to E.164, `+234…`). The answer is the same whether or not a driver has this number; the driver is created when they first sign in. The code expires after `DRIVER_OTP_TTL_SECONDS` (default 300) and replaces any earlier code for the number. Requests are limited per number (`DRIVER_OTP_REQUESTS_PER_PHONE`) and per IP address (`DRIVER_SIGNIN_MAX_PER_IP`) within `DRIVER_SIGNIN_WINDOW_MINUTES`. Needs no authentication.
         */
        post: operations["driver_sign_in_code"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/driver/sign-out": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * End the current driver session
         * @description Revokes the driver session whose token the request carries; the token is refused from then on. Other sessions of the same driver are not affected. A staff token is refused.
         */
        post: operations["driver_sign_out"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/fare-rules": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List the fare rules in force
         * @description The version in force of every rule, by class and city; past versions are at `GET /fare-rules/{id}/history`. Needs `fare_rule.edit` or `report.view`.
         */
        get: operations["fare_rules_list"];
        put?: never;
        /**
         * Price a vehicle class in a served city
         * @description Creates the rule and its first version, in force at once. The class must be active and the city served now. One rule per class and city: a pair that has one is refused with 409 `fare_rule_exists` (`details.fare_rule_id`); change that rule instead. Needs `fare_rule.edit`.
         */
        post: operations["fare_rule_create"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/fare-rules/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        /**
         * Change a fare rule's prices
         * @description Ends the version in force and starts a new one at the same instant with the amounts given (the others unchanged). Bookings already priced keep the version they recorded. Changing nothing creates no version and writes no audit entry. Needs `fare_rule.edit`.
         */
        patch: operations["fare_rule_edit"];
        trace?: never;
    };
    "/fare-rules/{id}/history": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List every version of a fare rule
         * @description Newest first: the first is in force (`valid_to` null), the others are past versions with the time each was in force. Needs `fare_rule.edit` or `report.view`.
         */
        get: operations["fare_rule_history"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/health": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Check the api and its database
         * @description Returns 200 when the api and its database answer, and 503 when the database does not. Needs no authentication.
         */
        get: operations["health"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/route-prices": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List the inter-state route prices in force
         * @description The version in force of every route price; past versions are at `GET /route-prices/{id}/history`. Needs `fare_rule.edit` or `report.view`.
         */
        get: operations["route_prices_list"];
        put?: never;
        /**
         * Price a vehicle class on an inter-state route
         * @description Creates the route price and its first version, in force at once. The class must be active and the route offered now. One price per class and route: a pair that has one is refused with 409 `route_price_exists` (`details.route_price_id`). Needs `fare_rule.edit`.
         */
        post: operations["route_price_create"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/route-prices/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        /**
         * Change an inter-state route price
         * @description Ends the version in force and starts a new one at the same instant. Bookings already priced keep the version they recorded. Setting the price it already has creates no version and writes no audit entry. Needs `fare_rule.edit`.
         */
        patch: operations["route_price_edit"];
        trace?: never;
    };
    "/route-prices/{id}/history": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List every version of an inter-state route price
         * @description Newest first: the first is in force (`valid_to` null), the others are past versions. Needs `fare_rule.edit` or `report.view`.
         */
        get: operations["route_price_history"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/service-areas/cities": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List cities with their local government areas
         * @description Every city, deactivated ones included. `geometry=true` adds each city's boundary (the union of its LGAs). Needs `service_area.edit` or `fare_rule.edit`.
         */
        get: operations["service_area_cities_list"];
        put?: never;
        /**
         * Create a city from local government areas
         * @description A city is a named group of LGAs of one state; its boundary is the union of theirs. Every LGA must be in the city's state (422) and in no other active city (409 `lga_in_other_city`, naming the city in `details.lgas`). It is served once its state is. Needs `service_area.edit`.
         */
        post: operations["service_area_city_create"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/service-areas/cities/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        /**
         * Rename a city, change its local government areas, or deactivate it
         * @description Changes only the fields given. Changing the LGAs recomputes the boundary. Deactivating frees its LGAs for other cities; reactivating checks again that none is in another active city. Changing nothing writes no audit entry. Needs `service_area.edit`.
         */
        patch: operations["service_area_city_edit"];
        trace?: never;
    };
    "/service-areas/routes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List inter-state routes
         * @description Every route, deactivated ones included; `offered` says whether it can be booked now. Needs `service_area.edit` or `fare_rule.edit`.
         */
        get: operations["service_area_routes_list"];
        put?: never;
        /**
         * Offer an inter-state route
         * @description One route per ordered pair of served states: the reverse direction is a separate route. A pair that already has a route, active or not, is refused with 409 `route_exists` (`details.route_id`); reactivate it instead. Needs `service_area.edit`.
         */
        post: operations["service_area_route_create"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/service-areas/routes/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        /**
         * Deactivate or reactivate an inter-state route
         * @description Reactivating needs both states served. Setting the value it already has changes nothing and writes no audit entry. Needs `service_area.edit`.
         */
        patch: operations["service_area_route_edit"];
        trace?: never;
    };
    "/service-areas/states/{code}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        /**
         * Mark a state served or not served
         * @description Cities are served only while their state is, and routes only while both their states are; unserving a state keeps its cities and routes, which are offered again once it is served. Setting the value it already has changes nothing and writes no audit entry. Needs `service_area.edit`.
         */
        patch: operations["service_area_state_edit"];
        trace?: never;
    };
    "/staff": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List staff accounts with their roles and status
         * @description Every staff account, archived ones included, ordered by name. Not paginated: a staff list stays in the tens. Needs `staff.view`.
         */
        get: operations["staff_list"];
        put?: never;
        /**
         * Invite a staff member with a role
         * @description Creates an `invited` account with the role and a single-use invitation valid for `STAFF_INVITE_TTL_HOURS` (default 168, 7 days), delivered by the configured sender. The response never contains the invitation token. The invited person accepts with `POST /staff/enrolment` (the token and a new password) and `POST /staff/sign-in/verify` (the first code), which makes the account `active`. Where no email provider is configured (every environment but development, for now) nothing is created and the answer is 503 `invitation_delivery_unavailable`. Needs `staff.create`.
         */
        post: operations["staff_create"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/staff/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * One staff account with its roles and status
         * @description Needs `staff.view`.
         */
        get: operations["staff_get"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        /**
         * Change a staff member's role
         * @description Replaces the account's roles with `role`. Takes effect on the person's next request (permissions are read per request); their sessions stay open. Setting the role they already have changes nothing and writes no audit entry. Refused with `last_admin` when it would leave no active staff member able to manage roles (`staff.edit_role`). Needs `staff.edit_role`.
         */
        patch: operations["staff_edit_role"];
        trace?: never;
    };
    "/staff/{id}/archive": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Archive a staff member who has left
         * @description Revokes every session of the person at once and ends any unused invitation; they cannot sign in or enrol until restored. Their past audit entries stay. Staff cannot archive themselves (`cannot_archive_self`), and the last active staff member able to manage roles cannot be archived (`last_admin`). Needs `staff.archive`.
         */
        post: operations["staff_archive"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/staff/{id}/invitation": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Send a new invitation to an invited staff member
         * @description For an `invited` account whose invitation expired or was lost: sends a new one, valid for `STAFF_INVITE_TTL_HOURS`; earlier invitations stop working. The response never contains the token. Needs `staff.create`.
         */
        post: operations["staff_reissue_invitation"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/staff/{id}/restore": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Restore an archived staff member
         * @description A person who had finished enrolment becomes `active` again and signs in with their existing password and authenticator; sessions revoked by archiving stay revoked. A person who had not finished enrolment becomes `invited` and needs a new invitation (`POST /staff/{id}/invitation`). Needs `staff.restore`.
         */
        post: operations["staff_restore"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/staff/enrolment": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Set a password and get a new authenticator secret
         * @description With the one-time enrolment token from `api create-admin` or a staff invitation (`POST /staff`), sets the staff member's password and returns a new TOTP secret and otpauth URI (shown once) with a challenge. Complete enrolment with `POST /staff/sign-in/verify` and the first code. The token stays usable until enrolment completes or it expires; using it again replaces the secret. Needs no authentication.
         */
        post: operations["staff_enrolment"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/staff/me": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** The signed-in staff member, their roles and permissions */
        get: operations["staff_me"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/staff/sign-in": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * First step of staff sign-in: email and password
         * @description Returns a short-lived challenge to complete with a code at `POST /staff/sign-in/verify`. A wrong email and a wrong password give the same `invalid_credentials` error. Failed attempts are limited per account and per IP address (`STAFF_SIGNIN_MAX_ATTEMPTS` per `STAFF_SIGNIN_WINDOW_MINUTES`). Needs no authentication.
         */
        post: operations["staff_sign_in"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/staff/sign-in/verify": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * Second step of staff sign-in: the authenticator code
         * @description Completes a challenge (from sign-in or enrolment) with the current 6-digit TOTP code and returns a session token, once. Send it as `Authorization: Bearer <token>`. Each code is accepted once; each challenge completes once. Wrong codes count towards the sign-in limit. Needs no authentication.
         */
        post: operations["staff_sign_in_verify"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/staff/sign-out": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /**
         * End the current staff session
         * @description Revokes the session whose token the request carries; the token is refused from then on. Other sessions of the same staff member are not affected.
         */
        post: operations["staff_sign_out"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/vehicle-classes": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * List vehicle classes
         * @description Every class, deactivated ones included. Needs `fare_rule.edit` or `report.view`.
         */
        get: operations["vehicle_classes_list"];
        put?: never;
        /**
         * Add a vehicle class
         * @description The key is a stable identifier clients use and never changes; 409 `vehicle_class_key_taken` if another class has it. Needs `fare_rule.edit`.
         */
        post: operations["vehicle_class_create"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/vehicle-classes/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        /**
         * Rename a vehicle class, change its seat minimum, or deactivate it
         * @description Changes only the fields given; the key never changes. A deactivated class keeps its prices, but no new ones can be set for it. Changing nothing writes no audit entry. Needs `fare_rule.edit`.
         */
        patch: operations["vehicle_class_edit"];
        trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        /** @description An imported state or local government area. */
        AdminArea: {
            /**
             * @description ISO 3166-2 code for states (e.g. `NG-LA`); the geoBoundaries shape id for LGAs.
             * @example NG-LA
             */
            code: string;
            /**
             * @description The boundary as a GeoJSON MultiPolygon (SRID 4326), only with `geometry=true`.
             *     Credit geoBoundaries (CC BY 4.0) wherever it is shown.
             */
            geometry?: Record<string, never> | null;
            /**
             * @description `state` or `lga`.
             * @example state
             */
            level: string;
            /** @example Lagos */
            name: string;
            /** @description The state of an LGA; null for states. */
            parent_code?: string | null;
            /** @description Whether a state is served; null for LGAs. */
            served?: boolean | null;
        };
        AdminAreaList: {
            /** @description States first, then LGAs, each by name. */
            areas: components["schemas"]["AdminArea"][];
        };
        /** @description The staff member who made a change. */
        AuditActor: {
            /** @example ada@example.com */
            email: string;
            /** Format: uuid */
            id: string;
            /** @example Ada Obi */
            name: string;
        };
        /** @description A page of audit entries. */
        AuditEntryPage: {
            /** @description Matching entries, newest first. */
            entries: components["schemas"]["AuditLogEntry"][];
            /** @description Pass as `cursor` for the next page; null on the last page. */
            next_cursor: string | null;
        };
        /** @description One audit entry: who changed which record, how, when and why. */
        AuditLogEntry: {
            /**
             * @description What was done, e.g. `staff.archive`.
             * @example staff.archive
             */
            action: string;
            actor: components["schemas"]["AuditActor"] | null;
            /** @description The recorded state after the change; null when the record was removed. */
            after: Record<string, never> | null;
            /** @description The recorded state before the change; null when the record was created. */
            before: Record<string, never> | null;
            /**
             * Format: date-time
             * @description When the change was made.
             */
            created_at: string;
            /** Format: uuid */
            id: string;
            /** @description Why, as given by the staff member; null when none was given. */
            reason: string | null;
            record: components["schemas"]["AuditRecord"];
            /** @description The `x-request-id` of the request that made the change, linking it to the logs. */
            request_id: string | null;
        };
        /** @description The record a change was made to. */
        AuditRecord: {
            /** @description The record's id within its kind. */
            id: string;
            /**
             * @description The kind of record, e.g. `staff`, `driver`, `fare_rule`.
             * @example staff
             */
            type: string;
        };
        ChallengeResponse: {
            /** @description Sent back with the code to `POST /staff/sign-in/verify`. */
            challenge: string;
            /** Format: date-time */
            expires_at: string;
        };
        /** @description A city: a named group of LGAs of one state. */
        City: {
            /** @description False once deactivated. */
            active: boolean;
            /**
             * @description The union of its LGAs as a GeoJSON MultiPolygon (SRID 4326), only with
             *     `geometry=true`.
             */
            boundary?: Record<string, never> | null;
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            /** @description Its LGAs' codes, sorted. */
            lga_codes: string[];
            /** @example Lagos */
            name: string;
            /** @description Whether it is served now: active and in a served state. */
            served: boolean;
            /** @example NG-LA */
            state_code: string;
            /** Format: date-time */
            updated_at: string;
        };
        CityList: {
            /** @description Every city, deactivated ones included, by state and name. */
            cities: components["schemas"]["City"][];
        };
        CodeRequest: {
            /**
             * @description A Nigerian mobile number, as typed: `0803 123 4567`, `+234 803 123 4567`, …
             * @example 0803 123 4567
             */
            phone: string;
        };
        CodeSent: {
            /**
             * Format: date-time
             * @description When the code stops working.
             */
            expires_at: string;
            /**
             * @description The number the code was sent to, in E.164 form.
             * @example +2348031234567
             */
            phone: string;
        };
        CreateCityRequest: {
            /** @description LGA codes, all in `state_code` and in no other active city. */
            lga_codes: string[];
            /** @example Lagos */
            name: string;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
            /** @example NG-LA */
            state_code: string;
        };
        CreateFareRuleRequest: {
            /**
             * Format: int64
             * @description Kobo, at least 0.
             * @example 50000
             */
            base_fare: number;
            /**
             * Format: int64
             * @example 50000
             */
            cancellation_fee: number;
            /**
             * Format: uuid
             * @description A city served now (active, in a served state).
             */
            city_id: string;
            /**
             * Format: int64
             * @example 150000
             */
            minimum_fare: number;
            /**
             * Format: int64
             * @example 15000
             */
            per_km: number;
            /**
             * Format: int64
             * @example 2000
             */
            per_minute: number;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
            /**
             * Format: uuid
             * @description An active vehicle class.
             */
            vehicle_class_id: string;
        };
        CreateRoutePriceRequest: {
            /**
             * Format: int64
             * @description Kobo, at least 0.
             * @example 2500000
             */
            price: number;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
            /**
             * Format: uuid
             * @description A route offered now (active, with both states served).
             */
            route_id: string;
            /**
             * Format: uuid
             * @description An active vehicle class.
             */
            vehicle_class_id: string;
        };
        CreateRouteRequest: {
            /**
             * @description Both states must be served.
             * @example NG-LA
             */
            from_state: string;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
            /** @example NG-OY */
            to_state: string;
        };
        CreateStaffRequest: {
            /** @example agent@example.com */
            email: string;
            /** @example Ada Obi */
            name: string;
            /** @description Why, recorded in the audit entry. Optional. */
            reason?: string | null;
            /**
             * @description Role key, e.g. `operations`, `admin`, `finance`, `hr`.
             * @example operations
             */
            role: string;
        };
        CreateVehicleClassRequest: {
            /**
             * @description At most 50 lowercase letters, digits and `_`, starting with a letter; unique.
             * @example sedan
             */
            key: string;
            /** @example Sedan */
            name: string;
            /**
             * @description Why, recorded in the audit entry. Required, at most 1000 characters.
             * @example Launching sedans
             */
            reason: string;
            /**
             * Format: int32
             * @example 4
             */
            seats_min: number;
        };
        /** @description A driver account. */
        Driver: {
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            /**
             * @description The verified phone number, E.164.
             * @example +2348031234567
             */
            phone: string;
        };
        DriverSessionResponse: {
            driver: components["schemas"]["Driver"];
            /**
             * Format: date-time
             * @description When the session ends if unused; each use moves it forward.
             */
            expires_at: string;
            /** @description Send as `Authorization: Bearer <token>` to driver endpoints. Returned once. */
            token: string;
            /** @example Bearer */
            token_type: string;
        };
        DriverSignInRequest: {
            /**
             * @description The 6-digit code from the SMS.
             * @example 123456
             */
            code: string;
            /** @example 0803 123 4567 */
            phone: string;
        };
        EditCityRequest: {
            /** @description `false` deactivates the city, `true` reactivates it; unchanged when omitted. */
            active?: boolean | null;
            /** @description The city's LGAs, replacing the current ones; unchanged when omitted. */
            lga_codes?: string[] | null;
            /** @description A new name; unchanged when omitted. */
            name?: string | null;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
        };
        EditFareRuleRequest: {
            /**
             * Format: int64
             * @description Kobo, at least 0; each amount is unchanged when omitted.
             */
            base_fare?: number | null;
            /** Format: int64 */
            cancellation_fee?: number | null;
            /** Format: int64 */
            minimum_fare?: number | null;
            /** Format: int64 */
            per_km?: number | null;
            /** Format: int64 */
            per_minute?: number | null;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
        };
        EditRoleRequest: {
            /** @description Why, recorded in the audit entry. Optional. */
            reason?: string | null;
            /**
             * @description The new role key; replaces the account's current roles.
             * @example finance
             */
            role: string;
        };
        EditRoutePriceRequest: {
            /**
             * Format: int64
             * @description Kobo, at least 0.
             * @example 2700000
             */
            price: number;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
        };
        EditRouteRequest: {
            /** @description `false` deactivates the route, `true` reactivates it (both states must be served). */
            active: boolean;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
        };
        EditStateRequest: {
            /**
             * @description Why, recorded in the audit entry. Required, at most 1000 characters.
             * @example Launching in Lagos
             */
            reason: string;
            served: boolean;
        };
        EditVehicleClassRequest: {
            /** @description `false` deactivates the class, `true` reactivates it; unchanged when omitted. */
            active?: boolean | null;
            /** @description A new name; unchanged when omitted. */
            name?: string | null;
            /** @description Why, recorded in the audit entry. Required, at most 1000 characters. */
            reason: string;
            /**
             * Format: int32
             * @description A new seat minimum; unchanged when omitted.
             */
            seats_min?: number | null;
        };
        EnrolRequest: {
            /**
             * Format: password
             * @description The new password: at least `STAFF_PASSWORD_MIN_LENGTH` characters (default 12).
             */
            password: string;
            /**
             * @description The one-time enrolment token printed by `api create-admin` or sent in a staff
             *     invitation.
             */
            token: string;
        };
        EnrolResponse: {
            /** @description Sent back with the first code to `POST /staff/sign-in/verify`. */
            challenge: string;
            /** Format: date-time */
            expires_at: string;
            totp: components["schemas"]["TotpSetup"];
        };
        /**
         * @description The body of every error response (docs/TECHNICAL.md, Error responses).
         * @example {
         *       "error": {
         *         "code": "not_found",
         *         "details": null,
         *         "message": "The requested resource was not found.",
         *         "request_id": "6f1c2b9e-1d2a-4c3b-9e8f-0a1b2c3d4e5f"
         *       }
         *     }
         */
        ErrorBody: {
            error: components["schemas"]["ErrorDetail"];
        };
        /** @description What went wrong, in a form clients can branch on and show. */
        ErrorDetail: {
            /**
             * @description Stable snake_case identifier clients branch on, e.g. `not_found`, `forbidden`,
             *     `unauthenticated`, `invalid_request`, `rate_limited`, `internal`. New codes may be
             *     added; existing ones never change meaning.
             * @example not_found
             */
            code: string;
            /** @description Code-specific data (e.g. which fields are invalid), or null. */
            details: Record<string, never> | null;
            /**
             * @description Human-readable and safe to show; never contains internal details.
             * @example The requested resource was not found.
             */
            message: string;
            /**
             * @description The request's `x-request-id` (sent by the client or generated), also returned as a
             *     response header.
             */
            request_id: string | null;
        };
        /** @description A version of the price of rides of one vehicle class within one city, in kobo. */
        FareRule: {
            /**
             * Format: int64
             * @example 50000
             */
            base_fare: number;
            /**
             * Format: int64
             * @example 50000
             */
            cancellation_fee: number;
            /** Format: uuid */
            city_id: string;
            /**
             * Format: uuid
             * @description The staff member who set it.
             */
            created_by?: string | null;
            /**
             * Format: uuid
             * @description The rule's id; the same for every version.
             */
            id: string;
            /**
             * Format: int64
             * @example 150000
             */
            minimum_fare: number;
            /**
             * Format: int64
             * @example 15000
             */
            per_km: number;
            /**
             * Format: int64
             * @example 2000
             */
            per_minute: number;
            /**
             * Format: date-time
             * @description When this version came into force.
             */
            valid_from: string;
            /**
             * Format: date-time
             * @description When it was replaced; null while in force.
             */
            valid_to?: string | null;
            /** Format: uuid */
            vehicle_class_id: string;
            /**
             * Format: uuid
             * @description This version's id: what a booking records to keep its price.
             */
            version_id: string;
        };
        FareRuleHistory: {
            /** @description Every version of the rule, newest first; the first is in force (`valid_to` null). */
            versions: components["schemas"]["FareRule"][];
        };
        FareRuleList: {
            /** @description The versions in force now, one per rule. */
            fare_rules: components["schemas"]["FareRule"][];
        };
        /** @description Whether the api and its database answer. */
        Health: {
            /**
             * @description `ok`, or `unavailable` when the database does not answer.
             * @example ok
             */
            database: string;
            /**
             * @description `ok` when everything answers, `degraded` when the database does not.
             * @example ok
             */
            status: string;
        };
        /** @description The signed-in staff member. */
        Me: {
            email: string;
            /** Format: uuid */
            id: string;
            name: string;
            /**
             * @description Permission keys the roles give, e.g. `driver.approve`.
             * @example [
             *       "driver.view",
             *       "driver.approve"
             *     ]
             */
            permissions: string[];
            /**
             * @description Role keys, e.g. `admin`, `operations`.
             * @example [
             *       "admin"
             *     ]
             */
            roles: string[];
            /**
             * @description `active` (only active staff can be signed in).
             * @example active
             */
            status: string;
        };
        ReasonRequest: {
            /**
             * @description Why, recorded in the audit entry. Required, at most 1000 characters.
             * @example Left the company on 2026-11-30
             */
            reason: string;
        };
        /** @description An inter-state route from one state to another. */
        Route: {
            /** @description False once deactivated. */
            active: boolean;
            /** Format: date-time */
            created_at: string;
            /** @example NG-LA */
            from_state: string;
            /** Format: uuid */
            id: string;
            /** @description Whether it is offered now: active, with both states served. */
            offered: boolean;
            /** @example NG-OY */
            to_state: string;
            /** Format: date-time */
            updated_at: string;
        };
        RouteList: {
            /** @description Every route, deactivated ones included, by origin and destination. */
            routes: components["schemas"]["Route"][];
        };
        /** @description A version of the price of a ride of one vehicle class on one inter-state route, in kobo. */
        RoutePrice: {
            /** Format: uuid */
            created_by?: string | null;
            /**
             * Format: uuid
             * @description The route price's id; the same for every version.
             */
            id: string;
            /**
             * Format: int64
             * @example 2500000
             */
            price: number;
            /** Format: uuid */
            route_id: string;
            /** Format: date-time */
            valid_from: string;
            /** Format: date-time */
            valid_to?: string | null;
            /** Format: uuid */
            vehicle_class_id: string;
            /**
             * Format: uuid
             * @description This version's id: what a booking records to keep its price.
             */
            version_id: string;
        };
        RoutePriceHistory: {
            /** @description Every version of the route price, newest first; the first is in force. */
            versions: components["schemas"]["RoutePrice"][];
        };
        RoutePriceList: {
            /** @description The versions in force now, one per route price. */
            route_prices: components["schemas"]["RoutePrice"][];
        };
        SessionResponse: {
            /**
             * Format: date-time
             * @description When the session ends if unused; each use moves it forward.
             */
            expires_at: string;
            staff: components["schemas"]["Me"];
            /** @description Send as `Authorization: Bearer <token>`. Returned once. */
            token: string;
            /** @example Bearer */
            token_type: string;
        };
        SignInRequest: {
            /** @example admin@example.com */
            email: string;
            /** Format: password */
            password: string;
        };
        StaffList: {
            /** @description Every staff account, archived ones included, by name. */
            staff: components["schemas"]["StaffMember"][];
        };
        /** @description A staff account as admins see it. Never contains a password, secret or token. */
        StaffMember: {
            /**
             * Format: date-time
             * @description When the account was archived; null unless `archived`.
             */
            archived_at?: string | null;
            /** Format: date-time */
            created_at: string;
            email: string;
            /** Format: uuid */
            id: string;
            /**
             * Format: date-time
             * @description When the newest unused invitation of an `invited` account expires; null otherwise or
             *     when every invitation has expired (reissue one with `POST /staff/{id}/invitation`).
             */
            invitation_expires_at?: string | null;
            name: string;
            /**
             * @description Role keys, e.g. `operations`.
             * @example [
             *       "operations"
             *     ]
             */
            roles: string[];
            /**
             * @description `invited`, `active` or `archived`.
             * @example active
             */
            status: string;
        };
        /** @description What an authenticator app needs. Returned once; the server keeps only an encrypted copy. */
        TotpSetup: {
            /** @example SHA1 */
            algorithm: string;
            /**
             * Format: int32
             * @example 6
             */
            digits: number;
            /** @description `otpauth://totp/…`, for a QR code. */
            otpauth_uri: string;
            /**
             * Format: int64
             * @description Seconds each code lasts.
             * @example 30
             */
            period: number;
            /** @description Base32, for typing into an authenticator app. */
            secret: string;
        };
        /** @description A class of vehicle Chitty offers rides in. */
        VehicleClass: {
            /** @description False once deactivated: no new prices can be set for it. */
            active: boolean;
            /** Format: date-time */
            created_at: string;
            /** Format: uuid */
            id: string;
            /**
             * @description A stable identifier: lowercase letters, digits and `_`, starting with a letter.
             * @example sedan
             */
            key: string;
            /** @example Sedan */
            name: string;
            /**
             * Format: int32
             * @description The fewest passenger seats a vehicle of the class has.
             * @example 4
             */
            seats_min: number;
            /** Format: date-time */
            updated_at: string;
        };
        VehicleClassList: {
            /** @description Every class, deactivated ones included, by name. */
            vehicle_classes: components["schemas"]["VehicleClass"][];
        };
        VerifyRequest: {
            /** @description From `POST /staff/sign-in` or `POST /staff/enrolment`. */
            challenge: string;
            /**
             * @description The 6-digit code the authenticator app shows now.
             * @example 123456
             */
            code: string;
        };
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    admin_areas_list: {
        parameters: {
            query?: {
                /** @description Add each area's boundary as a GeoJSON MultiPolygon. */
                geometry?: boolean;
                /** @description `state` or `lga`; both when omitted. */
                level?: string;
                /** @description Only the LGAs of this state, by code, e.g. `NG-LA`. */
                state?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The areas. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminAreaList"];
                };
            };
            /** @description `bad_request`: a malformed query parameter. */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `service_area.edit` and `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: `level` is not `state` or `lga`. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    audit_entries_list: {
        parameters: {
            query?: {
                /** @description Only entries by this staff member (the actor's id). */
                actor_id?: string;
                /** @description `next_cursor` of the previous page; omit for the first page. */
                cursor?: string;
                /**
                 * @description Only entries at or after this time (ISO 8601 / RFC 3339 date-time with offset, e.g.
                 *     `2026-11-01T00:00:00Z`).
                 */
                from?: string;
                /**
                 * @description Entries per page: 1 to `AUDIT_PAGE_MAX` (default 200); default 50.
                 * @example 50
                 */
                limit?: number;
                /** @description Only entries about this record; needs `record_type`. */
                record_id?: string;
                /**
                 * @description Only entries about this kind of record, e.g. `staff`, `driver`, `fare_rule`.
                 * @example staff
                 */
                record_type?: string;
                /** @description Only entries at or before this time (ISO 8601 / RFC 3339 date-time with offset). */
                to?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A page of matching entries. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AuditEntryPage"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `audit.view`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: a bad `actor_id`, `from`, `to`, `limit` or `cursor`, `to` before `from`, or `record_id` without `record_type` (`details.fields`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    driver_sign_in: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DriverSignInRequest"];
            };
        };
        responses: {
            /** @description Signed in. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DriverSessionResponse"];
                };
            };
            /** @description `invalid_code`: the code is wrong, expired, already used or replaced by a newer one, or there is no code for the number. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: not a Nigerian mobile number (`details.fields.phone`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `rate_limited`: too many wrong codes; see the `Retry-After` header. */
            429: {
                headers: {
                    /** @description Seconds until another attempt is allowed. */
                    "Retry-After"?: number;
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    driver_sign_in_code: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CodeRequest"];
            };
        };
        responses: {
            /** @description The code was sent. */
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CodeSent"];
                };
            };
            /** @description `invalid_request`: not a Nigerian mobile number (`details.fields.phone`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `rate_limited`: too many codes requested; see the `Retry-After` header. */
            429: {
                headers: {
                    /** @description Seconds until another request is allowed. */
                    "Retry-After"?: number;
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `sms_delivery_unavailable`: no SMS provider is configured in this environment. `sms_delivery_failed`: the provider failed. No code was stored. */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    driver_sign_out: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Signed out. */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description `unauthenticated`: no valid driver session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    fare_rules_list: {
        parameters: {
            query?: {
                /** @description Only the rules of this city. */
                city_id?: string;
                /** @description Only the rules of this vehicle class. */
                vehicle_class_id?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The rules. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FareRuleList"];
                };
            };
            /** @description `bad_request`: a malformed query parameter. */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit` and `report.view`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    fare_rule_create: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateFareRuleRequest"];
            };
        };
        responses: {
            /** @description Created. */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FareRule"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `fare_rule_exists`: the class already has a rule in this city. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: a negative amount, an unknown or inactive class, an unknown or unserved city, or a bad reason (`details.fields`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    fare_rule_edit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The rule's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditFareRuleRequest"];
            };
        };
        responses: {
            /** @description The new version (or the current one, if nothing changed). */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FareRule"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such rule. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: a negative amount or a bad reason. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    fare_rule_history: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The rule's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The versions. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["FareRuleHistory"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit` and `report.view`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such rule. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    health: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The api and its database answer. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    /**
                     * @example {
                     *       "database": "ok",
                     *       "status": "ok"
                     *     }
                     */
                    "application/json": components["schemas"]["Health"];
                };
            };
            /** @description The api answers but its database does not. */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    /**
                     * @example {
                     *       "database": "unavailable",
                     *       "status": "degraded"
                     *     }
                     */
                    "application/json": components["schemas"]["Health"];
                };
            };
        };
    };
    route_prices_list: {
        parameters: {
            query?: {
                /** @description Only the prices of this route. */
                route_id?: string;
                /** @description Only the prices of this vehicle class. */
                vehicle_class_id?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The prices. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RoutePriceList"];
                };
            };
            /** @description `bad_request`: a malformed query parameter. */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit` and `report.view`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    route_price_create: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateRoutePriceRequest"];
            };
        };
        responses: {
            /** @description Created. */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RoutePrice"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `route_price_exists`: the class already has a price on this route. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: a negative price, an unknown or inactive class, an unknown route or one not offered, or a bad reason (`details.fields`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    route_price_edit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The route price's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditRoutePriceRequest"];
            };
        };
        responses: {
            /** @description The new version (or the current one, if nothing changed). */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RoutePrice"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such route price. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: a negative price or a bad reason. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    route_price_history: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The route price's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The versions. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RoutePriceHistory"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit` and `report.view`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such route price. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    service_area_cities_list: {
        parameters: {
            query?: {
                /** @description Add each city's boundary (the union of its LGAs) as a GeoJSON MultiPolygon. */
                geometry?: boolean;
                /** @description Only the cities of this state, by code. */
                state?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The cities. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CityList"];
                };
            };
            /** @description `bad_request`: a malformed query parameter. */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `service_area.edit` and `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    service_area_city_create: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateCityRequest"];
            };
        };
        responses: {
            /** @description Created. */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["City"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `service_area.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `lga_in_other_city` or `city_name_taken` (an active city of the state has the name). */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: bad name, unknown state, no LGAs, an LGA not in the state (`details.lga_codes`) or a bad reason. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    service_area_city_edit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The city's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditCityRequest"];
            };
        };
        responses: {
            /** @description The city. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["City"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `service_area.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such city. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `lga_in_other_city` or `city_name_taken`. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: bad name, no LGAs, an LGA not in the state or a bad reason. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    service_area_routes_list: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The routes. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RouteList"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `service_area.edit` and `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    service_area_route_create: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateRouteRequest"];
            };
        };
        responses: {
            /** @description Created. */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Route"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `service_area.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `route_exists`: the pair already has a route. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: unknown, identical or unserved states, or a bad reason (`details.fields`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    service_area_route_edit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The route's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditRouteRequest"];
            };
        };
        responses: {
            /** @description The route. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Route"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `service_area.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such route. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: a state is not served, or a bad reason. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    service_area_state_edit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The state's code, e.g. `NG-LA`. */
                code: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditStateRequest"];
            };
        };
        responses: {
            /** @description The state. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AdminArea"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `service_area.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no imported state has this code. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: the reason is missing or too long. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_list: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The staff accounts. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StaffList"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `staff.view`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_create: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateStaffRequest"];
            };
        };
        responses: {
            /** @description Invited. */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StaffMember"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `staff.create`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `email_taken`: a staff member with this email exists (archived ones included). */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: bad email, name, role or reason (`details.fields`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invitation_delivery_unavailable` or `invitation_delivery_failed`: the invitation could not be sent; nothing was created. */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_get: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The staff account's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The staff account. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StaffMember"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `staff.view`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such staff account. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_edit_role: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The staff account's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditRoleRequest"];
            };
        };
        responses: {
            /** @description The account with its new role. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StaffMember"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `staff.edit_role`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such staff account. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `last_admin`: the last active staff member able to manage roles would lose that permission. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: unknown role or bad reason (`details.fields`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_archive: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The staff account's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReasonRequest"];
            };
        };
        responses: {
            /** @description Archived. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StaffMember"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `staff.archive`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such staff account. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `cannot_archive_self`, `last_admin`, or `already_archived`. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: the reason is missing or too long. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_reissue_invitation: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The staff account's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description A new invitation was sent. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StaffMember"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `staff.create`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such staff account. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_invited`: the account is active or archived. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invitation_delivery_unavailable` or `invitation_delivery_failed`: nothing was changed. */
            503: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_restore: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The staff account's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ReasonRequest"];
            };
        };
        responses: {
            /** @description Restored. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["StaffMember"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `staff.restore`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such staff account. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_archived`: the account is not archived. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: the reason is missing or too long. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_enrolment: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EnrolRequest"];
            };
        };
        responses: {
            /** @description Password set; the authenticator secret, shown once. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["EnrolResponse"];
                };
            };
            /** @description `invalid_enrolment_token`: unknown, expired or used. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: the password is too short or too long. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_me: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The signed-in staff member. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["Me"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_sign_in: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SignInRequest"];
            };
        };
        responses: {
            /** @description Password accepted; enter a code next. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ChallengeResponse"];
                };
            };
            /** @description `invalid_credentials`: wrong email or password, or the account cannot sign in. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `totp_enrolment_required`: the password is right but enrolment was not completed. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `rate_limited`: too many failed attempts; see the `Retry-After` header. */
            429: {
                headers: {
                    /** @description Seconds until another attempt is allowed. */
                    "Retry-After"?: number;
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_sign_in_verify: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VerifyRequest"];
            };
        };
        responses: {
            /** @description Signed in. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SessionResponse"];
                };
            };
            /** @description `invalid_code`: wrong, old or already used code. `challenge_expired`: the challenge is unknown, expired or already completed. `invalid_enrolment_token`: the enrolment token expired meanwhile. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `rate_limited`: too many failed attempts; see the `Retry-After` header. */
            429: {
                headers: {
                    /** @description Seconds until another attempt is allowed. */
                    "Retry-After"?: number;
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    staff_sign_out: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Signed out. */
            204: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    vehicle_classes_list: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description The classes. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VehicleClassList"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit` and `report.view`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    vehicle_class_create: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateVehicleClassRequest"];
            };
        };
        responses: {
            /** @description Created. */
            201: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VehicleClass"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `vehicle_class_key_taken`. */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: bad key, name, seat minimum or reason (`details.fields`). */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
    vehicle_class_edit: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description The class's id. */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["EditVehicleClassRequest"];
            };
        };
        responses: {
            /** @description The class. */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VehicleClass"];
                };
            };
            /** @description `unauthenticated`: no valid session. */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `forbidden`: lacks `fare_rule.edit`. */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `not_found`: no such class. */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
            /** @description `invalid_request`: bad name, seat minimum or reason. */
            422: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ErrorBody"];
                };
            };
        };
    };
}
