// +---------------------------------------------------------------------------+
// |                             PM/MA lab skel                                |
// +---------------------------------------------------------------------------+

//! By default, this app prints a "Hello world" message with `defmt`.

#![no_std]
#![no_main]

use core::{cell::RefCell, net::SocketAddr};
use cyw43::JoinOptions;
use cyw43_pio::PioSpi;
use defmt::*;
use embassy_executor::Spawner;
use embassy_net::{tcp::TcpSocket, Stack, StackResources};
use embassy_rp::{
    gpio::{Flex, Input, Level, Output, OutputOpenDrain, Pull}, peripherals::*, pwm::{Pwm, SetDutyCycle}, spi::{Config, Spi}
};
//use embassy_rp::rtc::{Rtc, Datetime};
use embassy_sync::blocking_mutex::{raw::NoopRawMutex, Mutex};
use embassy_time::{Delay, Instant,Duration};
use embassy_time::Timer;
use embedded_graphics::{
    mono_font::{ascii::{FONT_6X10, FONT_7X13, FONT_9X15}, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};

use display_interface_spi::SPIInterface;
use embedded_hal_1::delay::{self, DelayNs};
use embedded_io_async::Write;
use fixed::traits::ToFixed;
use ssd1306::{
    prelude::*,
    rotation::DisplayRotation,
    size::DisplaySize128x64,
    Ssd1306,
};
use static_cell::StaticCell;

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

//wifi
const SOCK: usize = 4;
static RESOURCES: StaticCell<StackResources<SOCK>> = StaticCell::<StackResources<SOCK>>::new();

#[derive(PartialEq)]
enum AlarmSettingState {
    Normal,
    SetHour,
    SetMinute,
    SetEnabled,
}
struct AlarmTime {
    hour: u32,
    minute: u32,
    enabled: bool,
}

#[embassy_executor::task]
async fn wifi_task(runner: cyw43::Runner<'static, Output<'static>, PioSpi<'static, PIO0, 0, DMA_CH0>>) -> ! {
    runner.run().await
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    // Init WiFi driver
    let (net_device, mut control) = embassy_lab_utils::init_wifi!(&spawner, p).await;

    // Default config for dynamic IP address
    let netconfig = embassy_net::Config::dhcpv4(Default::default());

    // alternative config if pico is set as host

    //  let netconfig = embassy_net::Config::ipv4_static(embassy_net::StaticConfigV4 {
    //     address: Ipv4Cidr::new(Ipv4Address::new(169, 254, 1, 1), 16),
    //     dns_servers: Vec::new(),
    //     gateway: None,
    //  });
    
    // Init network stack
    let stack = embassy_lab_utils::init_network_stack(&spawner, net_device, &RESOURCES, netconfig);

    //scan access points in the proximity
    // let mut scanner = control.scan(Default::default()).await;
    // while let Some(bss) = scanner.next().await {
    //     if let Ok(ssid_str) = core::str::from_utf8(&bss.ssid) {
    //     info!("Scanned {}", ssid_str);
    //     }
    // }

    // Wi-Fi configuration if pico is set as host
    //control.start_ap_wpa2("raul fifa", "golf6samsarit", 5).await; 

    // Wi-Fi configuration

    let ssid = "AiKi";
    let password = "AiKiDo2014BogDaNAndReI";
    loop{
    match control.join(&ssid, JoinOptions::new(password.as_bytes())).await {
        Ok(_) => break,
        Err(err) => {
            info!("join failed with status={}", err.status);
        }
    }
}
    // Wait for DHCP, not necessary when using static IP
    info!("waiting for DHCP...");
    while !stack.is_config_up() {
        Timer::after_millis(100).await;
    }
    info!("DHCP is now up!");
    // info!("ip addr: {}", stack.config_v4().unwrap().address);

    //setting up TCP
    let mut rx_buffer = [0; 48];
    let mut tx_buffer = [0; 48];
    //let mut socket = TcpSocket::new(stack, &mut rx_buffer, &mut tx_buffer);
    //socket.set_timeout(None);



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
        p.PIN_28, // MISO (not used, just pass something)
        config,
    );

    // Control pins fo ssd1306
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

    //clock and first display logic

     let mut current_time = get_ntp_time(stack,&mut rx_buffer,&mut tx_buffer).await.unwrap();
     //let mut seconds = 0u32;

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

    // senzor dht22 and tep. + humidity graphs:

   let delay = Delay;

   let od_for_dht22 = OutputOpenDrain::new(p.PIN_22, Level::High);
   let mut dht22 = Dht22::new(od_for_dht22, delay);

   use heapless::String;

   const HISTORY_LEN: usize = 150; // 150 points wide

    // Create two arrays to store the history
    let mut temph: [f32; HISTORY_LEN] = [0.0; HISTORY_LEN];
    let mut humh: [f32; HISTORY_LEN] = [0.0; HISTORY_LEN];

    //configure pwm for buzzer and buttons for alarm:

    let config: ConfigPwm = Default::default();
    //config.top = 4687; //for 500hz 150 000 000 / 64*freq in hz
    //config.divider= 64_i32.to_fixed();

    //buttons gp6 1 and gp7 2, buzzer gp20

    let mut buzzer = Pwm::new_output_a(
        p.PWM_SLICE2, 
        p.PIN_20, 
        config.clone());
    
    buzzer.set_config(&config);

    let b1 = Input::new(p.PIN_6, Pull::Up);
    let b2 = Input::new(p.PIN_7, Pull::Up);

    //set alarm

    let mut alarm=AlarmTime { hour: 12, minute: 1, enabled: false };
    let mut state = AlarmSettingState::Normal;
    //let setting_alarm = false;

    let style_oled = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    let style_oled2 = MonoTextStyle::new(&FONT_9X15, BinaryColor::On);
    
    //update time based on actual elapsed time in the loop
    //let mut rtc = Rtc::new(p.RTC);
    let mut last_update = Instant::now();
    let mut last_sync = Instant::now();

    //use rtc to update the clock!!!!

   loop {

    let now = Instant::now();
    let elapsed = now - last_update;

    //Delay.delay_ms(1000);
    //buttons logic for changing the alarm de adaugat!!!!
     
    let mut mode_text: String<32> = String::new();
    let mut alarm_text: String<32> = String::new();
    let mut time_string: String<16> = String::new();
    let mut date_string: String<30> = String::new();

    display.clear(BinaryColor::Off).unwrap();

    core::fmt::write(&mut alarm_text, format_args!("Alarm: {:02}:{:02} [{}]", alarm.hour, alarm.minute, if alarm.enabled { "ON" } else { "OFF" })).unwrap();
    Text::new(&alarm_text, Point::new(10, 50), style_oled).draw(&mut display).unwrap();

    if state != AlarmSettingState::Normal {
        match state {
            AlarmSettingState::SetHour => core::fmt::write(&mut mode_text, format_args!("Set Hour")).unwrap(),
            AlarmSettingState::SetMinute => core::fmt::write(&mut mode_text, format_args!("Set Minute")).unwrap(),
            AlarmSettingState::SetEnabled => core::fmt::write(&mut mode_text, format_args!("Toggle Alarm ON/OFF")).unwrap(),
            _ => {}
            }
        }
    if !mode_text.is_empty() {
            Text::new(&mut mode_text, Point::new(10, 60), style_oled).draw(&mut display).unwrap();
            }
    
     // Process buttons after select
        if b1.is_low() {
            state = match state {
                AlarmSettingState::Normal => AlarmSettingState::SetHour,
                AlarmSettingState::SetHour => AlarmSettingState::SetMinute,
                AlarmSettingState::SetMinute => AlarmSettingState::SetEnabled,
                AlarmSettingState::SetEnabled => AlarmSettingState::Normal,
            };
        }

        if b2.is_low() {
            match state {
                AlarmSettingState::SetHour => alarm.hour = (alarm.hour + 1) % 24,
                AlarmSettingState::SetMinute => alarm.minute = (alarm.minute + 1) % 60,
                AlarmSettingState::SetEnabled => alarm.enabled = !alarm.enabled,
                _ => {}
            }
        }

    if alarm.enabled
    && current_time.hour() == alarm.hour
    && current_time.minute() == alarm.minute
    && current_time.second() == 0
    {
        play_tone(&mut buzzer, 50, 1000).await;
        play_tone(&mut buzzer, 100, 1000).await;
        play_tone(&mut buzzer, 200, 1000).await;
        //current_time = current_time + chrono::Duration::seconds(3);
    }

    core::fmt::write(&mut time_string, format_args!("{:02}:{:02}:{:02}", current_time.hour(), current_time.minute(), current_time.second())).unwrap(); 
    core::fmt::write(&mut date_string, format_args!("Date: {:02}/{:02}/{}", current_time.day(), current_time.month(), current_time.year())).unwrap();   

        // Draw time and date on the screen
        Text::new(&date_string, Point::new(10, 10), style_oled).draw(&mut display).unwrap();
        Text::new(&time_string, Point::new(10, 30), style_oled2).draw(&mut display).unwrap();

        display.flush().unwrap();

        //add a delay
        Timer::after(Duration::from_millis(400)).await;

        // Re-sync every 2 hours (7200 seconds)
        if now.duration_since(last_sync).as_secs() >= 7200 {
            if let Some(new_time) = get_ntp_time(stack,&mut rx_buffer,&mut tx_buffer).await {
                current_time = new_time;
                last_sync=Instant::now();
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

    let y1 = 75 - (((prev-5.0) * 1.3) as i32); // scale to fit nicely and drop 5 pixels from graph
    let y2 = 75 - (((curr-5.0) * 1.3) as i32);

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

    //update clock timer
    current_time += chrono::Duration::milliseconds(elapsed.as_millis() as i64);
    last_update = now;

    println!("reached end for");
}

}

pub async fn get_ntp_time(
    stack: Stack<'_>,
    rx_buf: & mut [u8],
    tx_buf: & mut [u8],
) -> Option<NaiveDateTime> {
    let mut socket = TcpSocket::new(stack, rx_buf, tx_buf);

    if let Err(e) = socket.connect((embassy_net::IpAddress::v4(185, 199, 111, 153), 80)).await {
        defmt::warn!("Failed to connect: {:?}", e);
        return fallback_time();
    }

    let request = b"GET /api/timezone/Etc/UTC HTTP/1.1\r\n\
Host: worldtimeapi.org\r\n\
User-Agent: rp2040\r\n\
Connection: close\r\n\r\n";
    
    if let Err(e) = socket.write_all(request).await {
        defmt::warn!("Failed to send request: {:?}", e);
        return fallback_time();
    }

    let mut response = [0u8; 1024];
    let mut total = 0;
    loop {
        
        match socket.read(&mut response[total..]).await {
            Ok(0) => break, // EOF
            Ok(n) => total += n,
            Err(e) => {
                defmt::warn!("Failed to read response: {:?}", e);
                return fallback_time();
            }
        }
}

    let response_str = match core::str::from_utf8(&response[..total]) {
        Ok(s) => s,
        Err(_) => return fallback_time(),
    };
    defmt::info!("Raw response: {:?}", response_str);

    if let Some(body_start) = response_str.find("\r\n\r\n") {
    let body = &response_str[body_start + 4..];

    // Extract datetime string from JSON manually (naively, not JSON parsed)
    if let Some(pos) = body.find("\"datetime\":\"") {
        let start = pos + 12;
        let end = start + body[start..].find('"').unwrap_or(0);
        let datetime_str = &body[start..end];

        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(datetime_str) {
            return Some(dt.naive_utc());
        }
    }
}
defmt::info!("Raw response: {:?}", response_str);

    fallback_time()
}

fn fallback_time() -> Option<NaiveDateTime> {
    defmt::warn!("Using fallback time.");
    Some(
        chrono::NaiveDate::from_ymd_opt(2025, 5, 15)?
            .and_hms_opt(12, 0, 0)?,
    )
}

async fn play_tone(pwm: &mut Pwm<'_>, freq: u32, duration_ms: u64) {
    let clock = 150_000_000u32;
    let top = clock / freq;
    let mut config: ConfigPwm = Default::default();
    config.top=top as u16;
    pwm.set_config(&config);
    let _ = pwm.set_duty_cycle_percent(50);
    Timer::after(Duration::from_millis(duration_ms)).await;
    let _ = pwm.set_duty_cycle_fully_off();
}