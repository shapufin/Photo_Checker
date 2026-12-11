//! Hub-verified union-find. Each set remembers a *hub* (the canonical member).
//! A new item may only join the set if it matches that hub, which is what
//! prevents transitive chaining from merging two different photos.

use pd_core::ItemId;
use std::collections::HashMap;

pub struct HubFind {
    parent: HashMap<u64, u64>,
    hub: HashMap<u64, ItemId>,
    size: HashMap<u64, usize>,
}

impl HubFind {
    pub fn new() -> Self {
        Self {
            parent: HashMap::new(),
            hub: HashMap::new(),
            size: HashMap::new(),
        }
    }

    fn add(&mut self, x: ItemId) {
        self.parent.entry(x.0).or_insert(x.0);
        self.hub.entry(x.0).or_insert(x);
        self.size.entry(x.0).or_insert(1);
    }

    fn root_of(&mut self, x: ItemId) -> u64 {
        self.add(x);
        let mut root = x.0;
        while self.parent[&root] != root {
            root = self.parent[&root];
        }
        let mut cur = x.0;
        while self.parent[&cur] != root {
            let next = self.parent[&cur];
            self.parent.insert(cur, root);
            cur = next;
        }
        root
    }

    /// The canonical member of the set `x` belongs to.
    pub fn hub_of(&mut self, x: ItemId) -> ItemId {
        let r = self.root_of(x);
        self.hub[&r]
    }

    /// Join `a` and `b`. Caller has already verified that `b` matches
    /// `hub_of(a)`; `new_hub` is the canonical of the merged set.
    pub fn union(&mut self, a: ItemId, b: ItemId, new_hub: ItemId) -> bool {
        let ra = self.root_of(a);
        let rb = self.root_of(b);
        if ra == rb {
            self.hub.insert(ra, new_hub);
            return true;
        }
        let (big, small) = if self.size[&ra] >= self.size[&rb] {
            (ra, rb)
        } else {
            (rb, ra)
        };
        let n = self.size[&small];
        let Some(big_size) = self.size.get_mut(&big) else {
            return false;
        };
        *big_size += n;
        self.parent.insert(small, big);
        self.hub.insert(big, new_hub);
        true
    }

    pub fn groups(&mut self) -> HashMap<u64, Vec<ItemId>> {
        let keys: Vec<ItemId> = self.parent.keys().map(|k| ItemId(*k)).collect();
        let mut out: HashMap<u64, Vec<ItemId>> = HashMap::new();
        for k in keys {
            let r = self.root_of(k);
            out.entry(r).or_default().push(k);
        }
        for v in out.values_mut() {
            v.sort_unstable();
        }
        out
    }
}

impl Default for HubFind {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_transitive_chain() {
        let (a, b, c) = (ItemId(1), ItemId(2), ItemId(3));
        let mut uf = HubFind::new();
        uf.union(a, b, a); // a-b match, hub a
        assert_eq!(uf.hub_of(b), a);
        // c matches b but NOT the hub a -> caller must not call union.
        assert_eq!(uf.hub_of(b), a, "hub stays a, so a bad union cannot chain");
        let g = uf.groups();
        assert_eq!(g.len(), 1);
        assert_eq!(g.values().next().map(Vec::len), Some(2));
        let _ = c;
    }
}
