macro_rules! id_type {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(pub [u8; 32]);
        impl $name {
            /// Creates a new instance from sha-256 over string
            pub fn from_sha256_str(contents: &str) -> Self {
                use sha2::{Digest, Sha256};
                let id = Sha256::digest(contents.trim()).into();
                Self(id)
            }

            /// Creates a new instance from sha-256 over bytes
            pub fn from_sha256_bytes(contents: &[u8]) -> Self {
                use sha2::{Digest, Sha256};
                let id = Sha256::digest(contents).into();
                Self(id)
            }

            pub fn inner(&self) -> [u8; 32] {
                self.0
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self::from_sha256_str(s)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    id_type!(Testy);

    #[test]
    fn from_sha256_str_returns_type_and_trims_input() {
        let id: Testy = Testy::from_sha256_str("            abc  ");
        assert_eq!(
            id.inner(),
            [
                0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
                0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
                0xf2, 0x00, 0x15, 0xad
            ]
        );
    }

    #[test]
    fn from_sha256_bytes_returns_type() {
        let id: Testy = Testy::from_sha256_bytes(&[0x00, 0xff, 0x80]);
        assert_eq!(
            id.inner(),
            [
                0xf7, 0x42, 0xb9, 0x65, 0xf1, 0x56, 0xc1, 0x03, 0x74, 0xbc, 0x23, 0xae, 0xa9, 0x6e,
                0x3a, 0x8a, 0xff, 0x8f, 0xac, 0xd6, 0xfc, 0x07, 0x9d, 0xef, 0xea, 0xa3, 0x02, 0x19,
                0xad, 0x86, 0xf2, 0x11
            ]
        );
    }
}
