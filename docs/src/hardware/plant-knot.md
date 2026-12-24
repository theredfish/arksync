# ESP32-S3 plant Knot

This Knot reads one DFRobot SEN0308 and shows relative soil moisture on a Joy-IT SBC-LCD01. It runs locally on the Olimex ESP32-S3-DevKit-LiPo with 8 MB flash. It needs no Hub, network, clock synchronization or database.

| Watered | Thirsty |
| :---: | :---: |
| ![Green leaves and a smiling pot at 65.8%](images/plant-watered.png) | ![Drooping leaves and a sad pot at 15.5%](images/plant-thirsty.png) |

## Try it without hardware

Run these commands from the workspace root with Bash, Rust and rustup installed.

```sh
rustup target add wasm32-unknown-unknown
firmware/plant/preview.sh
```

Open `target/plant-preview.html` directly in a browser. **Start demo** samples the emulated probe every 250 ms. Drag the slider to pause and test a specific value. **Save PNG** exports the current 240 × 240 frame. The previews above came from this Wasm renderer.

## Wiring

Disconnect USB and the battery before wiring. Solder the LCD header if supplied loose. Use the GPIO labels from the [Olimex manual, page 7](https://github.com/OLIMEX/ESP32-S3-DevKit-LiPo/blob/main/DOCUMENTS/ESP32-S3-DevKit-LiPo.pdf). All signal pins below are on the EXT1 header.

| Device pin | Olimex connection |
| --- | --- |
| SEN0308 red and LCD VCC | 3.3 V |
| SEN0308 black ground wires and LCD GND | Common GND |
| SEN0308 yellow signal | GPIO4, ADC1 channel 3 |
| LCD SCL (SPI clock) | GPIO12 |
| LCD SDA (SPI MOSI) | GPIO11 |
| LCD DC | GPIO9 |
| LCD RES | GPIO10 |
| LCD BLK | Leave open as in the manufacturer's microcontroller example |

The [SEN0308](https://wiki.dfrobot.com/sen0308) supplies an analog voltage. The [Joy-IT display](https://joy-it.net/files/files/Produkte/SBC-LCD01/SBC-LCD01_Manual_2025-06-26.pdf) uses 3.3 V logic and has no chip select. Reserve SPI2 for the LCD and leave the shared pUEXT pins free. GPIO5 and GPIO6 remain available for power and battery sensing.

Both builds use **SPI mode 3 at 4 MHz**. This configuration displayed both plant states on the Olimex board during the LCD test. The firmware holds RES low for 40 ms, waits 160 ms after releasing it, then lets `mipidsi` issue a software reset and initialize the ST7789. It waits another 100 ms before drawing the first frame.

## Get the firmware

In GitHub Actions, the **ESP32** workflow builds the following artifacts. Choose the run for your commit. The `plant` job calls `build-esp32.yml` for each firmware variant. Other Xtensa binaries can call the same workflow with their package, binary, chip, flash size, features and artifact name.

| Artifact | Contents |
| --- | --- |
| `plant-knot` | Physical ADC firmware, ELF, merged BIN and SHA256SUMS |
| `plant-knot-demo` | Same LCD driver with a simulated probe, ELF, merged BIN and SHA256SUMS |
| `plant-preview` | Self-contained browser preview |

To build locally, install [espup](https://github.com/esp-rs/espup) and [espflash](https://github.com/esp-rs/espflash/tree/main/espflash) once. A prebuilt espflash binary is enough when flashing a downloaded image.

```sh
cargo install --locked espup --version 0.19.0
cargo install --locked espflash --version 4.7.0
espup install --targets esp32s3 --toolchain-version 1.100.0.0 --skip-version-parse
```

Load the toolchain environment in each new shell. Run the build from the workspace root so Cargo finds the Xtensa linker flags. For a display-only bench test, set `features=esp32s3,simulate` and `name=plant-knot-demo` before building.

```sh
source "$HOME/export-esp.sh"
features=esp32s3
name=plant-knot
target=xtensa-esp32s3-none-elf
cargo +esp build --locked --release -Zbuild-std=core,alloc --target "$target" \
  -p arksync-plant --bin plant-knot --features "$features"
mkdir -p target/firmware
cp "target/$target/release/plant-knot" "target/firmware/$name.elf"
cd target/firmware
espflash save-image --chip esp32s3 --flash-size 8mb --merge --skip-padding "$name.elf" "$name.bin"
sha256sum "$name.elf" "$name.bin" > SHA256SUMS
```

## Flash and verify

To flash interactively, connect the USB-UART port and run the [ESP32 firmware manager](esp32-manager.md) on your computer from the workspace root. After verifying the artifact checksum, choose the physical image or substitute `plant-knot-demo.bin` for the display demo.

```sh
cargo sk esp32 --file target/firmware/plant-knot.bin
```

Press **p** to identify the selected board and **f** to review the write. Back up any existing data before confirming with **y**. The following commands cover backup, manual flashing and serial monitoring with the espflash CLI.

Use the **USB-UART** USB-C connector and a data cable. Run the following in the extracted artifact directory or `target/firmware`. Adjust the port and name for your board and image.

```sh
sha256sum -c SHA256SUMS
espflash list-ports
port=/dev/ttyUSB0
name=plant-knot
espflash board-info --port "$port"
```

Confirm ESP32-S3 and 8 MB flash. Flashing replaces the bootloader, partition table and application. To preserve an existing installation, save a backup first with `espflash read-flash --port "$port" 0x0 0x800000 backup.bin`. Keep the backup private.

Choose **one** method. With an ELF, espflash prepares the image and opens the serial monitor.

```sh
espflash flash --chip esp32s3 --flash-size 8mb --port "$port" --monitor "$name.elf"
```

With a merged BIN, write at address **0x0**. This offset applies only to the merged ESP32-S3 images described here. Keep a known-good image and repeat these commands with its filename to roll back.

```sh
espflash write-bin --chip esp32s3 --port "$port" 0x0 "$name.bin"
espflash monitor --port "$port" --monitor-baud 115200
```

If auto-reset fails, hold USER (GPIO0), tap RESET, then release USER and retry. With the demo, both plant states should appear within seconds. If the LCD stays blank, check the 3.3 V supply, common ground, SCL/SDA and DC/RES wiring. Compare the colors and orientation with the captures above.

## Calibrate the physical probe

The real firmware averages 16 raw 12-bit ADC conversions at 11 dB attenuation, prints the mean over UART and updates the screen about once per second. Example output is `adc=2226 moisture=35.8% Watered`. An ADC error shows `--%` until a conversion succeeds. A disconnected analog pin can still return plausible values, so verify the wiring before calibration.

1. Flash the physical build. Record several stable `adc=` values in dry substrate, then in thoroughly watered and drained substrate. Keep insertion depth and compaction consistent.
2. Set `DRY` and `WET` in `firmware/plant/src/lib.rs`. The shipped counts (3300 and 300) are provisional. The dry reading must be higher. Rebuild and flash again.
3. Check both endpoints. The screen rounds `100 × (DRY − raw) / (DRY − WET)` to one decimal place and clamps it to 0–100%. This is a relative scale for this probe and soil. [DFRobot's calibration notes](https://wiki.dfrobot.com/sen0308/docs/18941) explain the effect of soil and placement.

The default alert starts **below 30%**. The plant recovers **at 35%**. Between these limits it retains the previous state, starting as watered on boot. This hysteresis filters small fluctuations. Adjust `ALERT` and `RECOVERY` for the species and substrate. There is no universal watering threshold.

## Code boundaries

- `arksync-sensor` exposes the `AnalogInput` trait and `dfrobot::Sen0308` without `std`. The ADC adapter supplies counts directly. The EZO command transports and Tokio services remain on the host. `Sen0308Emulator` implements `SensorEmulator` and `AnalogInput`, sweeping a bounded range with seeded random steps.
- `arksync-knot` provides `plant::PlantKnot` behind the `plant` feature. A sample returns the raw count, relative moisture and plant state. The board owns the sampling interval. No protocol session is started.
- `arksync-pixel-art` streams a logical canvas to any RGB565 `DrawTarget`, preserving aspect ratio. `arksync-plant` draws the scene once per state change. Its 80 × 80 canvas takes 12,800 bytes. On this panel the bottom 48 pixels show the reading and leave room for future power information. Only this band is transferred for a change in percentage. The ST7789 and Wasm adapters share the scene and status code.
