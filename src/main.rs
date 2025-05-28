// +---------------------------------------------------------------------------+
// |                             PM/MA lab skel                                |
// +---------------------------------------------------------------------------+

//! By default, this app prints a "Hello world" message with `defmt`.

#![no_std]
#![no_main]

use core::{cell::RefCell, net::{Ipv4Addr, SocketAddr}};
use cyw43::JoinOptions;
use cyw43_pio::PioSpi;
use defmt::*;
use embassy_executor::Spawner;
use embassy_net::{tcp::TcpSocket, Ipv4Cidr, Stack, StackResources};
use embassy_rp::{
    gpio::{Input, Level, Output, OutputOpenDrain, Pull}, peripherals::*, pwm::{Pwm, SetDutyCycle}, spi::{Config, Spi}
};
//use embassy_rp::rtc::{Rtc, Datetime};
use embassy_sync::{blocking_mutex::{raw::{NoopRawMutex, ThreadModeRawMutex}, Mutex}, channel::Channel};
use embassy_time::{Delay, Instant,Duration};
use embassy_time::Timer;
use embedded_graphics::{
    mono_font::ascii::{FONT_6X10, FONT_9X15},
    pixelcolor::BinaryColor,
    prelude::*,
};

use display_interface_spi::SPIInterface;
use embedded_hal_1::delay::{DelayNs};
use embedded_io_async::Write;
use heapless::{String, Vec};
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

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use embassy_rp::pwm::Config as ConfigPwm; 
use embassy_sync::mutex::Mutex as mutex2; 

//wifi
const SOCK: usize = 4;
static RESOURCES: StaticCell<StackResources<SOCK>> = StaticCell::<StackResources<SOCK>>::new();
static SENSOR_DATA: StaticCell<mutex2<NoopRawMutex, SensorData>> = StaticCell::new();

struct SensorData{
    temperature:f32,
    humidity:f32,
}

#[derive(PartialEq,Clone,Copy)]
enum AlarmSettingState {
    Normal,
    SetHour,
    SetMinute,
    SetEnabled,
}
#[derive(PartialEq,Clone,Copy)]
struct AlarmTime {
    hour: u32,
    minute: u32,
    enabled: bool,
}
 static ALARM_CHANNEL: Channel<ThreadModeRawMutex, (AlarmTime, AlarmSettingState), 1> = Channel::new();
 static TIME_CHANNEL: Channel<ThreadModeRawMutex, NaiveDateTime,1> = Channel::new();

#[embassy_executor::task]
async fn wifi_task(runner: cyw43::Runner<'static, Output<'static>, PioSpi<'static, PIO0, 0, DMA_CH0>>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn button_task(b1: Input<'static>, b2: Input<'static>) {
    let mut state = AlarmSettingState::Normal;
    let mut alarm = AlarmTime {
        hour: 12,
        minute: 0,
        enabled: false,
    };

    loop {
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
            };
        }

        // Send updated alarm+state
        ALARM_CHANNEL.send((alarm, state)).await;
    }
}

#[embassy_executor::task]
async fn tcp_server_task(stack: Stack<'static>, sensor_data: &'static mutex2<NoopRawMutex, SensorData>){
    let mut rx_buffer = [0; 1024];
    let mut tx_buffer = [0; 1024];

    loop{
        let mut socket = TcpSocket::new(stack, &mut rx_buffer, &mut tx_buffer);
        //socket.set_timeout(Some(Duration::from_secs(25)));
        socket.set_timeout(None);

        info!("Listening on TCP:6000...");
            if let Err(e) = socket.accept(6000).await {
                warn!("accept error: {:?}", e);
                continue;
            }

        info!("Connection accepted from {:?}", socket.remote_endpoint());

    loop{

        let mut buf = [0;4096];
          let _n = match socket.read(&mut buf).await {
                Ok(0) => {
                    warn!("read eof");
                    break;
                }
                Ok(n) => {
                    let msg = core::str::from_utf8(&buf[..n]).unwrap().trim();
                    info!{"{}", msg};

                    match msg {
                        "get_data" => {
                            let data = sensor_data.lock().await;
                            let mut response: String<128> = String::new();
                            core::fmt::write(&mut response, format_args!("temp: {} hum: {}\n", data.temperature, data.humidity)).unwrap();
                            socket.write_all(response.as_bytes()).await.unwrap();
                        }
                        "get_time" => {
                            use chrono::NaiveDateTime;

                            // Read the time string from socket
                            let mut buf = [0u8; 64];
                            let n = socket.read(&mut buf).await.unwrap_or(0);
                            if let Ok(time_str) = core::str::from_utf8(&buf[..n]) {
                                if let Ok(parsed_time) = NaiveDateTime::parse_from_str(time_str.trim(), "%Y-%m-%d %H:%M:%S") {
                                    TIME_CHANNEL.send(parsed_time).await;
                                } else {
                                    warn!("Failed to parse time string: {}", time_str);
                                }
                            }
                        }
                         _ => {
                            info!("{}EOL", msg);
                        }
                    }
                }
                Err(e) => {
                    warn!("{:?}", e);
                    break;
                }
            };
        }
    }

    }



