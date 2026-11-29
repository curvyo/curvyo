//! The operation memberships an object's replacement takes over (`specs/0158-pen-display` slice 3
//! criterion 28, slice 4 criterion 17; ADR 0095 amendment S8 and B7): the pieces of a Segment
//! erase and the shape of a Blob merge are members of every operation the object was an own
//! member of.

use curvyo_document_core::NodeId;

use super::Session;

impl Session {
    /// Every `(operation, object)` pair where one of `objects` is an own member of an operation
    /// that takes members (no test grid row).
    pub(super) fn operation_memberships(&self, objects: &[NodeId]) -> Vec<(NodeId, NodeId)> {
        let mut pairs = Vec::new();
        for manufacturing in self.document.manufacturings() {
            let Ok(operations) = self.document.operations(manufacturing.id) else {
                continue;
            };
            for operation in operations.iter().filter(|o| !o.grid) {
                for &object in objects {
                    if operation.members.iter().any(|m| m.as_slice() == [object]) {
                        pairs.push((operation.id, object));
                    }
                }
            }
        }
        pairs
    }
}
