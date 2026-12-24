// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use clap::{Parser, Subcommand};

mod book;
mod build;
mod db;
mod esp32;

#[derive(Debug, Parser)]
#[command(name = "sk")]
#[command(about = "Station Knot command line tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    #[command(subcommand)]
    Book(book::BookCommand),
    #[command(subcommand)]
    Build(build::BuildCommand),
    #[command(subcommand)]
    Db(db::DbCommand),
    /// Open the ESP32 firmware manager or run an offline image command.
    #[command(disable_help_flag = true)]
    Esp32 {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Book(cmd) => cmd.exec(),
        Command::Build(cmd) => cmd.exec(),
        Command::Db(cmd) => cmd.exec().await,
        Command::Esp32 { args } => esp32::launch(args),
    }
}
