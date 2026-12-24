// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{env, ffi::OsString, path::Path, process::Command};

use eyre::{ensure, Result, WrapErr};

pub fn launch(args: Vec<OsString>) -> Result<()> {
    // In a checkout, let Cargo rebuild the tool when its sources change.
    // Installed copies of sk can run the sibling binary or use PATH.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../esp32/Cargo.toml");
    let mut command = if let Some(cargo) = env::var_os("CARGO").filter(|_| manifest.is_file()) {
        let mut cmd = Command::new(cargo);
        cmd.args(["run", "--quiet", "--manifest-path"])
            .arg(manifest)
            .arg("--");
        cmd
    } else {
        let name = format!("sk-esp32{}", env::consts::EXE_SUFFIX);
        let sibling = env::current_exe()?.with_file_name(&name);
        Command::new(if sibling.is_file() {
            sibling
        } else {
            name.into()
        })
    };
    let status = command
        .args(args)
        .status()
        .wrap_err("Cannot start sk-esp32. Install arksync-esp32 beside sk or on PATH")?;
    ensure!(status.success(), "sk-esp32 exited with {status}");
    Ok(())
}
