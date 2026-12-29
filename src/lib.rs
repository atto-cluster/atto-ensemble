//! ActorGroup candidates for stateless requests. Never use this to change exclusive ownership.
#[derive(Clone, Copy, Debug)]
pub struct Member {
    pub id: u64,
    pub region: u32,
    pub generation: u64,
    pub weight: u8,
    pub available: u32,
    pub healthy: bool,
    pub draining: bool,
}
impl Member {
    pub fn eligible(&self, generation: u64) -> bool {
        self.id != 0
            && self.generation == generation
            && generation != 0
            && self.healthy
            && !self.draining
            && self.available > 0
            && (1..=32).contains(&self.weight)
    }
}
fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
/// Weighted rendezvous with one virtual candidate per unit of weight.
/// Input order has no effect. A mailbox must still reserve before accepting.
pub fn choose<'a>(
    members: impl Iterator<Item = &'a Member>,
    key: u64,
    generation: u64,
) -> Option<&'a Member> {
    members.filter(|m| m.eligible(generation)).max_by_key(|m| {
        let score = (0..m.weight)
            .map(|replica| mix(key ^ mix(m.id) ^ mix(replica as u64)))
            .max()
            .unwrap();
        (score, m.id)
    })
}
#[test]
fn stable_and_weighted() {
    let a = Member {
        id: 1,
        region: 1,
        generation: 3,
        weight: 1,
        available: 1,
        healthy: true,
        draining: false,
    };
    let b = Member {
        id: 2,
        weight: 3,
        ..a
    };
    let mut count = 0;
    for key in 0..4096 {
        let winner = choose([&a, &b].into_iter(), key, 3).unwrap().id;
        assert_eq!(winner, choose([&b, &a].into_iter(), key, 3).unwrap().id);
        if winner == 2 {
            count += 1
        }
    }
    assert!((2800..3300).contains(&count));
    assert!(choose([&a].into_iter(), 1, 4).is_none());
    assert_eq!(
        choose([&a, &Member { available: 0, ..b }].into_iter(), 2, 3)
            .unwrap()
            .id,
        1
    );
}
