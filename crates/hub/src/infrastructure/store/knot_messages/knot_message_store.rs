// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::EventId;
use arksync_protocol::knot::{KnotEnvelope, KnotMessage};
use arksync_protocol::ArkSyncActor;
use sqlx::{PgExecutor, PgTransaction};

#[arksync_macros::error]
pub enum KnotMessageStoreError {
    Database(sqlx::Error),
    Serialization(serde_json::Error),
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "knot_message_kind", rename_all = "snake_case")]
enum KnotMessageKind {
    Con,
    Non,
    Ack,
}

/// Result of reserving an incoming Knot message's event ID for processing.
///
/// The Hub stores the receipt, business changes and optional response in one
/// transaction. A rollback releases the ID so a later attempt can process it.
pub enum KnotMessageClaim {
    /// This transaction reserved the ID and must apply the message's effects.
    New,
    /// The same envelope was committed earlier. Skip its effects and replay
    /// the stored response, or stay silent for a NON or an ACK (`None`).
    Replay(Option<KnotEnvelope>),
    /// The ID belongs to another envelope, or the sender is not a Knot.
    /// Reject the message without revealing the previous response.
    Conflict,
}

/// Reserves an event ID and returns the [`KnotMessageClaim`] for this transaction.
/// A concurrent duplicate waits until the first transaction commits or rolls back.
pub async fn claim_knot_message(
    txn: &mut PgTransaction<'_>,
    event: &KnotEnvelope,
) -> Result<KnotMessageClaim, KnotMessageStoreError> {
    let ArkSyncActor::Knot { hardware_uid } = &event.source else {
        return Ok(KnotMessageClaim::Conflict);
    };
    let message_kind = match &event.payload {
        KnotMessage::Con(_) => KnotMessageKind::Con,
        KnotMessage::Non(_) => KnotMessageKind::Non,
        KnotMessage::Ack(_) => KnotMessageKind::Ack,
    };
    let received_envelope = serde_json::to_value(event)?;
    let inserted = sqlx::query(
        r#"
        insert into knot_message_receipts (
            event_id, source_hardware_uid, message_kind, received_envelope
        )
        values ($1, $2, $3, $4)
        on conflict (event_id) do nothing
        "#,
    )
    .bind(event.id.uuid_v4())
    .bind(hardware_uid)
    .bind(message_kind)
    .bind(&received_envelope)
    .execute(&mut **txn)
    .await?;
    if inserted.rows_affected() == 1 {
        return Ok(KnotMessageClaim::New);
    }
    let (previous, response): (serde_json::Value, Option<sqlx::types::Json<KnotEnvelope>>) =
        sqlx::query_as(
            r#"
        select received_envelope, response_envelope
        from knot_message_receipts where event_id = $1 for update
        "#,
        )
        .bind(event.id.uuid_v4())
        .fetch_one(&mut **txn)
        .await?;
    if previous != received_envelope {
        return Ok(KnotMessageClaim::Conflict);
    }
    Ok(KnotMessageClaim::Replay(response.map(|json| json.0)))
}

pub async fn save_knot_message_response(
    executor: impl PgExecutor<'_>,
    event_id: EventId,
    response: Option<&KnotEnvelope>,
) -> Result<(), sqlx::Error> {
    sqlx::query("update knot_message_receipts set response_envelope = $2 where event_id = $1")
        .bind(event_id.uuid_v4())
        .bind(response.map(sqlx::types::Json))
        .execute(executor)
        .await?;
    Ok(())
}
