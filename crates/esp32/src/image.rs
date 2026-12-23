// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use esp_idf_part::{PartitionTable, Type};
use espflash::{
    flasher::{FlashData, FlashSettings},
    image_format::{
        idf::{check_idf_bootloader, IdfBootloaderFormat},
        Metadata,
    },
};
use eyre::{ensure, eyre, Result, WrapErr};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use crate::profile::{Profile, SECTOR};

pub struct Firmware {
    pub path: PathBuf,
    pub elf: bool,
    pub profile: Profile,
}

impl Firmware {
    fn magic(path: &Path) -> Result<[u8; 4]> {
        let mut bytes = [0; 4];
        File::open(path)?.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    pub fn candidate(path: &Path) -> bool {
        path.is_file()
            && match path.extension() {
                Some(ext) => ext.eq_ignore_ascii_case("elf") || ext.eq_ignore_ascii_case("bin"),
                None => Self::magic(path).is_ok_and(|magic| magic == *b"\x7fELF"),
            }
    }

    pub fn open(path: PathBuf) -> Result<Self> {
        ensure!(path.is_file(), "Select a firmware file");
        let magic = Self::magic(&path)?;
        let elf = magic == *b"\x7fELF";
        ensure!(
            elf || matches!(magic[0], 0xe9 | 0xff),
            "Expected an ESP ELF or merged BIN"
        );
        let profile = Profile::load(&path)?;
        Ok(Self { path, elf, profile })
    }

    pub fn prepare(&self) -> Result<Image> {
        self.profile.validate(self.elf)?;
        if !self.elf {
            ensure!(
                fs::metadata(&self.path)?.len() <= u64::from(self.profile.flash_size.size()),
                "Image larger than flash"
            );
        }
        let input = fs::read(&self.path)?;
        let bytes = if self.elf { self.merge(input)? } else { input };
        Image::validate(bytes, &self.profile)
    }

    fn merge(&self, elf: Vec<u8>) -> Result<Vec<u8>> {
        let p = &self.profile;
        check_idf_bootloader(&elf).map_err(|e| eyre!("{e}"))?;
        if let Some(chip) = Metadata::from_bytes(Some(&elf)).chip_name() {
            ensure!(
                chip == p.chip.to_string(),
                "ELF targets {chip}, profile specifies {}",
                p.chip
            );
        }
        let base = self.path.parent().unwrap();
        let boot = p.bootloader.as_ref().map(|path| base.join(path));
        let table = p.partition_table.as_ref().map(|path| base.join(path));
        // espflash patches the custom bootloader header and the appended digest in place.
        // Check the segment bounds before handing it a user-supplied file.
        if let Some(path) = &boot {
            let bytes = fs::read(path).wrap_err_with(|| format!("Reading {}", path.display()))?;
            check_image(&bytes, p, false).wrap_err("Invalid custom bootloader")?;
            ensure!(
                bytes[23] == 1,
                "Custom bootloader needs an appended SHA-256 digest"
            );
        }
        if let Some(path) = &table {
            let raw = fs::read(path).wrap_err_with(|| format!("Reading {}", path.display()))?;
            ensure!(raw.len() >= 2, "Empty partition table");
            validate_layout(&PartitionTable::try_from(raw)?, p)?;
        }
        let data = FlashData::new(
            FlashSettings::new(None, Some(p.flash_size), None),
            0,
            None,
            p.chip,
            p.chip.default_xtal_frequency(),
        );
        let format = IdfBootloaderFormat::new(
            &elf,
            &data,
            table.as_deref(),
            boot.as_deref(),
            Some(p.table_offset),
            p.app_partition.as_deref(),
        )?;
        let mut merged = Vec::new();
        for segment in format.flash_segments() {
            let start = segment.addr as usize;
            ensure!(start >= merged.len(), "Overlapping segments at {start:#x}");
            ensure!(
                start + segment.data.len() <= p.flash_size.size() as usize,
                "Segment exceeds flash"
            );
            merged.resize(start, 0xff);
            merged.extend_from_slice(&segment.data);
        }
        Ok(merged)
    }

    pub fn export(&self, output: Option<PathBuf>) -> Result<PathBuf> {
        ensure!(
            self.elf,
            "A BIN is already merged. Select an ELF to build a new image"
        );
        let path = output.unwrap_or_else(|| self.path.with_extension("merged.bin"));
        ensure!(path.file_name().is_some(), "Specify a BIN filename");
        ensure!(
            !Profile::path(&path).try_exists()?,
            "Output already has a profile. Choose another filename"
        );
        let image = self.prepare()?;
        let mut tmp = NamedTempFile::new_in(path.parent().unwrap())?;
        tmp.write_all(&image.bytes)?;
        tmp.persist_noclobber(&path)
            .wrap_err_with(|| format!("Cannot create {} (never overwrites)", path.display()))?;
        let profile = Profile {
            bootloader: None,
            partition_table: None,
            ..self.profile.clone()
        };
        if profile != Profile::default() {
            profile
                .save(&path)
                .wrap_err("BIN created but failed to save its profile")?;
        }
        Ok(path)
    }
}

pub struct Image {
    pub bytes: Vec<u8>,
    pub app_offset: u32,
    pub min_revision: u16,
}

impl Image {
    // All supported images are full images starting at zero, including any leading padding.
    // Validate the same bytes for imported BINs and images assembled from ELFs.
    fn validate(bytes: Vec<u8>, p: &Profile) -> Result<Self> {
        ensure!(
            bytes.len() <= p.flash_size.size() as usize,
            "Image larger than flash"
        );
        let table = p.table_offset as usize;
        let boot = bytes
            .get(p.chip.boot_address() as usize..table)
            .ok_or_else(|| eyre!("Missing bootloader. Supply an ELF or a merged BIN"))?;
        check_image(boot, p, false).wrap_err("Invalid bootloader")?;
        ensure!(
            boot[3] >> 4 == p.flash_size.encode_flash_size()?,
            "Bootloader flash size differs from profile"
        );
        let raw = bytes
            .get(table..table + SECTOR as usize)
            .ok_or_else(|| eyre!("Missing partition table"))?;
        let partitions =
            PartitionTable::try_from_bytes(raw).wrap_err("Invalid embedded partition table")?;
        validate_layout(&partitions, p)?;
        let app = match &p.app_partition {
            Some(name) => partitions.find(name),
            None => partitions
                .find("factory")
                .or_else(|| partitions.find_by_type(Type::App)),
        }
        .filter(|part| part.ty() == Type::App)
        .ok_or_else(|| eyre!("No matching application partition"))?;
        let app_offset = app.offset();
        let data = bytes
            .get(app_offset as usize..)
            .ok_or_else(|| eyre!("Missing application"))?;
        let data = &data[..data.len().min(app.size() as usize)];
        check_image(data, p, true)
            .wrap_err_with(|| format!("Invalid application at {app_offset:#x}"))?;
        let revision = |h: &[u8]| u16::from_le_bytes([h[15], h[16]]);
        let min_revision = revision(boot).max(revision(data));
        Ok(Self {
            bytes,
            app_offset,
            min_revision,
        })
    }

