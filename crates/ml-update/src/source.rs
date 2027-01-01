#[cfg(test)]
mod tests;

use url::Url;

const BASE: &str = "https://github.com/always0537/alweice-ml";

const PUBLIC_KEY: Option<[u8; 32]> = Some([
    95, 0, 176, 95, 136, 23, 45, 237, 140, 55, 249, 7, 105, 110, 136, 228, 235, 23, 48, 211, 48,
    141, 13, 250, 1, 210, 176, 187, 157, 189, 225, 116,
]);

/// The public half of a test key whose private half is public too: it is
/// written in the tests. A release must never accept it.
#[cfg(any(test, feature = "test-source"))]
const TEST_PUBLIC_KEY: [u8; 32] = [
    234, 74, 108, 99, 226, 156, 82, 10, 190, 245, 80, 123, 19, 46, 197, 249, 149, 71, 118, 174,
    190, 190, 123, 146, 66, 30, 234, 105, 20, 70, 210, 44,
];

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
