pub mod values;

include!(concat!(env!("OUT_DIR"), "/conversing.rs"));

use std::cmp::Reverse;

use engine::Ref;
use values::{Boolean, Time};

/// Conversations with rooted replies.
pub struct Conversing;

impl Actions for Conversing {
    fn start(&self, tx: &mut Tx<'_>, item: Item, at: Time) -> Result<StartOutput, StartRefusal> {
        if tx.nodes().find_by_item(&item).is_some() {
            return Err(StartRefusal::ItemAlreadyInConversation);
        }
        let conversation = tx.conversations().reserve();
        let node = tx.nodes().append(Node {
            conversation,
            item,
            parent: None,
            depth: 0,
            created_at: at,
        });
        tx.conversations().fill(
            conversation,
            Conversation {
                root: node,
                created_at: at,
            },
        );
        Ok(StartOutput { conversation, node })
    }

    fn reply(
        &self,
        tx: &mut Tx<'_>,
        item: Item,
        parent: NodeId,
        at: Time,
    ) -> Result<NodeId, ReplyRefusal> {
        let mut nodes = tx.nodes();
        let Some(row) = nodes.get(parent) else {
            // Record a missing-member fault when the raw trait is called directly.
            nodes.set_parent(parent, None);
            return Ok(parent);
        };
        let conversation = *row.conversation();
        let depth = row.depth().saturating_add(1);
        if nodes.find_by_item(&item).is_some() {
            return Err(ReplyRefusal::ItemAlreadyInConversation);
        }
        Ok(nodes.append(Node {
            conversation,
            item,
            parent: Some(parent),
            depth,
            created_at: at,
        }))
    }

    fn remove(&self, tx: &mut Tx<'_>, node: NodeId) -> Result<(), RemoveRefusal> {
        let mut nodes = tx.nodes();
        let Some(row) = nodes.get(node) else {
            nodes.set_parent(node, None);
            return Ok(());
        };
        let conversation = *row.conversation();
        if nodes.by_parent(node).next().is_some() {
            return Err(RemoveRefusal::NodeHasChildren);
        }
        let _ = nodes.remove(node);
        if nodes.by_conversation(conversation).next().is_none() {
            let _ = tx.conversations().remove(conversation);
        }
        Ok(())
    }
}

impl Queries for Conversing {
    fn get_thread(&self, tx: &ReadTx<'_>, conversation: ConversationId) -> Vec<GetThreadRow> {
        let nodes = tx.nodes();
        let mut rows: Vec<_> = nodes
            .by_conversation(conversation)
            .filter_map(|node| {
                let row = nodes.get(node)?;
                Some((
                    *row.created_at(),
                    GetThreadRow {
                        node,
                        item: *row.item(),
                        parent: *row.parent(),
                        depth: *row.depth(),
                    },
                ))
            })
            .collect();
        rows.sort_unstable_by_key(|(at, row)| (*at, Ref::from(row.node)));
        rows.into_iter().map(|(_, row)| row).collect()
    }

    fn get_root(&self, tx: &ReadTx<'_>, conversation: ConversationId) -> Option<Item> {
        let root = *tx.conversations().get(conversation)?.root();
        self.get_item(tx, root)
    }

    fn get_conversation(&self, tx: &ReadTx<'_>, node: NodeId) -> Option<ConversationId> {
        Some(*tx.nodes().get(node)?.conversation())
    }

    fn get_node_by_item(&self, tx: &ReadTx<'_>, item: Item) -> Option<NodeId> {
        tx.nodes().find_by_item(&item)
    }

    fn parent_of(&self, tx: &ReadTx<'_>, node: NodeId) -> Option<NodeId> {
        *tx.nodes().get(node)?.parent()
    }

    fn get_item(&self, tx: &ReadTx<'_>, node: NodeId) -> Option<Item> {
        Some(*tx.nodes().get(node)?.item())
    }

    fn has_children(&self, tx: &ReadTx<'_>, node: NodeId) -> Boolean {
        tx.nodes().by_parent(node).next().is_some()
    }

    fn get_conversations(&self, tx: &ReadTx<'_>) -> Vec<GetConversationsRow> {
        let mut rows = conversation_rows(tx);
        rows.sort_unstable_by_key(|(row, _)| {
            Reverse((row.created_at, Ref::from(row.conversation)))
        });
        rows.into_iter().map(|(row, _)| row).collect()
    }

    fn get_conversations_by_last_activity(
        &self,
        tx: &ReadTx<'_>,
    ) -> Vec<GetConversationsByLastActivityRow> {
        let mut rows = conversation_rows(tx);
        rows.sort_unstable_by_key(|(row, last_node)| Reverse((row.last_activity_at, *last_node)));
        rows.into_iter()
            .map(|(row, _)| GetConversationsByLastActivityRow {
                conversation: row.conversation,
                root: row.root,
                item: row.item,
                created_at: row.created_at,
                last_activity_at: row.last_activity_at,
            })
            .collect()
    }
}

fn conversation_rows(tx: &ReadTx<'_>) -> Vec<(GetConversationsRow, Ref)> {
    let conversations = tx.conversations();
    let nodes = tx.nodes();
    conversations
        .iter()
        .filter_map(|conversation| {
            let row = conversations.get(conversation)?;
            let root = *row.root();
            let item = *nodes.get(root)?.item();
            let created_at = *row.created_at();
            let mut last_activity_at = created_at;
            let mut last_node = Ref::from(root);
            for node in nodes.by_conversation(conversation) {
                if let Some(row) = nodes.get(node) {
                    last_activity_at = last_activity_at.max(*row.created_at());
                    last_node = last_node.max(Ref::from(node));
                }
            }
            Some((
                GetConversationsRow {
                    conversation,
                    root,
                    item,
                    created_at,
                    last_activity_at,
                },
                last_node,
            ))
        })
        .collect()
}
