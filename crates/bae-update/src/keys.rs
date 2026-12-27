//! The public keys of BAE's releases, as `cargo xtask update-key` prints them. The private ones
//! are with whoever publishes, never in this repository.

/// A package signed with any of these is BAE's. (Several, so that a key can be changed: the
/// new one goes into a release that the old one signs.) Without any BAE does not update itself.
const RELEASES: &[&str] = &[];

/// Those of the releases. A program that was built to try updating on releases of its own
/// (`BAE_UPDATE_KEY` set while it is compiled, never when it runs) has the key of these.
pub fn releases() -> Vec<[u8; 32]> {
    let other = option_env!("BAE_UPDATE_KEY");
    let keys = other.as_ref().map_or(RELEASES, std::slice::from_ref);
    let keys = keys
        .iter()
        .filter_map(|key| crate::signature::from_hex(key));
    keys.filter_map(|key| key.try_into().ok()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_key_is_one() {
        assert_eq!(
            super::releases().len(),
            super::RELEASES
                .len()
                .max(option_env!("BAE_UPDATE_KEY").iter().len())
        );
    }
}
