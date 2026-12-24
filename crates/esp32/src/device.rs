// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::sync::mpsc::{self, Receiver, Sender};

use espflash::{
    connection::Connection,
    flasher::{DeviceInfo, Flasher},
    target::ProgressCallbacks,
};
use eyre::{ensure, Result, WrapErr};
use serialport::{FlowControl, SerialPortType, UsbPortInfo};

use crate::{image::Image, profile::Profile};

#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub name: String,
    usb: UsbPortInfo,
}

impl Port {
    pub fn label(&self) -> String {
        let usb = &self.usb;
        format!(
            "{}  {}  {:04x}:{:04x}  {}",
            self.name,
            usb.product.as_deref().unwrap_or("Serial"),
            usb.vid,
            usb.pid,
            usb.serial_number.as_deref().unwrap_or("")
        )
    }

    fn connect(&self, baud: u32) -> Result<Flasher> {
        let serial = serialport::new(&self.name, 115_200)
            .flow_control(FlowControl::None)
            .open_native()
            .wrap_err_with(|| format!("Cannot open {}", self.name))?;
        let conn = Connection::new(
            serial,
            self.usb.clone(),
            Default::default(),
            Default::default(),
            baud,
        );
        // Detect the chip, use the RAM stub, verify the write and never skip it.
        Ok(Flasher::connect(conn, true, true, false, None, Some(baud))?)
    }
}

pub fn ports(manual: Option<&str>) -> Result<Vec<Port>> {
    let mut found = Vec::new();
    for info in serialport::available_ports()? {
        if cfg!(target_os = "macos") && info.port_name.starts_with("/dev/tty.") {
            continue;
        }
        if let SerialPortType::UsbPort(usb) = info.port_type {
            found.push(Port {
                name: info.port_name,
                usb,
            });
        }
    }
    if let Some(name) = manual.filter(|s| !found.iter().any(|p| p.name == *s)) {
        found.push(Port {
            name: name.into(),
            usb: UsbPortInfo {
                vid: 0,
                pid: 0,
                serial_number: None,
                manufacturer: None,
                product: None,
            },
        });
    }
    found.sort_by_key(|p| {
        (
            Some(p.name.as_str()) != manual,
            !matches!(p.usb.vid, 0x303a | 0x1a86 | 0x10c4 | 0x0403),
            p.name.clone(),
        )
    });
    Ok(found)
}

pub enum Update {
    Confirm {
        board: String,
        image: String,
        end: usize,
        answer: Sender<bool>,
    },
    Progress {
        label: String,
        percent: u16,
    },
    Done(Result<String>),
}

struct Progress {
    tx: Sender<Update>,
    blocks: usize,
}

impl Progress {
    fn report(&self, label: String, percent: u16) {
        let _ = self.tx.send(Update::Progress { label, percent });
    }
}

impl ProgressCallbacks for Progress {
    fn init(&mut self, _: u32, total: usize) {
        self.blocks = total;
        self.update(0);
    }
    fn update(&mut self, current: usize) {
        let percent = 100 * current / self.blocks.max(1);
        self.report(
            format!("Writing block {current}/{}", self.blocks),
            percent.min(100) as u16,
        );
    }
    fn verifying(&mut self) {
        self.report("Verifying flash".into(), 100);
    }
    fn finish(&mut self, _: bool) {
        self.report("Restarting board".into(), 100);
    }
}

fn describe(info: &DeviceInfo) -> String {
    let revision = info
        .revision
        .map(|(a, b)| format!(" v{a}.{b}"))
        .unwrap_or_default();
    format!(
        "{}{revision} · {} · MAC {}",
        info.chip,
        info.flash_size,
        info.mac_address.as_deref().unwrap_or("unknown")
    )
}

// This runs on the serial worker. Hold the same open device and immutable image
// until the user answers. A lost UI connection is always a cancellation.
fn confirm(info: &DeviceInfo, p: &Profile, image: &Image, tx: &Sender<Update>) -> Result<bool> {
    ensure!(
        info.chip == p.chip && info.flash_size == p.flash_size,
        "Found {}. Expected {} with {}",
        describe(info),
        p.chip,
        p.flash_size
    );
    if image.min_revision > 0 {
        ensure!(
            info.revision
                .is_some_and(|(a, b)| a * 100 + b >= image.min_revision.into()),
            "Image requires chip revision {} or higher",
            image.min_revision
        );
    }
    let (answer, response) = mpsc::channel();
    let review = Update::Confirm {
        board: describe(info),
        image: image.summary(p),
        end: image
            .bytes
            .len()
            .next_multiple_of(crate::profile::SECTOR as usize)
            - 1,
        answer,
    };
    Ok(tx.send(review).is_ok() && response.recv().unwrap_or(false))
}

trait Board {
    fn inspect(&mut self, writing: bool) -> Result<DeviceInfo>;
    fn reset(&mut self) -> Result<()>;
    fn write(&mut self, bytes: &[u8], progress: &mut dyn ProgressCallbacks) -> Result<()>;
}

impl Board for Flasher {
    fn inspect(&mut self, writing: bool) -> Result<DeviceInfo> {
        ensure!(
            !self.secure_download_mode(),
            "Secure download mode is unsupported"
        );
        // The original ESP32 lacks the GetSecurityInfo command.
        if writing && self.chip() != espflash::target::Chip::Esp32 {
            let security = self.security_info()?;
            ensure!(
                security.flags & 1 == 0 && security.flash_crypt_cnt.count_ones().is_multiple_of(2),
                "Plaintext images are unsupported with Secure Boot or flash encryption"
            );
        }
        Ok(self.device_info()?)
    }