#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    // Init WiFi driver
    let (net_device, mut control) = embassy_lab_utils::init_wifi!(&spawner, p).await;
    
    // Wi-Fi configuration if pico is set as host
    control.start_ap_wpa2("pico Andrei", "andrei123", 5).await;

    // alternative config if pico is set as host

     let netconfig = embassy_net::Config::ipv4_static(embassy_net::StaticConfigV4 {
        address: Ipv4Cidr::new(Ipv4Addr::new(169, 254, 1, 1), 16),
        dns_servers: Vec::new(),
        gateway: None,
     });
    
    // Init network stack
    let stack = embassy_lab_utils::init_network_stack(&spawner, net_device, &RESOURCES, netconfig);

    let sensor_data = SENSOR_DATA.init(mutex2::new(SensorData{
        temperature: 0.0,
        humidity: 0.0,
    }));

    spawner.spawn(tcp_server_task(stack,sensor_data)).unwrap();
    
    
    
    println!("aici");
    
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

     let d = NaiveDate::from_ymd_opt(2025,5,27).unwrap();
     let t = NaiveTime::from_hms_opt(12,0,0).unwrap();
    
     let dt = NaiveDateTime::new(d, t);
     let mut current_time = dt;

     //get the time from server, not hard coded
    if let Ok(new_time) = TIME_CHANNEL.try_receive() {
        current_time=new_time;
        }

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
    println!("cleared");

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

    //buttons gp6 1 and gp7 2, buzzer gp20

    let mut buzzer = Pwm::new_output_a(
        p.PWM_SLICE2, 
        p.PIN_20, 
        config.clone());
    
    buzzer.set_config(&config);

    let b1 = Input::new(p.PIN_6, Pull::Up);
    let b2 = Input::new(p.PIN_7, Pull::Up);
  
    spawner.spawn(button_task(b1, b2)).unwrap();

    //set alarm

    let mut alarm=AlarmTime { hour: 12, minute: 1, enabled: false };
    let mut state = AlarmSettingState::Normal;
    //let setting_alarm = false;

    let style_oled = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    let style_oled2 = MonoTextStyle::new(&FONT_9X15, BinaryColor::On);
    
    //update time based on actual elapsed time in the loop
    
    let mut last_update = Instant::now();
    //let mut last_sync = Instant::now();

   loop {

    let now = Instant::now();
    let elapsed = now - last_update;

    //Delay.delay_ms(1000);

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
    
     //Process buttons after select, this was the old way => no noise on the LCD screen
        // if b1.is_low() {
        //     state = match state {
        //         AlarmSettingState::Normal => AlarmSettingState::SetHour,
        //         AlarmSettingState::SetHour => AlarmSettingState::SetMinute,
        //         AlarmSettingState::SetMinute => AlarmSettingState::SetEnabled,
        //         AlarmSettingState::SetEnabled => AlarmSettingState::Normal,
        //     };
        // }

        // if b2.is_low() {
        //     match state {
        //         AlarmSettingState::SetHour => alarm.hour = (alarm.hour + 1) % 24,
        //         AlarmSettingState::SetMinute => alarm.minute = (alarm.minute + 1) % 60,
        //         AlarmSettingState::SetEnabled => alarm.enabled = !alarm.enabled,
        //         _ => {}
        //     }
        // }

        if let Ok((new_alarm, new_state)) = ALARM_CHANNEL.try_receive() {
        alarm = new_alarm;
        state = new_state;
        }

    if alarm.enabled
    && current_time.hour() == alarm.hour
    && current_time.minute() == alarm.minute
    && current_time.second() == 0
    {
        play_tone(&mut buzzer, 50, 1000).await;
        play_tone(&mut buzzer, 100, 1000).await;
        play_tone(&mut buzzer, 200, 1000).await;
    }

    core::fmt::write(&mut time_string, format_args!("{:02}:{:02}:{:02}", current_time.hour(), current_time.minute(), current_time.second())).unwrap(); 
    core::fmt::write(&mut date_string, format_args!("Date: {:02}/{:02}/{}", current_time.day(), current_time.month(), current_time.year())).unwrap();   

        // Draw time and date on the screen
        Text::new(&date_string, Point::new(10, 10), style_oled).draw(&mut display).unwrap();
        Text::new(&time_string, Point::new(10, 30), style_oled2).draw(&mut display).unwrap();

        display.flush().unwrap();

        //add a delay
        Timer::after(Duration::from_millis(400)).await;


        //update time from the server which also handles the 2 hour time update logic
        if let Ok(new_time) = TIME_CHANNEL.try_receive() {
        current_time=new_time;
        }

    match dht22.read() {
        Ok(r) => {
            info!("🌡️ Temp: {}°C, 💧 Humidity: {}%", r.temperature, r.humidity);

            let mut data = sensor_data.lock().await;
            data.temperature = r.temperature;
            data.humidity = r.humidity;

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

    //for humidity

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

    //clear only for graphical interface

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

async fn play_tone(pwm: &mut Pwm<'_>, freq: u32, duration_ms: u64) {
    //config.top = 4687 for 500hz else 150 000 000 / 64*freq in hz if using divider
    let clock = 150_000_000u32;
    let top = clock / freq;
    let mut config: ConfigPwm = Default::default();
    config.top=top as u16;
    pwm.set_config(&config);
    let _ = pwm.set_duty_cycle_percent(50);
    Timer::after(Duration::from_millis(duration_ms)).await;
    let _ = pwm.set_duty_cycle_fully_off();
}