//! Identity and bounded allocation of live work indicators. Lane zero is reserved
//! for the only executor that may borrow the Windows mouse/keyboard.
pub const MAX_WORKERS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Checking,
    Queued,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub flight: u64,
    pub sequence: u64,
    pub stage: Stage,
}

#[derive(Default)]
pub struct Book([Option<Key>; MAX_WORKERS]);

impl Book {
    pub fn show(&mut self, key: Key) -> Option<u8> {
        let i = self.0.iter().position(|v| *v == Some(key))
            .or_else(|| self.0.iter().position(Option::is_none))?;
        self.0[i] = Some(key);
        Some(i as u8 + 1)
    }

    pub fn retain(&mut self, mut keep: impl FnMut(Key) -> bool) -> Vec<u8> {
        let mut released = Vec::new();
        for (i, slot) in self.0.iter_mut().enumerate() {
            if slot.is_some_and(|key| !keep(key)) {
                *slot = None;
                released.push(i as u8 + 1);
            }
        }
        released
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(flight: u64, sequence: u64, stage: Stage) -> Key {
        Key { flight, sequence, stage }
    }

    #[test]
    fn distinct_workers_are_bounded_and_never_own_the_real_pointer() {
        let mut b = Book::default();
        for i in 0..MAX_WORKERS {
            assert_eq!(b.show(key(1, i as u64, Stage::Checking)), Some(i as u8 + 1));
        }
        assert_eq!(b.show(key(1, 2, Stage::Checking)), Some(3));
        assert_eq!(b.show(key(2, 0, Stage::Queued)), None);
        assert_eq!(b.retain(|k| k.sequence != 2), vec![3]);
        assert_eq!(b.show(key(2, 0, Stage::Queued)), Some(3));
    }

    #[test]
    fn stale_results_cannot_remove_a_reused_lane() {
        let old = key(1, 0, Stage::Checking);
        let new = key(2, 0, Stage::Checking);
        let mut b = Book::default();
        assert_eq!(b.show(old), Some(1));
        assert_eq!(b.retain(|k| k != old), vec![1]);
        assert_eq!(b.show(new), Some(1));
        assert!(b.retain(|k| k != old).is_empty());
        assert_eq!(b.retain(|_| false), vec![1]);
    }

    #[test]
    fn queue_and_checks_have_distinct_identity_even_for_same_flight() {
        let mut b = Book::default();
        assert_eq!(b.show(key(7, 1, Stage::Checking)), Some(1));
        assert_eq!(b.show(key(7, 1, Stage::Queued)), Some(2));
        assert_eq!(b.retain(|k| k.stage == Stage::Queued), vec![1]);
        assert_eq!(b.retain(|k| k.flight != 7), vec![2]);
    }
}
