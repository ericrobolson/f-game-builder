use super::*;
use std::collections::HashMap;

id_type!(StructId);

/// Represents a struct definition.
#[derive(Clone, PartialEq, Debug)]
pub struct Struct {
    /// The id of the struct
    pub id: StructId,
    /// The fields of the struct
    pub fields: HashMap<PropertyId, FieldType>,
}
impl Struct {
    /// Creates a new struct.
    pub fn new(name: &str) -> Self {
        Self {
            id: name.into(),
            fields: HashMap::new(),
        }
    }
}
