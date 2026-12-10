# Round 32 · GPT-6.2 Astra

**1. Keep the additive rule and add explicit Rust migrations for incompatible changes.** Start with one operation: replace each row of a named block while preserving its identity. Use generated row types from frozen source and target schemas. The developer writes the conversion and registers the edge. For Mailing, this is the complete proposed API usage:

```rust
pub fn register(migrations: &mut Migrations) -> Result<(), MigrationError> {
    migrations
        .from_to(forum_v1::SCHEMA, forum_v2::SCHEMA)
        .map_rows(
            forum_v1::mailing::MESSAGES,
            forum_v2::mailing::MESSAGES,
            |old| {
                use forum_v2::mailing::{Message, MessageStage};

                let stage = match old.sent_at {
                    Some(sent_at) => MessageStage::Sent { sent_at },
                    None => MessageStage::Queued,
                };
                Ok(Message {
                    key: old.key,
                    recipient: old.recipient,
                    subject: old.subject,
                    text: old.text,
                    html: old.html,
                    created_at: old.created_at,
                    generation: 1,
                    attempts: 0,
                    stage,
                })
            },
        )
}
```

`attempts: 0` counts claims recorded for this generation. The old schema provides no historical attempt count. A stored `sentAt` is sufficient evidence to keep the message out of the delivery queue. The runner carries unchanged blocks, identities, and counters through automatically.

**2. Freeze the migration inputs.** Check the historical schema descriptors into the app and generate migration-only row types from them. Preserve the old stored representation for any value whose codec or normalization changed. Decoding old bytes through today's normalizer could destroy the distinction the migration needs. Match edges by structural schema fingerprint, then confirm descriptor equality. Require one unambiguous path. A store skipping two releases runs v1 → v2 → v3 in memory, validating each intermediate result. Report a missing edge before changing any files.

**3. Publish one checked transition.** Under the exclusive store lock, recover through the last durable sequence and transform a separate candidate state before starting HTTP or drivers. Decode target rows, verify lossless round trips, rebuild indexes, and run the full promise check. Publish the final state through the existing schema-transition segment, whose first commit contains a complete checkpoint. A crash must recover either the old state or the complete transition. Budget downtime and memory for both states plus checkpoint encoding. Have `verify --migrate` run the same conversion read-only and report sequence, row counts, elapsed time, and the first failing block and identity.

Preserve pending `after` payloads that still decode. Require an explicit payload conversion or drain them under the old app. Keep failed-run history intact. Preserve request-key hashes, fingerprints, issuance times, and recorded outcomes. If a live receipt cannot still serve its original retry contract, delay the upgrade until expiry. Preserve driver generations, claim attempts, leases, and provider keys wherever they already exist. Quiesce the old drivers before cutover. Migration itself sends nothing and fires no reactions.

**4. Protect identities and the recovery point.** Take and verify a backup at the locked source sequence before publication. Preserve the store ID and every allocator's high-water mark, including deleted members. For a future split, keep the original identity for the continuing entity and allocate any additional entities through the store allocator. A merge needs an explicit old-to-survivor mapping and a policy for outstanding external references. Refuse splits and merges in the first release. Also refuse corrupt input, uncovered schema differences, duplicate unique keys, invalid references, and failed target checks.

**5. Ship Mailing first.** Use a real old-format fixture with queued and sent messages, a timestamp of zero, and a deleted highest-numbered identity. Verify exact fields, unchanged IDs, no redelivery of sent mail, and correct next allocation. Exercise a skipped release, a retained receipt, an incompatible pending payload, and crashes around transition publication. Start the upgraded store twice. The second start must perform no conversion. A migration that requires handwritten journal JSON, silently drops work, or can expose a half-converted store would block release.
