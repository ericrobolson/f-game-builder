use super::*;
use std::collections::HashMap;

id_type!(ComponentId);

/// Represents a component definition.
#[derive(Clone, PartialEq, Debug)]
pub struct Component {
    /// The id of the struct
    pub id: ComponentId,
    /// The fields of the struct
    pub fields: HashMap<PropertyId, FieldType>,
}
impl Component {
    /// Creates a new struct.
    pub fn new(name: &str) -> Self {
        Self {
            id: name.into(),
            fields: HashMap::new(),
        }
    }
}
