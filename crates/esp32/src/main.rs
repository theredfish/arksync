// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use eyre::Result;

mod device;
mod image;
mod profile;
mod ui;
use image::Firmware;

#[derive(Parser)]
#[command(
    name = "sk-esp32",
    about = "Open the ESP32 firmware manager. Only the interactive interface can write to a board.",
    args_conflicts_with_subcommands = true
)]
struct Cli {
    /// Preselect an ELF or merged BIN in the interface.
    #[arg(long)]
    file: Option<PathBuf>,
    /// Preselect a serial port (including unlisted adapters).
    #[arg(long)]
    port: Option<String>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// List USB serial candidates without resetting any devices.
    Ports,
    /// Validate an ELF or merged BIN and report its flash layout offline.
    Inspect { file: PathBuf },
    /// Merge an application ELF, bootloader and partition table offline.
    Image {
        file: PathBuf,
        /// Defaults to <stem>.merged.bin. Existing files are never replaced.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let args = Cli::parse();
    match args.command {
        Some(Command::Ports) => {
            let ports = device::ports(None)?;
            if ports.is_empty() {
                println!("No USB serial ports detected.");
            }
            for port in ports {
                println!("{}", port.label());
            }
        }
        Some(Command::Inspect { file }) => {
            let input = Firmware::open(file)?;
            println!("{}", input.prepare()?.summary(&input.profile));
        }
        Some(Command::Image { file, output }) => {
            let path = Firmware::open(file)?.export(output)?;
            println!("Created {}", path.display());
        }
        None => ui::run(args.file, args.port)?,
    }
    Ok(())
}
