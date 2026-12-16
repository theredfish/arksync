// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::EventId;
use arksync_protocol::knot::KnotEnvelope;
use arksync_protocol::ArkSyncActor;
use sqlx::{PgExecutor, PgTransaction};

#[arksync_macros::error]
pub enum KnotMessageStoreError {
    Database(sqlx::Error),
    Serialization(serde_json::Error),
}

/// Tells the Hub whether to process, skip or reject an incoming message.
///
/// The Hub keeps one row in `knot_message_receipts` per committed incoming
/// `event_id`. It compares retries against `received_envelope` and uses
/// `response_envelope` to resend the original reply. The receipt stays in
/// PostgreSQL even after the Hub sends the reply.
pub enum KnotMessageReceiptOutcome {
    /// The insert succeeded. Process the message in this transaction before committing.
    New,
    /// The Hub already committed this exact envelope. Skip processing and
    /// resend the original ACK for a CON. For a NON or an ACK, stay silent.
    Duplicate { response: Option<KnotEnvelope> },
    /// A different envelope used this ID, or the sender is not a Knot.
    /// Reject the message without returning the stored reply.
    Conflict,
}

/// Attempts to insert the incoming envelope under its own [`EventId`].
/// For an ACK, the key is the ACK envelope's ID. The ID in its payload refers
/// to the original CON.
/// The `message_kind` column records the incoming delivery kind (`con`, `non`
/// or `ack`) from [`KnotMessage::delivery_kind_name`](arksync_protocol::knot::KnotMessage::delivery_kind_name).
///
/// For example, when a Knot sends a CON containing two measurements, the Hub
/// inserts one receipt, writes both measurements and saves the `KnotAck::Processed`
/// envelope with [`save_knot_message_response`]. It commits all three steps
/// together before sending the ACK. If the ACK is lost, the Knot can retry
/// the same envelope and get the same ACK without inserting the measurements again.
///
/// If two copies arrive together, the primary key on `event_id` makes the second
/// insert wait. Once the first transaction commits, the second compares the
/// envelopes. If the first transaction rolls back instead, the second can
/// insert the receipt and process the message.
pub async fn record_knot_message_receipt(
    txn: &mut PgTransaction<'_>,
    event: &KnotEnvelope,
) -> Result<KnotMessageReceiptOutcome, KnotMessageStoreError> {
    let ArkSyncActor::Knot { hardware_uid } = &event.source else {
        return Ok(KnotMessageReceiptOutcome::Conflict);
    };
    let received_envelope = serde_json::to_value(event)?;
    let inserted = sqlx::query(
        r#"
        insert into knot_message_receipts (
            event_id, source_hardware_uid, message_kind, received_envelope
        )
        values ($1, $2, $3::knot_message_kind, $4)
        on conflict (event_id) do nothing
        "#,
    )
    .bind(event.id.uuid_v4())
    .bind(hardware_uid)
    .bind(event.payload.delivery_kind_name())
    .bind(&received_envelope)
    .execute(&mut **txn)
    .await?;
    if inserted.rows_affected() == 1 {
        return Ok(KnotMessageReceiptOutcome::New);
    }
    let (previous, response): (serde_json::Value, Option<sqlx::types::Json<KnotEnvelope>>) =
        sqlx::query_as(
            "select received_envelope, response_envelope
             from knot_message_receipts where event_id = $1 for update",
        )
        .bind(event.id.uuid_v4())
        .fetch_one(&mut **txn)
        .await?;
    if previous != received_envelope {
        return Ok(KnotMessageReceiptOutcome::Conflict);
    }
    Ok(KnotMessageReceiptOutcome::Duplicate {
        response: response.map(|json| json.0),
    })
}

/// Saves the Hub's reply on the receipt identified by the incoming envelope's ID.
/// For a `Hello`, this keeps the configuration originally returned to the Knot
/// even if the Hub changes its desired configuration before a retry.
/// A NON or an incoming ACK leaves `response_envelope` NULL.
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
