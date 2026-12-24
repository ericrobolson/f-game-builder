mod struct_;
mod system;

pub use struct_::*;
pub use system::*;

use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug)]
pub enum PrimitiveType {
    Struct(StructId),
    I64,
    I32,
    I8,
    U8,
    U32,
    U64,
    Bool,
    String,
    EntityId,
}

/// A data structure that can be attached to an entity.
pub struct Component;

id_type!(ComponentId);
id_type!(EntityId);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Dispatch(Vec<SystemId>);

pub struct World {
    pub systems: HashMap<SystemId, System>,
    pub system_dispatches: Vec<SystemId>,
}
impl World {
    /// Returns a list of all parallelized dispatches, batched up by ones that are safe to run in parallel.
    pub fn parallelized_dispatches(&self) -> Vec<Dispatch> {
        let mut output = Vec::new();
        let mut batch = Dispatch::default();

        for id in &self.system_dispatches {
            let Some(system) = self.systems.get(id) else {
                continue;
            };

            if batch
                .0
                .iter()
                .any(|other| !system.can_parallelize(&self.systems[other]))
            {
                output.push(std::mem::take(&mut batch));
            }
            batch.0.push(id.clone());
        }

        if !batch.0.is_empty() {
            output.push(batch);
        }
        output.dedup();
        output
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn no_known_systems_produce_no_batches() {
        let mut world = World {
            systems: HashMap::new(),
            system_dispatches: vec![],
        };
        assert!(world.parallelized_dispatches().is_empty());
        world.system_dispatches.push(SystemId([99; 32]));
        assert!(world.parallelized_dispatches().is_empty());
    }

    #[test]
    fn shared_reads_group_together_and_a_write_starts_a_new_batch() {
        let mut world = World {
            systems: HashMap::new(),
            system_dispatches: vec![
                SystemId([1; 32]),
                SystemId([99; 32]),
                SystemId([2; 32]),
                SystemId([3; 32]),
            ],
        };
        for id in 1..=3 {
            let mut system = System {
                description: "Blah".into(),
                id: SystemId([id; 32]),
                reads: HashSet::new(),
                writes: HashSet::new(),
            };
            if id == 3 {
                system.writes.insert(ComponentId([1; 32]));
            } else {
                system.reads.insert(ComponentId([1; 32]));
            }
            world.systems.insert(system.id.clone(), system);
        }
        assert_eq!(
            world.parallelized_dispatches(),
            vec![
                Dispatch(vec![SystemId([1; 32]), SystemId([2; 32])]),
                Dispatch(vec![SystemId([3; 32])])
            ]
        );
    }
}
