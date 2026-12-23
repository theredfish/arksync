// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_plant::{plant_knot, PlantDisplay};
use core::fmt::Write;
use embedded_hal_bus::spi::ExclusiveDevice;
#[cfg(not(feature = "simulate"))]
use esp_hal::analog::adc::{Adc, AdcConfig, Attenuation};
use esp_hal::{
    delay::Delay,
    gpio::{Level, NoPin, Output, OutputConfig},
    spi::{
        master::{Config, Spi},
        Mode,
    },
    time::Rate,
    uart::UartTx,
};
use mipidsi::{
    interface::SpiInterface,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
    Builder,
};

esp_bootloader_esp_idf::esp_app_desc!();

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    esp_hal::system::software_reset()
}

#[esp_hal::main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default());
    esp_alloc::heap_allocator!(size: 8192);
    let mut serial = UartTx::new(p.UART0, Default::default())
        .unwrap()
        .with_tx(p.GPIO43);
    let mut delay = Delay::new();

    // Joy-IT SBC-LCD01 has no CS. Reserve the entire bus for this panel.
    let config = Config::default()
        .with_frequency(Rate::from_mhz(16))
        .with_mode(Mode::_2);
    let spi = Spi::new(p.SPI2, config)
        .unwrap()
        .with_sck(p.GPIO12)
        .with_mosi(p.GPIO11);
    let device = ExclusiveDevice::new(spi, NoPin, Delay::new()).unwrap();
    let dc = Output::new(p.GPIO9, Level::High, OutputConfig::default());
    let reset = Output::new(p.GPIO10, Level::High, OutputConfig::default());
    let mut buffer = [0; 1024];
    let interface = SpiInterface::new(device, dc, &mut buffer);
    let mut lcd = Builder::new(ST7789, interface)
        .display_size(240, 240)
        .orientation(Orientation::new().rotate(Rotation::Deg270))
        .invert_colors(ColorInversion::Inverted)
        .reset_pin(reset)
        .init(&mut delay)
        .unwrap();

    #[cfg(not(feature = "simulate"))]
    let mut input = {
        let mut config = AdcConfig::new();
        let mut pin = config.enable_pin(p.GPIO4, Attenuation::_11dB);
        let mut adc = Adc::new(p.ADC1, config).unwrap();
        move || -> Result<u16, esp_hal::analog::adc::Error> {
            let mut sum = 0u32;
            for _ in 0..16 {
                sum += u32::from(nb::block!(adc.read_oneshot(&mut pin))?);
            }
            Ok(((sum + 8) / 16) as u16)
        }
    };
    #[cfg(feature = "simulate")]
    let mut input = arksync_plant::demo_input();

    let mut knot = plant_knot();
    let mut screen = PlantDisplay::default();
    let _ = writeln!(
        serial,
        "plant-knot simulated={}",
        cfg!(feature = "simulate")
    );
    loop {
        let transfer = match knot.sample(&mut input) {
            Ok(reading) => {
                let moisture = reading.soil.moisture.tenths();
                let _ = writeln!(
                    serial,
                    "adc={} moisture={}.{}% {:?}",
                    reading.soil.raw,
                    moisture / 10,
                    moisture % 10,
                    reading.state
                );
                screen.show(&mut lcd, reading)
            }
            Err(_) => {
                let _ = writeln!(serial, "ADC read failed");
                screen.unavailable(&mut lcd)
            }
        };
        if transfer.is_err() {
            let _ = writeln!(serial, "LCD write failed");
        }
        delay.delay_millis(if cfg!(feature = "simulate") {
            250
        } else {
            1000
        });
    }
}
