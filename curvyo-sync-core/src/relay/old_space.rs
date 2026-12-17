//! The account's old cloud space as room links (criterion 32d, architect b4b pass 1.3 item 5).
//!
//! Start over marks every current room link of an owner old; an old room link only ever changes by
//! deletion. The server writes the marks to `accounts/links.json` and puts back
//! what the file holds when that write fails.

use std::collections::BTreeMap;

use super::Relay;
use super::gate::{Owner, RoomLink};
use crate::frame::RoomId;

impl Relay {
    /// Marks every current room link of `owner` old; how many it marked (0 when there was none,
    /// so a second Start over changes nothing).
    pub fn start_over(&mut self, owner: Owner) -> u64 {
        let mut marked = 0;
        for link in self.access.links.values_mut() {
            if link.owner == owner && !link.old {
                link.old = true;
                marked += 1;
            }
        }
        marked
    }

    /// The rooms of `owner`'s old cloud space, ascending.
    #[must_use]
    pub fn old_rooms(&self, owner: Owner) -> Vec<RoomId> {
        self.access
            .links
            .iter()
            .filter(|(_, link)| link.owner == owner && link.old)
            .map(|(room, _)| *room)
            .collect()
    }

    /// The device groups among `owner`'s old rooms, ascending.
    #[must_use]
    pub fn old_group_rooms(&self, owner: Owner) -> Vec<RoomId> {
        self.access
            .links
            .iter()
            .filter(|(_, link)| link.owner == owner && link.old && link.group)
            .map(|(room, _)| *room)
            .collect()
    }

    /// The same rooms as `old_rooms` for deleting them: the old device groups first, so the old
    /// devices cannot keep making rooms while the rest is deleted, then ascending.
    #[must_use]
    pub fn old_rooms_groups_first(&self, owner: Owner) -> Vec<RoomId> {
        let mut rooms: Vec<(bool, RoomId)> = self
            .access
            .links
            .iter()
            .filter(|(_, link)| link.owner == owner && link.old)
            .map(|(room, link)| (!link.group, *room))
            .collect();
        rooms.sort();
        rooms.into_iter().map(|(_, room)| room).collect()
    }

    /// Replaces the link table with `links`, what the server's file holds: the undo of a Start
    /// over whose write failed. Links to a room that is not held are dropped.
    pub fn replace_links(&mut self, links: BTreeMap<RoomId, RoomLink>) {
        self.access.links = links
            .into_iter()
            .filter(|(room, _)| self.rooms.contains_key(room) && !self.tombstones.contains(room))
            .collect();
        self.access.owners_stale = true;
    }
}
