use super::*;
use std::collections::HashSet;

id_type!(SystemId);

#[derive(Debug, Clone, PartialEq)]
pub struct System {
    /// The id of the system
    pub id: SystemId,
    /// The components that are read in this system
    pub reads: HashSet<ComponentId>,
    /// The components that are written in this system
    pub writes: HashSet<ComponentId>,
    /// A description of the system
    pub description: String,
}
impl System {
    /// Whether the system can be parallelized with another system.
    pub fn can_parallelize(&self, other: &Self) -> bool {
        self.writes.is_disjoint(&other.writes)
            && self.writes.is_disjoint(&other.reads)
            && self.reads.is_disjoint(&other.writes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(id: u8, reads: &[u8], writes: &[u8]) -> System {
        System {
            description: "Blah".into(),
            id: SystemId([id; 32]),
            reads: reads.iter().map(|&id| ComponentId([id; 32])).collect(),
            writes: writes.iter().map(|&id| ComponentId([id; 32])).collect(),
        }
    }

    #[test]
    fn can_parallelize_returns_true_on_empty() {
        let a = system(1, &[], &[]);
        let b = system(2, &[], &[]);
        assert!(a.can_parallelize(&b));
    }

    #[test]
    fn can_parallelize_returns_true_if_only_reads_overlap() {
        let a = system(1, &[1, 2], &[3]);
        let b = system(2, &[2, 4], &[5]);
        assert!(a.can_parallelize(&b));
    }

    #[test]
    fn can_parallelize_returns_true_if_no_overlapping_reads_or_writes() {
        let a = system(1, &[1], &[2]);
        let b = system(2, &[3], &[4]);
        assert!(a.can_parallelize(&b));
    }

    #[test]
    fn can_parallelize_returns_false_if_writes_a_read() {
        let writer = system(1, &[], &[1]);
        let reader = system(2, &[1], &[]);
        assert!(!writer.can_parallelize(&reader));
        assert!(!reader.can_parallelize(&writer));
    }

    #[test]
    fn can_parallelize_returns_false_if_overlapping_writes() {
        let a = system(1, &[], &[1, 2]);
        let b = system(2, &[], &[2, 3]);
        assert!(!a.can_parallelize(&b));
    }
}
