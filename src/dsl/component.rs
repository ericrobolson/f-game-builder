use super::*;
use std::collections::HashMap;

id_type!(ComponentId);

/// Represents a component definition.
#[derive(Clone, PartialEq, Debug)]
pub struct Component {
    /// The id of the struct
    id: ComponentId,
    /// The fields of the struct
    fields: HashMap<PropertyId, FieldType>,
}
impl Component {
    /// Creates a new struct.
    pub fn new(name: &str) -> Self {
        Self {
            id: name.into(),
            fields: HashMap::new(),
        }
    }

    /// The id of the struct.
    pub fn id(&self) -> ComponentId {
        self.id.clone()
    }

    /// The fields of the struct.
    pub fn fields(&self) -> &HashMap<PropertyId, FieldType> {
        &self.fields
    }

    /// Adds a field to the struct
    pub fn add_field(&mut self, name: &str, ty: FieldType) -> Result<(), String> {
        match self.fields.insert(name.into(), ty) {
            Some(_) => todo!("Had a existing name, need to figure out better error handling"),
            None => Ok(()),
        }
    }
}
