-- This Source Code Form is subject to the terms of the Mozilla Public
-- License, v. 2.0. If a copy of the MPL was not distributed with this
-- file, You can obtain one at https://mozilla.org/MPL/2.0/.

create type knot_config_status as enum ('pending', 'applied', 'rejected');
create type knot_message_kind as enum ('con', 'non', 'ack');

alter table station_knots
add column next_cfg_version bigint default 1 check (next_cfg_version > 0),
add column cfg_version bigint check (cfg_version > 0 and cfg_version < next_cfg_version),
add column next_cfg_status knot_config_status not null default 'pending',
add column next_cfg_error text,
add constraint station_knots_config_state check (
    (cfg_version is not null or next_cfg_version is not null)
    and (next_cfg_version is null) = (next_cfg_status = 'applied')
    and (next_cfg_error is not null) = (next_cfg_status = 'rejected')
);

comment on table station_knots is 'Registry of Knots and their owning Hubs, with the desired and last confirmed configuration revisions.';
comment on column station_knots.cfg_version is 'Latest configuration revision confirmed by the Knot. NULL until first confirmation.';
comment on column station_knots.next_cfg_version is 'Pending or rejected revision. NULL once the Knot has confirmed the target revision.';

create table knot_message_receipts (
    event_id uuid primary key,
    source_hardware_uid text not null,
    message_kind knot_message_kind not null,
    received_envelope jsonb not null,
    response_envelope jsonb,
    processed_at timestamptz not null default now()
);

comment on table knot_message_receipts is 'The Hub commits each receipt in the same transaction as the database effects of the inbound message and its optional response.';
comment on column knot_message_receipts.received_envelope is 'Original decoded Knot envelope, including event ID, source, timestamp, and payload. The Hub compares the full envelope when the same ID arrives again.';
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
