-- This Source Code Form is subject to the terms of the Mozilla Public
-- License, v. 2.0. If a copy of the MPL was not distributed with this
-- file, You can obtain one at https://mozilla.org/MPL/2.0/.

-- Rename existing objects in place, preserving rows, references and enum values.
alter table station_hubs rename to hubs;
alter table station_knots rename to knots;
alter table knots rename column station_hub_id to hub_id;
alter table sensors rename column station_knot_id to knot_id;
alter table actuators rename column station_knot_id to knot_id;

alter type station_knot_role rename to knot_role;
alter type station_knot_status rename to knot_status;

alter table hubs rename constraint station_hubs_pkey to hubs_pkey;
alter table hubs rename constraint station_hubs_user_id_fkey to hubs_user_id_fkey;
alter table knots rename constraint station_knots_pkey to knots_pkey;
alter table knots rename constraint station_knots_station_hub_id_fkey to knots_hub_id_fkey;
alter table sensors rename constraint sensors_station_knot_id_fkey to sensors_knot_id_fkey;
alter table actuators rename constraint actuators_station_knot_id_fkey to actuators_knot_id_fkey;

alter index station_hubs_hardware_uid_unique rename to hubs_hardware_uid_unique;
alter index station_hubs_user_id_idx rename to hubs_user_id_idx;
alter index station_knots_hardware_uid_unique rename to knots_hardware_uid_unique;
alter index station_knots_one_local_hub_per_station_hub rename to knots_one_local_knot_per_hub;
alter index station_knots_station_hub_id_idx rename to knots_hub_id_idx;
alter index sensors_station_knot_device_uid_unique rename to sensors_knot_device_uid_unique;
alter index sensors_station_knot_id_idx rename to sensors_knot_id_idx;
alter index actuators_station_knot_device_uid_unique rename to actuators_knot_device_uid_unique;
alter index actuators_station_knot_id_idx rename to actuators_knot_id_idx;

alter trigger station_hubs_set_updated_at on hubs rename to hubs_set_updated_at;
alter trigger station_knots_set_updated_at on knots rename to knots_set_updated_at;

create type knot_config_status as enum ('pending', 'applied', 'rejected');
create type knot_message_kind as enum ('con', 'non', 'ack');

alter table knots
add column desired_cfg_version bigint not null default 1 check (desired_cfg_version > 0),
add column cfg_version bigint constraint knots_cfg_version_check check (cfg_version > 0 and cfg_version <= desired_cfg_version),
add column desired_cfg_status knot_config_status not null default 'pending',
add column desired_cfg_error text,
add constraint knots_config_state check (
    (cfg_version is not distinct from desired_cfg_version) = (desired_cfg_status = 'applied')
    and (desired_cfg_error is not null) = (desired_cfg_status = 'rejected')
);

comment on table knots is 'Registry of Knots and their owning Hubs, with the desired and last confirmed configuration revisions.';
comment on column knots.cfg_version is 'Latest configuration revision confirmed by the Knot. NULL until first confirmation.';
comment on column knots.desired_cfg_version is 'Revision the Hub wants the Knot to apply. Equals cfg_version once confirmed.';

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
    knot_id uuid not null references knots (id),
    config jsonb not null check ((
        jsonb_typeof(config -> 'version') = 'number'
        and (config ->> 'version')::bigint > 0
    ) is true),
    status knot_config_status not null default 'pending',
    error text,
    created_at timestamptz not null default now()
);

comment on table knot_config_deliveries is 'Tracks the configuration snapshot and application status for each Hub delivery, correlated by the outbound envelope ID.';

create index knot_config_deliveries_knot_id_idx
on knot_config_deliveries (knot_id);
