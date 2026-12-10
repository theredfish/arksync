-- This Source Code Form is subject to the terms of the Mozilla Public
-- License, v. 2.0. If a copy of the MPL was not distributed with this
-- file, You can obtain one at https://mozilla.org/MPL/2.0/.

create type knot_config_status as enum ('pending', 'applied', 'rejected');
create type knot_message_kind as enum ('con', 'non', 'ack');

alter table station_knots
add column next_cfg_version bigint not null default 1 check (next_cfg_version > 0),
add column cfg_version bigint check (cfg_version > 0 and cfg_version <= next_cfg_version),
add column next_cfg_status knot_config_status not null default 'pending',
add column next_cfg_error text;

comment on table station_knots is 'Registry of Knots and their owning Hubs, with the desired and last confirmed configuration revisions.';
comment on column station_knots.cfg_version is 'Latest configuration revision confirmed by the Knot. NULL until first confirmation.';
comment on column station_knots.next_cfg_version is 'Configuration revision the Hub wants the Knot to apply. Equals cfg_version after confirmation.';

create table knot_message_receipts (
    event_id uuid primary key,
    source_hardware_uid text not null,
    message_kind knot_message_kind not null,
    received_envelope jsonb not null,
    response_envelope jsonb,
    processed_at timestamptz not null default now()
);

comment on table knot_message_receipts is 'Records processed Knot messages so the Hub can recognize duplicates and replay the original response when one exists.';
comment on column knot_message_receipts.response_envelope is 'Original response to replay for a duplicate. NULL when processing produces no response.';

create index knot_message_receipts_source_hardware_uid_idx
on knot_message_receipts (source_hardware_uid);

create table knot_config_deliveries (
    event_id uuid primary key,
    station_knot_id uuid not null references station_knots (id),
    config jsonb not null check ((
        jsonb_typeof(config -> 'version') = 'number'
        and (config ->> 'version')::bigint > 0
    ) is true),
    status knot_config_status not null default 'pending',
    error text,
    created_at timestamptz not null default now()
);

comment on table knot_config_deliveries is 'Tracks the configuration snapshot and application status for each Hub delivery, correlated by the outbound envelope ID.';

create index knot_config_deliveries_station_knot_id_idx
on knot_config_deliveries (station_knot_id);
