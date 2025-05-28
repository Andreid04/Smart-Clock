[![Review Assignment Due Date](https://classroom.github.com/assets/deadline-readme-button-22041afd0340ce965d47ae6ef1cefeee28c7c493a6346c4f15d667ab976d596c.svg)](https://classroom.github.com/a/eG_xYHDU)

# Smart Clock
A smart clock with an alarm, display, web control and temperature/humidity monitoring.

## Description and functionality

This project is built using the Raspberry Pi Pico 2W, capable of displaying the current time and date on a small OLED display, and live temperature/humidity data on another small LCD display that also shows a real-time graph of both temperature and humidity. The current temperature and humidity also change color depending on their value. 

The device fetches accurate time from the internet / local hosted website every 2 hours, and offers a web interface for synchronizing the clock and monitoring the temperature/humidity data over a longer period of time through a graph. Alarms can be heard through an active buzzer placed on the breadboard producing 3 different pithed sounds over the span of 3 seconds.

![graph](./images/graph.webp)

In order to use the website, connect your laptop with the locally hosted application from the website folder to the pico's network. The ssid is pico Andrei and password is andrei123.

A user can set an alarm by using the 2 buttons present near the screen that shows the time. The first button is used to enter/exit alarm modes:
- default: nothing alarm related appears on the screen
- set hour: sets the alarm hour
- set minute: sets the alarm minute at which it will trigger
- toggle alarm on/off: if off the alarm will not be triggered at the specified time

The second button increments the alarm hour/ minute /toggle functionality.

## Architecture 

### General Schematic

![schema](./images/smart-clock.webp)

### KiCad Schematic

![kicad](./images/kicad_schematic.svg)

### Components overview

- **Microcontroller**
    - The Raspberry Pi Pico 2W microcontroller handles the data from the sensor and the web interface in order to active an alarm, show and update information on the screens 
- **Sensor service**
    - polls DHT22 for temperature & humidity approximately every 1 second and writes the data to the LCD display, updating the graphs in real time
- **Clock Service**
    - fetches the exact time from the internet every 2h and keeps local RTC synced
- **Alarm Handler**
    - creates and triggers the alarm created by the user
- **Display units**
    - The OLED display shows the clock, alarms and the date 
    - The LCD display is used for temperature and humidity monitoring and their respective graphs

## Hardware

- **2x Raspberry Pi Pico 2W** (one acts as a debugger): The brains of the smart clock. It supports the wi-fi interface for sending and receiving data from an external device.
- **Breadboard + jumper wires**  
- **ST7735 TFT LCD display (SPI)**: acts as a colored screen for displaying the temperature and humidity info, their graphs and color mapping if the paramters are healthy or not(green, yellow and red).
- **SSD1306 OLED (secondary SPI display)**: used for displaying the clock, the date and the alarms as well as their status [ON/OFF].
- **DHT22 (temperature + humidity sensor)**: used for monitoring the temperature and humidity of the air with the help. 
- **Active buzzer + resistor (GPIO controlled)**: a buzzer that is controlled through PWM on a PWM capable GPIO pin(20).
- **12V power supply** terminated to a barrel jack feeding the HW131 power supply that outputs regulated 3.3V and 5V DC. (I only use 3.3V for this project).
- **2x buttons with resistors** for setting an alarm on the clock. Both buttons are connected to the 3.3v rail with 10k ohms pull-up resistors.

![hardware_image](./images/progress3.webp)


## Software

The project is entirely coded in embassy rust. It uses additional functions, crates and libraries, asynchronous tasks, a struct and an enum.

| Library | Description | Usage |
|---------|-------------|-------|
|[ssd1306](https://crates.io/crates/ssd1306)| Crate to interface with SSD1306 OLED display | Control the display |
| [st7735](https://github.com/almindor/st7789) | Display driver for ST7735 LCD |Control the display |
| [embedded_graphics](https://github.com/embedded-graphics/embedded-graphics) | 2D graphics library that is minimal in used resources | Used for writing and drawing to the display |
| [embedded_hal](https://github.com/rust-embedded/embedded-hal)        | Abstraction layer for MCU drivers | Interfaces for all peripherals  |
| [embedded_dht_rs](https://github.com/rust-dd/embedded-dht-rs)       | Temperature/humidity sensor crate | For controlling and reading data from the DHT22 sensor |
| [pwm](https://docs.embassy.dev/embassy-rp/git/rp235xb/pwm/index.html)       | PWM module | For controlling the active buzzer on a precise tone in HZ |
| [cyw43](https://docs.rs/cyw43/latest/cyw43/)       | Driver for the CYW43 Wi-Fi chip on the Pico W | Support for wi-fi station mode and AP mode as well as bluetooth support |
| [heapless](https://github.com/rust-dd/embedded-dht-rs)       | Fixed-capacity collections for no_std | Used for String buffers and messaging, can be instantiated in a static variable|
| [chrono](https://github.com/chronotope/chrono)       | Timezone-aware date and time handling | Used for the clock and the alarm in order to keep track of time accurately |
| [embassy_net](https://docs.embassy.dev/embassy-net/git/default/index.html)       | Async embedded TCP/IP network stack | Used to serve a web interface over Wi-Fi|
| [embassy_rp](https://docs.embassy.dev/embassy-rp/git/rp235xb/index.html) | Access to the pheripherals | Initializing and talking to peripherals|
| [embassy_executor](https://docs.embassy.dev/embassy-rp/git/rp235xb/index.html) | Provides an executor for running asynchronous tasks concurrently | Execute asynchronous tasks concurrently |
| [embassy_time](https://docs.rs/embassy-time/latest/embassy_time/) | Timekeeping, delays and timeouts | Schedule tasks to run at specific times |
| [embassy-sync](https://crates.io/crates/embassy-sync) | Async synchronization primitives | Used for Mutex in screens and sharing data through TCP |
| [display-interface-spi](https://crates.io/crates/display-interface-spi) | SPI display abstraction | Facilitates SPI communication between spi screens and device |
| [static-cell](https://crates.io/crates/static-cell) | Safe static memory allocator | Used to initialize and store static data |
| [defmt](https://github.com/knurling-rs/defmt) | A highly efficient logging framework that targets resource-constrained devices, like microcontrollers | Prints out messages in the terminal (debugging) |

## Links for software source code

<!-- Add a few links that inspired you and that you think you will use for your project -->

1. [SSD 1306 setup with SPI](https://github.com/rickkas7/SSD1306-tutorial)
2. [Pico 2W in kicad](https://github.com/ncarandini/KiCad-RP-Pico)
3. [DHT22 data sheet and crate usage](https://github.com/rust-dd/embedded-dht-rs)
4. [Embedded-graphics examples](https://github.com/embedded-graphics/examples)
5. [Simple rust examples with pico](https://pico.implrust.com/index.html)