    fn reset(&mut self) -> Result<()> {
        let chip = self.chip();
        let stub = !self.secure_download_mode();
        Ok(self.connection().reset_after(stub, chip)?)
    }

    fn write(&mut self, bytes: &[u8], progress: &mut dyn ProgressCallbacks) -> Result<()> {
        Ok(self.write_bin_to_flash(0, bytes, progress)?)
    }
}

fn operate(
    board: &mut impl Board,
    profile: &Profile,
    image: Option<Image>,
    tx: Sender<Update>,
) -> Result<String> {
    let info = match board.inspect(image.is_some()) {
        Ok(info) => info,
        Err(e) => {
            let _ = board.reset();
            return Err(e);
        }
    };
    let Some(image) = image else {
        board.reset()?;
        return Ok(describe(&info));
    };
    match confirm(&info, profile, &image, &tx) {
        Ok(true) => {}
        Ok(false) => {
            board.reset()?;
            return Ok("Cancelled. No flash write performed.".into());
        }
        Err(e) => {
            let _ = board.reset();
            return Err(e);
        }
    }
    // espflash verifies and resets the device on success.
    board.write(&image.bytes, &mut Progress { tx, blocks: 0 })?;
    Ok(format!(
        "Verified {} bytes. Board restarted.",
        image.bytes.len()
    ))
}

pub fn start(port: Port, profile: Profile, image: Option<Image>) -> Receiver<Update> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = port
            .connect(profile.baud)
            .and_then(|mut board| operate(&mut board, &profile, image, tx.clone()))
            .wrap_err_with(|| format!("Serial operation on {}", port.name));
        let _ = tx.send(Update::Done(result));
    });
    rx
}

#[cfg(test)]
mod tests {
    use std::{thread, time::Duration};

    use espflash::{flasher::FlashSize, target::Chip};

    use super::*;

    struct Fake {
        info: DeviceInfo,
        reset: bool,
        written: Vec<u8>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                info: DeviceInfo {
                    chip: Chip::Esp32s3,
                    revision: Some((0, 2)),
                    crystal_frequency: Chip::Esp32s3.default_xtal_frequency(),
                    flash_size: FlashSize::_8Mb,
                    features: vec![],
                    mac_address: Some("00:11:22:33:44:55".into()),
                },
                reset: false,
                written: vec![],
            }
        }
    }

    impl Board for Fake {
        fn inspect(&mut self, _: bool) -> Result<DeviceInfo> {
            Ok(self.info.clone())
        }
        fn reset(&mut self) -> Result<()> {
            self.reset = true;
            Ok(())
        }
        fn write(&mut self, bytes: &[u8], progress: &mut dyn ProgressCallbacks) -> Result<()> {
            assert!(self.written.is_empty());
            self.written.extend_from_slice(bytes);
            progress.init(0, 2);
            progress.update(1);
            progress.update(2);
            progress.verifying();
            progress.finish(false);
            Ok(())
        }
    }

    fn image() -> Image {
        Image {
            bytes: vec![0x42; 4097],
            app_offset: 0x10000,
            min_revision: 2,
        }
    }

    #[test]
    fn probe_mismatch_and_lost_interface_never_write() -> Result<()> {
        let p = Profile::default();
        let mut board = Fake::new();
        let (tx, rx) = mpsc::channel();
        assert!(operate(&mut board, &p, None, tx.clone())?.contains("00:11:22"));
        assert!(board.reset);
        for (chip, size, revision) in [
            (Chip::Esp32c3, FlashSize::_8Mb, 2),
            (Chip::Esp32s3, FlashSize::_4Mb, 2),
            (Chip::Esp32s3, FlashSize::_8Mb, 1),
        ] {
            board.reset = false;
            board.info.chip = chip;
            board.info.flash_size = size;
            board.info.revision = Some((0, revision));
            assert!(operate(&mut board, &p, Some(image()), tx.clone()).is_err());
            assert!(board.reset && board.written.is_empty());
        }
        assert!(rx.try_recv().is_err());
        drop(rx);
        board = Fake::new();
        operate(&mut board, &p, Some(image()), tx)?;
        assert!(board.reset && board.written.is_empty());
        Ok(())
    }

    #[test]
    fn confirmation_gates_the_transfer_and_progress_tracks_blocks() -> Result<()> {
        for decision in [None, Some(false), Some(true)] {
            let (tx, rx) = mpsc::channel();
            let worker = thread::spawn(move || {
                let mut board = Fake::new();
                operate(&mut board, &Profile::default(), Some(image()), tx).unwrap();
                board
            });
            let Update::Confirm {
                answer, end, board, ..
            } = rx.recv_timeout(Duration::from_secs(2))?
            else {
                panic!("no confirmation")
            };
            assert!(board.contains("esp32s3") && board.contains("8MB"));
            assert_eq!(end, 0x1fff);
            if let Some(write) = decision {
                answer.send(write)?;
            }
            drop(answer);
            let board = worker.join().unwrap();
            let progress: Vec<_> = rx
                .iter()
                .map(|event| match event {
                    Update::Progress { label, percent } => (label, percent),
                    _ => panic!("unexpected callback"),
                })
                .collect();
            if decision == Some(true) {
                assert_eq!(board.written, image().bytes);
                assert_eq!(
                    progress.iter().map(|(_, p)| *p).collect::<Vec<_>>(),
                    [0, 50, 100, 100, 100]
                );
                assert!(progress[3].0.starts_with("Verifying"));
            } else {
                assert!(board.reset && board.written.is_empty() && progress.is_empty());
            }
        }
        Ok(())
    }
}
