#[cfg(test)]
mod tests;

use url::Url;

const BASE: &str = "https://github.com/always0537/alweice-ml";

/// `None` until there is a key to sign releases with.
const PUBLIC_KEY: Option<[u8; 32]> = None;

/// The public half of a test key whose private half is public too: it is
/// written in the tests. A release must never accept it.
#[cfg(any(test, feature = "test-source"))]
const TEST_PUBLIC_KEY: [u8; 32] = [
    234, 74, 108, 99, 226, 156, 82, 10, 190, 245, 80, 123, 19, 46, 197, 249, 149, 71, 118, 174,
    190, 190, 123, 146, 66, 30, 234, 105, 20, 70, 210, 44,
];

/// Where updates come from, and the key that signs them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub base: Url,
    pub public_key: Option<[u8; 32]>,
}

impl Source {
    pub fn current() -> Self {
        #[cfg(feature = "test-source")]
        let source = Self::with_test_url(std::env::var("ALWEICE_ML_UPDATE_URL").ok().as_deref());
        #[cfg(not(feature = "test-source"))]
        let source = Self::release();
        source
    }

    fn release() -> Self {
        Self {
            base: Url::parse(BASE).expect("the address is a constant"),
            public_key: PUBLIC_KEY,
        }
    }

    #[cfg(feature = "test-source")]
    fn with_test_url(url: Option<&str>) -> Self {
        match url.and_then(|url| Url::parse(url).ok()) {
            Some(base) => Self {
                base,
                public_key: Some(TEST_PUBLIC_KEY),
            },
            None => Self::release(),
        }
    }
}
