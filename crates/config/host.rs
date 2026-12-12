// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Environment;
use std::{env, ffi::OsStr, fmt, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidEnvironment;

impl fmt::Display for InvalidEnvironment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ARKSYNC_ENV must be unset or set to 'development'")
    }
}

impl std::error::Error for InvalidEnvironment {}

impl Environment {
    /// Resolve ARKSYNC_ENV once per process, independently of the Cargo build profile.
    pub fn current() -> Result<Self, InvalidEnvironment> {
        static CURRENT: LazyLock<Result<Environment, InvalidEnvironment>> =
            LazyLock::new(|| Environment::select(env::var_os("ARKSYNC_ENV").as_deref()));
        *CURRENT
    }

    fn select(value: Option<&OsStr>) -> Result<Self, InvalidEnvironment> {
        match value {
            None => Ok(Self::default()),
            Some(name) if name == "development" => Ok(Self::Development),
            Some(_) => Err(InvalidEnvironment),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn development_is_the_default_and_only_supported_environment() {
        assert_eq!(Environment::select(None), Ok(Environment::Development));
        assert_eq!(
            Environment::select(Some(OsStr::new("development"))),
            Ok(Environment::Development)
        );
        for name in ["", "production", "developmnt"] {
            assert_eq!(
                Environment::select(Some(OsStr::new(name))),
                Err(InvalidEnvironment)
            );
        }
    }
}
