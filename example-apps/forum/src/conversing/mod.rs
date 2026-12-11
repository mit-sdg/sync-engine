pub mod values;

include!(concat!(env!("OUT_DIR"), "/conversing.rs"));

use std::{cmp::Reverse, collections::HashMap};

use values::Boolean;

/// Conversations with rooted replies.
pub struct Conversing;

impl Actions for Conversing {
    fn start(&self, tx: &mut Tx<'_>, item: Item) -> Result<StartOutput, StartRefusal> {
        let at = tx.now();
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

    fn reply(&self, tx: &mut Tx<'_>, item: Item, parent: NodeId) -> Result<NodeId, ReplyRefusal> {
        let at = tx.now();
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
    fn get_thread(&self, tx: &ReadTx<'_>, conversation: ConversationView<'_>) -> Vec<GetThreadRow> {
        let nodes = tx.nodes();
        let mut rows: Vec<_> = nodes
            .by_conversation(conversation.id())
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
        rows.sort_by_key(|(at, _)| *at);
        rows.into_iter().map(|(_, row)| row).collect()
    }

    fn get_root(&self, tx: &ReadTx<'_>, conversation: ConversationView<'_>) -> Option<Item> {
        Some(*tx.nodes().get(*conversation.root())?.item())
    }

    fn get_conversation(&self, _: &ReadTx<'_>, node: NodeView<'_>) -> Option<ConversationId> {
        Some(*node.conversation())
    }

    fn get_node_by_item(&self, tx: &ReadTx<'_>, item: Item) -> Option<NodeId> {
        tx.nodes().find_by_item(&item)
    }

    fn parent_of(&self, _: &ReadTx<'_>, node: NodeView<'_>) -> Option<NodeId> {
        *node.parent()
    }

    fn get_item(&self, _: &ReadTx<'_>, node: NodeView<'_>) -> Item {
        *node.item()
    }

    fn has_children(&self, tx: &ReadTx<'_>, node: NodeView<'_>) -> Boolean {
        Boolean(tx.nodes().by_parent(node.id()).next().is_some())
    }

    fn get_conversations(
        &self,
        tx: &ReadTx<'_>,
        after: Option<ConversationView<'_>>,
    ) -> Vec<GetConversationsRow> {
        crate::newest_after(
            conversation_rows(tx).into_iter(),
            after.map(|row| row.id()),
            |(row, _)| row.conversation,
        )
        .map(|(row, _)| row)
        .collect()
    }

    fn get_conversations_by_last_activity(
        &self,
        tx: &ReadTx<'_>,
    ) -> Vec<GetConversationsByLastActivityRow> {
        let mut rows = conversation_rows(tx);
        rows.sort_by_key(|(row, last_position)| Reverse((row.last_activity_at, *last_position)));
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

fn conversation_rows(tx: &ReadTx<'_>) -> Vec<(GetConversationsRow, usize)> {
    let conversations = tx.conversations();
    let nodes = tx.nodes();
    let mut activity = HashMap::new();
    for (position, node) in nodes.iter().enumerate() {
        if let Some(row) = nodes.get(node) {
            let at = *row.created_at();
            let (last_activity_at, last_position) = activity
                .entry(*row.conversation())
                .or_insert((at, position));
            *last_activity_at = (*last_activity_at).max(at);
            *last_position = position;
        }
    }
    conversations
        .iter()
        .filter_map(|conversation| {
            let row = conversations.get(conversation)?;
            let root = *row.root();
            let item = *nodes.get(root)?.item();
            let created_at = *row.created_at();
            let &(last_activity_at, last_position) = activity.get(&conversation)?;
            Some((
                GetConversationsRow {
                    conversation,
                    root,
                    item,
                    created_at,
                    last_activity_at,
                },
                last_position,
            ))
        })
        .collect()
}
