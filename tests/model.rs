//! Contract model for ensemble: keyed routing, weights and mailbox-aware
//! balancing over a group.
//!
//! Models the design constraints in README.md: keyed routing, typed
//! pub/sub, group membership, weighted routing, mailbox-aware balancing
//! and registries. Routing is deterministic for a key while a member is
//! eligible; a slow consumer (full mailbox) is skipped; stale routes fail
//! closed instead of routing to a departed member.
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq, Clone)]
struct Member {
    id: u64,
    weight: u64,
    mailbox: usize,
    alive: bool,
}

/// A group: the registry of members. Routing only ever considers members
/// present in the registry (stale routes fail closed).
struct Group {
    members: BTreeMap<u64, Member>,
    mailbox_high_water: usize,
}

impl Group {
    fn join(&mut self, id: u64, weight: u64) {
        self.members.insert(id, Member { id, weight, mailbox: 0, alive: true });
    }
    fn leave(&mut self, id: u64) {
        if let Some(m) = self.members.get_mut(&id) {
            m.alive = false;
            m.mailbox = 0;
        }
    }
    fn deliver(&mut self, id: u64) {
        if let Some(m) = self.members.get_mut(&id) {
            m.mailbox += 1;
        }
    }

    /// Eligible members: in the registry, alive, and under the mailbox
    /// high-water mark.
    fn eligible(&self) -> Vec<&Member> {
        self.members.values().filter(|m| m.alive && m.mailbox < self.mailbox_high_water).collect()
    }

    /// Keyed routing: deterministic for a key while eligibility is stable.
    /// Slow consumers are skipped; a group with no eligible members routes
    /// nowhere (None), never to a stale or saturated member.
    fn route(&self, key: &str) -> Option<u64> {
        let eligible = self.eligible();
        if eligible.is_empty() {
            return None;
        }
        // Deterministic selection from the eligible set.
        let mut h: u64 = 0xcbf29ce484222325;
        for b in key.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let idx = (h % eligible.len() as u64) as usize;
        Some(eligible[idx].id)
    }

    /// Weighted routing among eligible members: a heavier member receives
    /// proportionally more keys, a saturated member receives none.
    fn route_weighted(&self, key: &str) -> Option<u64> {
        let eligible = self.eligible();
        let total: u64 = eligible.iter().map(|m| m.weight).sum();
        if total == 0 {
            return None;
        }
        let mut h: u64 = 0xcbf29ce484222325;
        for b in key.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let mut pick = h % total;
        for m in eligible {
            if pick < m.weight {
                return Some(m.id);
            }
            pick -= m.weight;
        }
        unreachable!("total weight covers the pick")
    }
}

fn group() -> Group {
    Group { members: BTreeMap::new(), mailbox_high_water: 3 }
}

#[test]
fn keyed_routing_is_deterministic_and_stable() {
    let mut g = group();
    g.join(1, 1);
    g.join(2, 1);
    let a = g.route("order-42");
    let b = g.route("order-42");
    assert_eq!(a, b); // same key, same member, while eligibility is stable
    assert!(a.is_some());
    // A departed member never receives a stale route.
    g.leave(a.unwrap());
    for key in ["order-1", "order-2", "order-42", "other"] {
        if let Some(r) = g.route(key) {
            assert_ne!(r, a.unwrap());
        }
    }
}

#[test]
fn slow_consumers_are_skipped_by_mailbox_aware_balancing() {
    let mut g = group();
    g.join(1, 1);
    g.join(2, 1);
    // Saturate member 1: it hits the high-water mark and is skipped.
    g.deliver(1);
    g.deliver(1);
    g.deliver(1);
    for key in ["a", "b", "c", "d", "e"] {
        assert_eq!(g.route(key), Some(2));
    }
    // Draining member 1 below the mark makes it eligible again.
    g.members.get_mut(&1).unwrap().mailbox = 0;
    let routed: Vec<u64> = ["a", "b", "c", "d", "e", "f"].iter().filter_map(|k| g.route(k)).collect();
    assert!(routed.contains(&1) && routed.contains(&2));
}

#[test]
fn weights_route_proportionally_and_an_empty_group_routes_nowhere() {
    let mut g = group();
    g.join(1, 9);
    g.join(2, 1);
    // Heavy member dominates the weighted distribution over many keys.
    let hits: BTreeMap<u64, usize> = (0..1000).map(|i| g.route_weighted(&i.to_string()).unwrap()).fold(
        BTreeMap::new(),
        |mut acc, id| { *acc.entry(id).or_insert(0) += 1; acc },
    );
    assert!(hits[&1] > hits[&2] * 4, "heavy member should dominate: {hits:?}");

    // Weighted routing respects the high-water mark too.
    g.deliver(1);
    g.deliver(1);
    g.deliver(1);
    for i in 0..100 {
        assert_eq!(g.route_weighted(&i.to_string()), Some(2));
    }

    // Empty group: no eligible members, no route.
    let empty = group();
    assert_eq!(empty.route("x"), None);
    assert_eq!(empty.route_weighted("x"), None);
}