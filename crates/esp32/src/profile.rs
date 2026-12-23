// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

use espflash::{flasher::FlashSize, target::Chip};
use eyre::{ensure, Result, WrapErr};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

pub const DEFAULT_TABLE: u32 = 0x8000;
pub const SECTOR: u32 = 0x1000;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub chip: Chip,
    pub flash_size: FlashSize,
    pub baud: u32,
    pub table_offset: u32,
    pub bootloader: Option<PathBuf>,
    pub partition_table: Option<PathBuf>,
    pub app_partition: Option<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            chip: Chip::Esp32s3,
            flash_size: FlashSize::_8Mb,
            baud: 115_200,
            table_offset: DEFAULT_TABLE,
            bootloader: None,
            partition_table: None,
            app_partition: None,
        }
    }
}

impl Profile {
    pub fn path(input: &Path) -> PathBuf {
        let mut path = input.as_os_str().to_owned();
        path.push(".esp32.toml");
        path.into()
    }

    pub fn load(input: &Path) -> Result<Self> {
        let path = Self::path(input);
        match fs::read_to_string(&path) {
            Ok(raw) => toml::from_str(&raw).wrap_err_with(|| format!("Invalid {}", path.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).wrap_err_with(|| format!("Cannot read {}", path.display())),
        }
    }

    pub fn validate(&self, elf: bool) -> Result<()> {
        self.flash_size.encode_flash_size()?;
        ensure!(
            (115_200..=3_000_000).contains(&self.baud),
            "Baud must be 115200–3000000"
        );
        ensure!(
            self.table_offset.is_multiple_of(SECTOR)
                && self.table_offset > self.chip.boot_address()
                && self.table_offset <= self.flash_size.size() - SECTOR,
            "Table address must be sector-aligned and inside flash after the bootloader"
        );
        if elf && self.table_offset != DEFAULT_TABLE {
            ensure!(
                self.bootloader.is_some() && self.partition_table.is_some(),
                "Moving the table requires a matching custom bootloader and partition table"
            );
        }
        ensure!(
            elf || (self.bootloader.is_none() && self.partition_table.is_none()),
            "A merged BIN already contains its bootloader and table. Use an ELF to replace them"
        );
        Ok(())
    }

    pub fn save(&self, input: &Path) -> Result<PathBuf> {
        let path = Self::path(input);
        let mut tmp = NamedTempFile::new_in(path.parent().unwrap())?;
        tmp.write_all(toml::to_string_pretty(self)?.as_bytes())?;
        tmp.persist(&path)?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecars_are_per_file_and_invalid_profiles_fail_closed() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("plant.elf");
        let mut profile = Profile::load(&file)?;
        assert_eq!(profile, Profile::default());
        profile.baud = 460_800;
        profile.partition_table = Some("custom.csv".into());
        let path = profile.save(&file)?;
        assert_eq!(path, dir.path().join("plant.elf.esp32.toml"));
        assert_eq!(Profile::load(&file)?, profile);
        assert_eq!(
            Profile::load(&file.with_extension("bin"))?,
            Profile::default()
        );
        fs::write(&path, "table_offst = 0x9000")?;
        assert!(Profile::load(&file).is_err());
        fs::write(path, "table_offset = 0x9000")?;
        assert!(Profile::load(&file)?.validate(true).is_err());
        Ok(())
    }
}
