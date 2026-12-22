use super::*;
use std::collections::HashMap;

id_type!(StructId);
id_type!(PropertyId);

/// Represents a struct definition.
#[derive(Clone, PartialEq, Debug)]
pub struct Struct {
    /// The id of the struct
    id: StructId,
    /// The fields of the struct
    fields: HashMap<PropertyId, PrimitiveType>,
}
impl Struct {
    /// Creates a new struct.
    pub fn new(name: &str) -> Self {
        Self {
            id: name.into(),
            fields: HashMap::new(),
        }
    }

    /// The id of the struct.
    pub fn id(&self) -> StructId {
        self.id.clone()
    }

    /// The fields of the struct.
    pub fn fields(&self) -> &HashMap<PropertyId, PrimitiveType> {
        &self.fields
    }

    /// Adds a field to the struct
    pub fn add_field(&mut self, name: &str, ty: PrimitiveType) -> Result<(), String> {
        match self.fields.insert(name.into(), ty) {
            Some(_) => todo!("Had a existing name, need to figure out better error handling"),
            None => Ok(()),
        }
    }
}
