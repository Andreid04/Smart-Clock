// +---------------------------------------------------------------------------+
// |                             PM/MA lab skel                                |
// +---------------------------------------------------------------------------+

//! By default, this app prints a "Hello world" message with `defmt`.

#![no_std]
#![no_main]

use core::cell::RefCell;
use defmt::*;
use embassy_executor::Spawner;
use embassy_rp::{
    gpio::{Flex, Input, Level, Output, OutputOpenDrain, Pull},
    peripherals::*,
    spi::{Config, Spi},
};
use embassy_sync::blocking_mutex::{raw::NoopRawMutex, Mutex};
use embassy_time::{Delay, Instant,Duration};
use embassy_time::Timer;
use embedded_graphics::{
    mono_font::{ascii::{FONT_6X10, FONT_7X13}, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};

use display_interface_spi::SPIInterface;
use embedded_hal_1::delay::{self, DelayNs};
use ssd1306::{
    prelude::*,
    rotation::DisplayRotation,
    size::DisplaySize128x64,
    Ssd1306,
};

use {defmt_rtt as _, panic_probe as _};

//second display


use embassy_embedded_hal::shared_bus::blocking::spi::SpiDevice;
use mipidsi::models::ST7735s;
use mipidsi::options::{Orientation, Rotation};

//humidity and temperature sensor

use embedded_dht_rs::dht22::Dht22;

//clock and time sync

use chrono::{NaiveDateTime, Timelike, Datelike};
use embassy_rp::pwm::Config as ConfigPwm; 


#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    // SPI config
    let mut config = Config::default();
    config.frequency = 8_000_000;
    config.phase = embassy_rp::spi::Phase::CaptureOnFirstTransition;
    config.polarity = embassy_rp::spi::Polarity::IdleLow;

    // Blocking SPI instance
    let spi = Spi::new_blocking(
        p.SPI1,
        p.PIN_10, // SCK D0 spi clock!!!!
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

    // Init SSD1306 display
    let mut display = Ssd1306::new(di, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();

    //display.reset(&mut Delay).unwrap();
    display.init().unwrap();

    // Draw something
    // let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    // Text::new("Hello, display!", Point::new(0, 10), style)
    //     .draw(&mut display)
    //     .unwrap();
    

    use embedded_graphics::primitives::{
        Circle,
         //PrimitiveStyle
        };

    // Circle::new(Point::new(60, 20), 10)
    // .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
    // .draw(&mut display)
    // .unwrap();
    
    // Circle::new(Point::new(60, 50), 10)
    // .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
    // .draw(&mut display)
    // .unwrap();

    // display.flush().unwrap();

    //clock and first display logic

     let mut current_time = get_ntp_time().await.unwrap();
     let mut seconds = 0u32;

    //display nr 2

    let miso1 = p.PIN_16;// fictiv
    let mosi1 = p.PIN_19;
    let clk1 = p.PIN_18;

    let mut screen_config = embassy_rp::spi::Config::default();
    screen_config.frequency = 32_000_000u32;
    screen_config.phase = embassy_rp::spi::Phase::CaptureOnSecondTransition;
    screen_config.polarity = embassy_rp::spi::Polarity::IdleHigh;

    let screen_rst = Output::new(p.PIN_4, Level::Low);
    let screen_dc = Output::new(p.PIN_3, Level::Low);// A0
    let screen_cs = Output::new(p.PIN_2, Level::High);

    let spi = Spi::new_blocking(p.SPI0, clk1, mosi1, miso1, screen_config);
    let spi_bus: Mutex<NoopRawMutex, _> = Mutex::new(RefCell::new(spi));
    let display_spi = SpiDevice::new(&spi_bus, screen_cs);

    let di = SPIInterface::new(display_spi, screen_dc);
    let mut screen = mipidsi::Builder::new(ST7735s, di)
    .reset_pin(screen_rst)
    .orientation(Orientation::new().rotate(Rotation::Deg90))
    .init(&mut Delay)
    .unwrap();

    use embedded_graphics::{
        mono_font::{ascii::FONT_7X13, MonoTextStyle},
        text::Text,
        pixelcolor::Rgb565,
        prelude::*,
        primitives::{PrimitiveStyle, Rectangle, Line},
        Drawable,
    };
    
    let style = MonoTextStyle::new(&FONT_7X13, Rgb565::WHITE);
    let stylered = MonoTextStyle::new(&FONT_7X13, Rgb565::RED);
    let styleblue = MonoTextStyle::new(&FONT_7X13, Rgb565::BLUE);

    screen.clear(Rgb565::BLACK).unwrap();
    //println!("cleared");

    //static text

    Text::new("Temp.   :", Point::new(5, 10), stylered)
        .draw(&mut screen)
        .unwrap();

    Text::new("Humidity:", Point::new(5, 30), styleblue)
        .draw(&mut screen)
        .unwrap();

    // senzor dht22

   let delay = Delay;

   let od_for_dht22 = OutputOpenDrain::new(p.PIN_22, Level::High);
   let mut dht22 = Dht22::new(od_for_dht22, delay);

   use heapless::String;

   const HISTORY_LEN: usize = 150; // 150 points wide

    // Create two arrays to store the history
    let mut temph: [f32; HISTORY_LEN] = [0.0; HISTORY_LEN];
    let mut humh: [f32; HISTORY_LEN] = [0.0; HISTORY_LEN];


   loop {
    //Delay.delay_ms(1000);

    let mut time_string: String<16> = String::new();
    let mut date_string: String<30> = String::new();

    //buttons gp6 1 and gp7 2, buzzer gp16

    let mut button1 = Input::new(p.PIN_6, Pull::Up);
    let mut button2 = Input::new(p.PIN_7, Pull::Up);

    let mut pwm = Pwm::new_output(p.PWM_SLICE1, p.PIN_16, PwmConfig::default());

    let alarm = Mutex::new(RefCell::new(AlarmTime { hour: 7, minute: 0, enabled: false }));
    let mut alarm_state = AlarmSettingState::Normal;
    let mut setting_alarm = false;

    let mut alarm_text: String<32> = String::new();
    
    core::fmt::write(
    &mut alarm_text,
    format_args!("Alarm {:02}:{:02} [{}]", alarm.hour, alarm.minute, if alarm.enabled { "ON" } else { "OFF" }),
    ).unwrap();

Text::new(&alarm_text, Point::new(0, 40), style_oled).draw(&mut display).unwrap();

    if alarm.enabled
    && current_time.hour() == alarm.hour
    && current_time.minute() == alarm.minute
    && current_time.second() == 0
{
     for freq in [1000, 1500, 1200].iter().cycle().take(10) {
        pwm.set_freq(*freq).unwrap();
        pwm.enable();
        Timer::after(Duration::from_millis(150)).await;
        pwm.disable();
        Timer::after(Duration::from_millis(100)).await;
    }
}

    core::fmt::write(&mut time_string, format_args!("{:02}:{:02}:{:02}", current_time.hour(), current_time.minute(), current_time.second())).unwrap(); 
    core::fmt::write(&mut date_string, format_args!("Date: {:02}/{:02}/{}", current_time.day(), current_time.month(), current_time.year())).unwrap();   
    
        let style_oled = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
        let style_oled2 = MonoTextStyle::new(&FONT_7X13, BinaryColor::On);
        display.clear(BinaryColor::Off).unwrap(); // Clear entire display or just region if needed

        // Draw time and date
        Text::new(&date_string, Point::new(10, 10), style_oled).draw(&mut display).unwrap();
        Text::new(&time_string, Point::new(10, 30), style_oled2).draw(&mut display).unwrap();

        display.flush().unwrap();

        // Wait for 1 second
        Timer::after(Duration::from_millis(500)).await;
        current_time = current_time + chrono::Duration::seconds(1);
        seconds += 1;

        // Re-sync every 2 hours (7200 seconds)
        if seconds >= 7200 {
            if let Some(new_time) = try_sync_time().await {
                current_time = new_time;
                seconds = 0;
            }
        }

    match dht22.read() {
        Ok(r) => {
            info!("🌡️ Temp: {}°C, 💧 Humidity: {}%", r.temperature, r.humidity);

    //clear display
    //screen.clear(Rgb565::BLACK).unwrap();
    if r.temperature <= 20.0{

        Rectangle::new(Point::new(80, 0), Size::new(50, 50))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::BLUE))
        .draw(&mut screen)
        .unwrap();
    }
    else if r.temperature > 20.0 && r.temperature <= 27.0{

        Rectangle::new(Point::new(80, 0), Size::new(50, 20))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::CSS_DARK_GREEN))
        .draw(&mut screen)
        .unwrap();
    }
    else{

        Rectangle::new(Point::new(80, 0), Size::new(50, 20))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::RED))
        .draw(&mut screen)
        .unwrap();
    }

    //pt umiditate

    if r.humidity <= 20.0{

        Rectangle::new(Point::new(80, 20), Size::new(50, 50))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::RED))
        .draw(&mut screen)
        .unwrap();
    }
    else if r.humidity > 35.5 && r.humidity <= 55.5{

        Rectangle::new(Point::new(80, 20), Size::new(50, 20))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::CSS_DARK_GREEN))
        .draw(&mut screen)
        .unwrap();
    }
    else{

        Rectangle::new(Point::new(80, 20), Size::new(50, 20))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::RED))
        .draw(&mut screen)
        .unwrap();
    }

    //clean doar la grafic

    Rectangle::new(Point::new(0, 40), Size::new(160, 88))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::CSS_GRAY))
        .draw(&mut screen)
        .unwrap();

    let mut temp_text: String<16> = String::new();
    let mut hum_text: String<16> = String::new();
    core::fmt::write(&mut temp_text, format_args!("{} C",r.temperature)).unwrap();
    core::fmt::write(&mut hum_text, format_args!("{} %",r.humidity)).unwrap();

