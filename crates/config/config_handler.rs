// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Environment;
#[cfg(feature = "std")]
use std::{ops::Deref, sync::OnceLock};

pub struct ConfigHandler<T> {
    development: fn() -> T,
    #[cfg(feature = "std")]
    current: OnceLock<T>,
}

impl<T> ConfigHandler<T> {
    pub const fn new(development: fn() -> T) -> Self {
        Self {
            development,
            #[cfg(feature = "std")]
            current: OnceLock::new(),
        }
    }

    pub fn for_env(&self, environment: Environment) -> T {
        match environment {
            Environment::Development => (self.development)(),
        }
    }

    /// Supply settings before the first call to `load` or access through `Deref`.
    /// Returns the supplied value unchanged if settings were already initialized.
    #[cfg(feature = "std")]
    pub fn init(&self, config: T) -> Result<(), T> {
        self.current.set(config)
    }

    /// Validate the process environment and use its defaults only if no settings were supplied.
    #[cfg(feature = "std")]
    pub fn load(&self) -> Result<&T, crate::InvalidEnvironment> {
        let environment = Environment::current()?;
        Ok(self.current.get_or_init(|| self.for_env(environment)))
    }
}

#[cfg(feature = "std")]
impl<T> Deref for ConfigHandler<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.load().expect("invalid ARKSYNC_ENV")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_crate_supplies_its_own_settings() {
        let database = ConfigHandler::new(|| 5433);
        let hub = ConfigHandler::new(|| "local-hub");
        let environment = Environment::default();
        assert_eq!(database.for_env(environment), 5433);
        assert_eq!(hub.for_env(environment), "local-hub");
    }

    #[cfg(feature = "std")]
    #[test]
    fn explicit_settings_skip_the_default_constructor() {
        let config = ConfigHandler::<u16>::new(|| panic!("unexpected default configuration"));
        assert_eq!(config.init(6543), Ok(()));
        assert_eq!(*config.load().unwrap(), 6543);
        assert_eq!(config.init(7654), Err(7654));
        assert_eq!(*config, 6543);
    }

    #[cfg(feature = "std")]
    #[test]
    fn first_read_prevents_late_initialization() {
        let config = ConfigHandler::new(|| 5433);
        assert_eq!(*config, 5433);
        assert_eq!(config.init(6543), Err(6543));
        assert_eq!(*config.load().unwrap(), 5433);
    }

    #[cfg(feature = "std")]
    #[test]
    fn repeated_access_reuses_the_loaded_settings() {
        use core::sync::atomic::{AtomicUsize, Ordering};
        static LOADS: AtomicUsize = AtomicUsize::new(0);
        let config = ConfigHandler::new(|| LOADS.fetch_add(1, Ordering::Relaxed));
        assert_eq!(*config.load().unwrap(), 0);
        assert_eq!(*config, 0);
        assert_eq!(LOADS.load(Ordering::Relaxed), 1);
    }
}
