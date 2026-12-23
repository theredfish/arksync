// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use eyre::Result;

use crate::profile::Profile;

#[derive(Clone, Copy)]
pub(super) enum Field {
    Chip,
    Size,
    Baud,
    TableAddress,
    App,
    Bootloader,
    Table,
}

impl Field {
    pub fn all(elf: bool) -> &'static [Self] {
        use Field::*;
        let fields = &[Chip, Size, Baud, TableAddress, App, Bootloader, Table];
        if elf {
            fields
        } else {
            &fields[..5]
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Chip => "Chip",
            Self::Size => "Flash size",
            Self::Baud => "Baud",
            Self::TableAddress => "Table address",
            Self::App => "App partition",
            Self::Bootloader => "Bootloader",
            Self::Table => "Partitions",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Chip => "ESP chip name, e.g. esp32s3",
            Self::Size => "Flash capacity, e.g. 4MB, 8MB or 16MB",
            Self::Baud => "Serial speed, e.g. 115200 or 460800",
            Self::TableAddress => "Decimal or hex. Must match the bootloader, usually 0x8000",
            Self::App => "Application label. Leave blank for factory or first app",
            Self::Bootloader => "Bootloader BIN relative to the ELF. Blank for bundled",
            Self::Table => "CSV or BIN relative to the ELF. Blank for default",
        }
    }

    pub fn value(self, p: &Profile) -> String {
        match self {
            Self::Chip => p.chip.to_string(),
            Self::Size => p.flash_size.to_string(),
            Self::Baud => p.baud.to_string(),
            Self::TableAddress => format!("{:#x}", p.table_offset),
            Self::App => p.app_partition.clone().unwrap_or_default(),
            Self::Bootloader => p
                .bootloader
                .as_deref()
                .map(|x| x.display().to_string())
                .unwrap_or_default(),
            Self::Table => p
                .partition_table
                .as_deref()
                .map(|x| x.display().to_string())
                .unwrap_or_default(),
        }
    }

    pub fn set(self, p: &mut Profile, value: &str) -> Result<()> {
        let optional = (!value.is_empty()).then_some(value);
        match self {
            Self::Chip => p.chip = value.to_ascii_lowercase().parse()?,
            Self::Size => p.flash_size = value.parse()?,
            Self::Baud => p.baud = value.parse()?,
            Self::TableAddress => {
                p.table_offset = match value.strip_prefix("0x") {
                    Some(hex) => u32::from_str_radix(hex, 16)?,
                    None => value.parse()?,
                }
            }
            Self::App => p.app_partition = optional.map(Into::into),
            Self::Bootloader => p.bootloader = optional.map(Into::into),
            Self::Table => p.partition_table = optional.map(Into::into),
        }
        Ok(())
    }
}
