// +---------------------------------------------------------------------------+
// |                             PM/MA lab skel                                |
// +---------------------------------------------------------------------------+

//! By default, this app prints a "Hello world" message with `defmt`.

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_net::StackResources;
use embassy_time::{Duration, Timer, Delay};
use static_cell::StaticCell;
use {defmt_rtt as _, panic_probe as _};

// Use the logging macros provided by defmt.
use defmt::*;

// Import interrupts definition module
mod irqs;

//more imports

use core::cell::RefCell;

use embassy_rp::{
    gpio::{Flex, Input, Level, Output},
    peripherals::*,
    spi::{Config, Spi},
};

use embassy_sync::blocking_mutex::{raw::NoopRawMutex, Mutex};

//for the graphics of the displays
use embedded_graphics::{
    mono_font::{ascii::{FONT_6X10, FONT_7X13}, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};

use display_interface_spi::SPIInterface;
use embedded_hal_1::delay::DelayNs;
use ssd1306::{
    prelude::*,
    rotation::DisplayRotation,
    size::DisplaySize128x64,
    Ssd1306,
};

// const SOCK: usize = 4;
// static RESOURCES: StaticCell<StackResources<SOCK>> = StaticCell::<StackResources<SOCK>>::new();

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // Get a handle to the RP's peripherals.
    let p = embassy_rp::init(Default::default());

    // Init WiFi driver
    //let (net_device, mut _control) = embassy_lab_utils::init_wifi!(&spawner, peripherals).await;

    // Default config for dynamic IP address
    //let config = embassy_net::Config::dhcpv4(Default::default());

    // Init network stack
    //let _stack = embassy_lab_utils::init_network_stack(&spawner, net_device, &RESOURCES, config);

     // SPI config for first display(ssd1306 OLED)

     let mut config = Config::default();
     config.frequency = 8_000_000;
     config.phase = embassy_rp::spi::Phase::CaptureOnFirstTransition;
     config.polarity = embassy_rp::spi::Polarity::IdleLow;
 
     // Blocking SPI instance
     let spi = Spi::new_blocking(
         p.SPI1,
         p.PIN_10, // SCK D0 spi clock
         p.PIN_11, // MOSI sda D1
         p.PIN_24, // MISO (not used, just pass something)
         config,
     );
 
     // Control pins
     let dc = Output::new(p.PIN_12, Level::Low);    // DC
     let mut rst = Output::new(p.PIN_13, Level::Low);   // RESET If you have multiple displays, you can share the RES line across all displays.
     let cs = Output::new(p.PIN_14, Level::High);   // CS
 
     // Mutex to wrap blocking SPI
     let spi_bus: Mutex<NoopRawMutex, _> = Mutex::new(RefCell::new(spi));
     let spi_dev = embassy_embedded_hal::shared_bus::blocking::spi::SpiDevice::new(&spi_bus, cs);
 
     rst.set_low();  // Assert reset
     Delay.delay_ms(10_u32);   // Wait a bit
     rst.set_high(); // Deassert reset
     Delay.delay_ms(10_u32);   // Wait before continuing
 
     let di = SPIInterface::new(spi_dev, dc);
 
     // Initialize SSD1306 display
     let mut display = Ssd1306::new(di, DisplaySize128x64, DisplayRotation::Rotate0)
         .into_buffered_graphics_mode();
 
     //display.reset(&mut Delay).unwrap();
     display.init().unwrap();
 
     // Draw something
     let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
     Text::new("Hello, display!", Point::new(0, 10), style)
         .draw(&mut display)
         .unwrap();
     
 
     use embedded_graphics::primitives::{
        Circle,
        PrimitiveStyle
    };
 
     Circle::new(Point::new(60, 20), 10)
     .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
     .draw(&mut display)
     .unwrap();
     
 
     Circle::new(Point::new(60, 50), 10)
     .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
     .draw(&mut display)
     .unwrap();
     
 
     display.flush().unwrap();
 
     let delay = Duration::from_secs(1);
     loop {
         Timer::after(delay).await;
     }
    
}
