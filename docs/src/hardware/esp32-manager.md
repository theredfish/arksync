# ESP32 firmware manager

Run the manager on the computer connected to the board. From the workspace root, open a terminal at least 72 columns wide and 23 rows high and run

```sh
cargo sk esp32
```

To go straight to the [Plant Knot](plant-knot.md) demo, use `cargo sk esp32 --file target/firmware/plant-knot-demo.bin`. The demo and the physical build are separate firmware files. Select `plant-knot.bin` for the SEN0308 probe.

The `sk` command forwards arguments to the standalone `sk-esp32` binary. The binary uses Ratatui and the Rust `espflash` library. It runs without a Hub, a database connection or a separate installation of the espflash CLI. On Debian or Ubuntu, install `pkg-config` and `libudev-dev` before compiling. To use the manager from any directory, install it once from the checkout.

```sh
cargo install --locked --path crates/esp32
sk-esp32 --help
```

## From file to board

1. **Open firmware.** The browser starts in `target/firmware` when available, otherwise in the current directory. Use arrows, Enter and Backspace, or press **o** and paste a path. Open a compiled application ELF or a merged BIN. Check `sha256sum -c SHA256SUMS` in the extracted artifact directory before using a download.
2. **Check the profile.** Use Tab or **1**, **2**, **3** to switch between files, profile and serial ports. Press Enter to edit a field, Ctrl-U to clear it and Enter to apply. Esc cancels an edit. Press **s** to save changes before switching files or quitting. Press **v** to validate and display the memory layout. With an ELF, **b** exports a merged BIN. Existing files are protected.
3. **Identify the device.** Connect the USB-UART port with a data cable. USB serial candidates refresh automatically every two seconds. Press **r** to refresh immediately. Choose the port and press **p** to reset and probe only that board. Check its chip, flash size and MAC address. For an unlisted adapter, launch with `--port /dev/ttyUSB0` or the appropriate device name.
4. **Flash.** Press **f**. The serial worker detects the chip again and checks the flash size and minimum revision. It keeps the same device open and the same image in memory during confirmation. Verify the file, port, MAC and erase range. Only **y** starts the write. Enter, **n** and Esc cancel. Leave the board connected while the progress bar tracks the transfer blocks, verification and reset. Press **q** to quit when idle.

**Back up any data you need before flashing.** The manager writes the entire merged image from `0x0`. It replaces the bootloader, partition table and application, including gaps and any NVS data in the erased sectors. See the [backup and recovery instructions](plant-knot.md#flash-and-verify). Use this workflow for ordinary unencrypted development boards. Secure Boot, flash encryption, standalone application BINs and arbitrary raw writes are outside its scope.

## Reuse a profile

Selecting `plant-knot.elf` loads `plant-knot.elf.esp32.toml` from the same directory. With no file, these Plant Knot defaults are editable in the interface. Invalid TOML and unknown keys cause an error.

```toml
chip = "esp32s3"
flash_size = "8MB"
baud = 115200
table_offset = 0x8000

# Optional settings for a custom ELF layout
# bootloader = "bootloader.bin"
# partition_table = "partitions.csv"
# app_partition = "factory"
```

Paths are relative to the ELF. The chip determines the bootloader address. The [partition table](https://docs.espressif.com/projects/esp-idf/en/stable/esp32s3/api-guides/partition-tables.html) determines the application address, normally `0x10000`. Select a partition by label. The default is `factory` or the first application partition. Moving the table requires both a custom CSV or binary table and a bootloader compiled for that offset. The manager cannot infer the offset compiled into a custom bootloader.

An exported BIN already contains its bootloader and table. If nondefault settings remain, the manager writes a companion `.bin.esp32.toml` without the source paths. Keep the two files together. A profile stores no port or permission to flash.

## Offline commands

```sh
cargo sk esp32 ports
cargo sk esp32 inspect target/firmware/plant-knot.bin
cargo sk esp32 image target/firmware/plant-knot.elf
```

`ports` lists candidates without opening them. `inspect` and `image` work with no device. The last command creates `target/firmware/plant-knot.merged.bin`. Use `-o PATH` to choose another filename. The manager validates the [ESP image headers](https://docs.espressif.com/projects/esptool/en/latest/esp32s3/advanced-topics/firmware-image-format.html), segment checksums, appended digests and partition bounds. CI compares the exported images byte for byte with the espflash artifacts from both Plant Knot builds.