//write dinamic text

    Text::new(&temp_text, Point::new(80, 10), style)
        .draw(&mut screen)
        .unwrap();

    Text::new(&hum_text, Point::new(80, 30), style)
        .draw(&mut screen)
        .unwrap();

    //graphs for temperature and humidity

    for i in 0..HISTORY_LEN - 1 {
        temph[i] = temph[i + 1];
        humh[i] = humh[i + 1];
    }
    temph[HISTORY_LEN - 1] = r.temperature;
    humh[HISTORY_LEN - 1] = r.humidity;

    let temp_color = Rgb565::RED;

for x in 1..HISTORY_LEN {
    let prev = { temph[x - 1] };
    let curr = { temph[x] };

    let y1 = 80 - (((prev-5.0) * 1.3) as i32); // scale to fit nicely
    let y2 = 80 - (((curr-5.0) * 1.3) as i32);

    Line::new(
        Point::new((x - 1) as i32, y1),
        Point::new(x as i32, y2),
    )
    .into_styled(PrimitiveStyle::with_stroke(temp_color, 2)) // thicker line
    .draw(&mut screen)
    .unwrap();
}

let hum_color = Rgb565::BLUE;

for x in 1..HISTORY_LEN {
    let prev =  { humh[x - 1] };
    let curr = { humh[x] };

    let y1 = 128 - (((prev) * 0.8) as i32); // smaller scaling for humidity while also dropping 5 pixels from the graph
    let y2 = 128 - (((curr) * 0.8) as i32);

    Line::new(
        Point::new((x - 1) as i32, y1),
        Point::new(x as i32, y2),
    )
    .into_styled(PrimitiveStyle::with_stroke(hum_color, 2))
    .draw(&mut screen)
    .unwrap();
}

        }
        Err(error) => {match error {
            embedded_dht_rs::SensorError::ChecksumMismatch => warn!("DHT22 Checksum mismatch"),
        }
    }
    
    }
println!("reached end for");
}

}

async fn get_ntp_time() -> Option<NaiveDateTime> {
    // Simulate getting time from NTP server
    Some(
        chrono::NaiveDate::from_ymd_opt(2025, 5, 10)?
            .and_hms_opt(12, 0, 0)?
    )
}

async fn try_sync_time() -> Option<NaiveDateTime> {
    // Try re-syncing the time (e.g., from HTTP or NTP)
    get_ntp_time().await
}