    pub fn summary(&self, p: &Profile) -> String {
        format!(
            "{} · {} · {} bytes @ 0x0 · boot {:#x} · table {:#x} · app {:#x}",
            p.chip,
            p.flash_size,
            self.bytes.len(),
            p.chip.boot_address(),
            p.table_offset,
            self.app_offset
        )
    }
}

fn validate_layout(table: &PartitionTable, p: &Profile) -> Result<()> {
    for part in table.partitions() {
        ensure!(
            part.offset() >= p.table_offset + SECTOR
                && part
                    .offset()
                    .checked_add(part.size())
                    .is_some_and(|end| end <= p.flash_size.size()),
            "Partition {} overlaps the boot area or exceeds flash",
            part.name()
        );
    }
    Ok(())
}

// ESP-IDF image format: 24-byte header, length-prefixed segments, aligned XOR checksum,
// then an optional SHA-256 digest. Check each range before indexing untrusted input.
fn check_image(data: &[u8], p: &Profile, app: bool) -> Result<()> {
    ensure!(
        data.len() >= 24 && data[0] == 0xe9 && (1..=16).contains(&data[1]),
        "Invalid ESP header"
    );
    ensure!(
        u16::from_le_bytes([data[12], data[13]]) == p.chip.id(),
        "Image does not target {}",
        p.chip
    );
    let descriptor = data.get(32..36) == Some(&0xabcd5432_u32.to_le_bytes());
    ensure!(
        descriptor == app,
        "Expected a {} image",
        if app {
            "firmware application"
        } else {
            "bootloader"
        }
    );
    let mut pos = 24;
    let mut checksum = 0xef;
    for _ in 0..data[1] {
        let len = data
            .get(pos + 4..pos + 8)
            .ok_or_else(|| eyre!("Missing segment length"))?;
        let len = u32::from_le_bytes(len.try_into()?) as usize;
        pos += 8;
        let segment = data
            .get(pos..)
            .and_then(|b| b.get(..len))
            .ok_or_else(|| eyre!("Truncated segment"))?;
        checksum = segment.iter().fold(checksum, |sum, x| sum ^ x);
        pos += len;
    }
    let end = (pos + 1).next_multiple_of(16);
    ensure!(
        data.get(end - 1) == Some(&checksum),
        "Bad ESP image checksum"
    );
    ensure!(data[23] <= 1, "Invalid digest flag");
    if data[23] == 1 {
        ensure!(
            data.get(end..end + 32) == Some(Sha256::digest(&data[..end]).as_slice()),
            "Bad ESP image SHA-256"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn component(app: bool) -> Vec<u8> {
        let mut bytes = vec![0; 48];
        bytes[..4].copy_from_slice(&[0xe9, 1, 2, 0x30]);
        bytes[12] = 9;
        bytes[23] = 1;
        bytes[28] = 4;
        if app {
            bytes[32..36].copy_from_slice(&0xabcd5432_u32.to_le_bytes());
        }
        bytes[47] = bytes[32..36].iter().fold(0xef, |sum, x| sum ^ x);
        bytes.extend_from_slice(&Sha256::digest(&bytes));
        bytes
    }

    fn merged() -> Vec<u8> {
        let mut bytes = component(false);
        bytes.resize(0x8000, 0xff);
        let table = PartitionTable::try_from_str("factory,app,factory,0x10000,1M,\n").unwrap();
        bytes.extend_from_slice(&table.to_bin().unwrap());
        bytes.resize(0x10000, 0xff);
        bytes.extend_from_slice(&component(true));
        bytes
    }

    #[test]
    fn checks_bootloader_partition_table_and_application() -> Result<()> {
        let p = Profile::default();
        let data = merged();
        assert_eq!(Image::validate(data.clone(), &p)?.app_offset, 0x10000);
        for index in [
            0,
            3,
            12,
            31,
            47,
            48,
            0x8000,
            0x10000,
            0x10020,
            data.len() - 1,
        ] {
            let mut broken = data.clone();
            broken[index] ^= 0x80;
            assert!(
                Image::validate(broken, &p).is_err(),
                "corruption at {index:#x}"
            );
        }
        for len in [0, 2, 0x8000, 0x9000, 0x10000, data.len() - 1] {
            assert!(Image::validate(data[..len].to_vec(), &p).is_err());
        }
        assert!(Image::validate(component(true), &p).is_err());
        Ok(())
    }

    #[test]
    fn rejects_layout_outside_flash_and_wrong_app_label() -> Result<()> {
        let mut p = Profile::default();
        for csv in [
            "factory,app,factory,0x800000,1M,\n",
            "nvs,data,nvs,0x8000,4K,\nfactory,app,factory,0x10000,1M,\n",
        ] {
            let table = PartitionTable::try_from_str(csv)?;
            assert!(validate_layout(&table, &p).is_err());
        }
        p.app_partition = Some("missing".into());
        assert!(Image::validate(merged(), &p).is_err());
        Ok(())
    }
}
