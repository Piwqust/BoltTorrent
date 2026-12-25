//! BoltTorrent: the peers a torrent knows, by their addresses. Most of them are addresses and nothing more: a tracker
//! or the DHT named them, and they did not answer or wait for their turn. A torrent can know thousands of them and a
//! long list has a thousand torrents, so an address takes no more than it says, some 200 bytes instead of 600, and a
//! torrent that knows nobody has no table at all.

use std::sync::OnceLock;

use dashmap::{
    DashMap,
    mapref::{
        entry::Entry,
        multiple::{RefMulti, RefMutMulti},
        one::{Ref, RefMut},
    },
};

use crate::{torrent_state::live::peer::Peer, type_aliases::PeerHandle};

type Table = DashMap<PeerHandle, Box<Peer>>;

#[derive(Default)]
pub(crate) struct KnownPeers(OnceLock<Table>);

impl KnownPeers {
    /// The table has as many parts, each with a lock of its own. dashmap makes four for every processor, 128 on a
    /// computer of 32, and a look over the peers locks every one of them.
    const PARTS: usize = 4;

    /// The place of `addr`, taken or not.
    pub fn entry(&self, addr: PeerHandle) -> Entry<'_, PeerHandle, Box<Peer>> {
        self.0.get_or_init(|| Table::with_shard_amount(Self::PARTS)).entry(addr)
    }

    pub fn len(&self) -> usize {
        self.0.get().map_or(0, Table::len)
    }

    pub fn contains_key(&self, addr: &PeerHandle) -> bool {
        self.0.get().is_some_and(|t| t.contains_key(addr))
    }

    pub fn get(&self, addr: &PeerHandle) -> Option<Ref<'_, PeerHandle, Box<Peer>>> {
        self.0.get()?.get(addr)
    }

    pub fn get_mut(&self, addr: &PeerHandle) -> Option<RefMut<'_, PeerHandle, Box<Peer>>> {
        self.0.get()?.get_mut(addr)
    }

    pub fn iter(&self) -> impl Iterator<Item = RefMulti<'_, PeerHandle, Box<Peer>>> {
        self.0.get().into_iter().flat_map(Table::iter)
    }

    pub fn iter_mut(&self) -> impl Iterator<Item = RefMutMulti<'_, PeerHandle, Box<Peer>>> {
        self.0.get().into_iter().flat_map(Table::iter_mut)
    }

    pub fn remove(&self, addr: &PeerHandle) -> Option<Peer> {
        Some(*self.0.get()?.remove(addr)?.1)
    }

    pub fn remove_if(&self, addr: &PeerHandle, gone: impl FnOnce(&Peer) -> bool) -> Option<Peer> {
        Some(*self.0.get()?.remove_if(addr, |_, peer| gone(peer))?.1)
    }

    /// All of them, taken out.
    pub fn drain(&mut self) -> impl Iterator<Item = Peer> + use<> {
        self.0.take().into_iter().flatten().map(|(_, peer)| *peer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_takes_no_more_than_it_says() {
        assert!(size_of::<Peer>() <= 128, "{}", size_of::<Peer>());
        let mut known = KnownPeers::default();
        let addr = |i: u8| PeerHandle::from(([10, 0, 0, i], 6881));
        assert!(known.len() == 0 && known.get(&addr(1)).is_none() && known.iter().next().is_none());
        assert!(known.remove(&addr(1)).is_none() && known.0.get().is_none(), "nobody: no table");
        for i in 0..40 {
            known.entry(addr(i)).or_insert_with(|| Box::new(Peer::new_with_outgoing_address(addr(i))));
        }
        assert_eq!((known.len(), known.iter().count(), known.iter_mut().count()), (40, 40, 40));
        assert!(known.contains_key(&addr(7)) && known.get_mut(&addr(7)).is_some());
        assert!(known.remove_if(&addr(7), |_| false).is_none());
        assert!(known.remove_if(&addr(7), |p| p.addr == addr(7)).is_some());
        assert_eq!(known.drain().count(), 39);
        assert_eq!(known.len(), 0);
    }
}
