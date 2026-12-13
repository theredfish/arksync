-- This Source Code Form is subject to the terms of the Mozilla Public
-- License, v. 2.0. If a copy of the MPL was not distributed with this
-- file, You can obtain one at https://mozilla.org/MPL/2.0/.

drop table knot_config_deliveries;
drop table knot_message_receipts;

comment on table station_knots is null;

alter table station_knots
drop constraint station_knots_config_state,
drop column desired_cfg_error,
drop column desired_cfg_status,
drop column cfg_version,
drop column desired_cfg_version;

drop type knot_message_kind;
drop type knot_config_status;
