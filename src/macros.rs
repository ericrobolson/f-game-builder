macro_rules! id_type {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(pub u128);
        impl $name {
            pub fn inner(&self) -> u128 {
                self.0
            }
        }
    };
}
