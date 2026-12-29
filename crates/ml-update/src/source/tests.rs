use ed25519_dalek::SigningKey;

use super::{Source, TEST_PUBLIC_KEY};

fn assert_is_the_release(source: &Source) {
    assert_eq!(
        source.base.as_str(),
        "https://github.com/always0537/alweice-ml"
    );
    assert_ne!(source.public_key, Some(TEST_PUBLIC_KEY));
}

#[cfg(not(feature = "test-source"))]
#[test]
fn a_normal_build_uses_the_release() {
    assert_is_the_release(&Source::current());
}

#[cfg(feature = "test-source")]
#[test]
fn a_test_build_uses_the_release_without_an_address() {
    for url in [None, Some(""), Some("not an address")] {
        assert_is_the_release(&Source::with_test_url(url));
    }
}

#[cfg(feature = "test-source")]
#[test]
fn a_test_build_uses_the_given_address_and_the_test_key() {
    let source = Source::with_test_url(Some("http://127.0.0.1:8000/updates"));

    assert_eq!(source.base.as_str(), "http://127.0.0.1:8000/updates");
    assert_eq!(source.public_key, Some(TEST_PUBLIC_KEY));
}

#[test]
fn the_test_keys_are_a_pair() {
    // A public test key, not a secret.
    let key = SigningKey::from_bytes(&[7; 32]);

    assert_eq!(key.verifying_key().to_bytes(), TEST_PUBLIC_KEY);
}
