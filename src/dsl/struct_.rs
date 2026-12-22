use super::*;
use std::collections::HashMap;

id_type!(StructId);

/// Represents a struct definition.
#[derive(Clone, PartialEq, Debug)]
pub struct Struct {
    /// The id of the struct
    pub id: StructId,
    /// The fields of the struct
    pub fields: HashMap<String, PrimitiveType>,
}
