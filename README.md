# flash_firmware

An automated hardware-in-the-loop ESP32 firmware flasher and serial monitor written in Rust, running directly on a Raspberry Pi. It controls the ESP32 strapping pins via Raspberry Pi GPIO, flashes the firmware binary over hardware UART (`/dev/serial0`), and immediately attaches a live serial monitor.

## Features

- **Automated Bootloader Entry:** Drives the ESP32 `EN` (reset) and `GPIO0` (boot) pins via Raspberry Pi GPIO (`rpi-pal`) so no physical button presses are required.
- **High-Speed UART Flashing:** Connects to the ESP32 ROM bootloader over `/dev/serial0` at `115,200` baud, uploads the RAM flasher stub, and writes firmware at `460,800` baud via `espflash`.
- **Built-in Serial Monitor:** Releases `GPIO0`, resets the ESP32 into application mode, and pipes `/dev/serial0` output directly to `stdout`.

## Tech Stack

- **Language:** Rust (2024 Edition)
- **Target:** Raspberry Pi (Linux) -> ESP32
- **GPIO Control:** `rpi-pal`
- **Flashing & Serial:** `espflash`, `serialport`

## Hardware Wiring

| Raspberry Pi | ESP32 | Purpose |
|---|---|---|
| `GPIO 18` (Pin 12) | `EN` / `RESET` | 100 ms active-low reset pulse |
| `GPIO 17` (Pin 11) | `GPIO 0` / `BOOT` | Held LOW for ROM bootloader, HIGH for normal boot |
| `TXD0` / `GPIO 14` (Pin 8) | `U0RXD` | UART transmit |
| `RXD0` / `GPIO 15` (Pin 10) | `U0TXD` | UART receive |
| `GND` | `GND` | Common ground |

## Installation

1. Ensure [Rust and Cargo](https://www.rust-lang.org/tools/install) are installed directly on the Raspberry Pi.
2. Enable hardware UART (`/dev/serial0`) and disable the Linux serial login shell (e.g. via `raspi-config`), and ensure your user has access to GPIO (`gpio` group) and UART (`dialout` group).
3. Place the compiled ESP32 application binary as `firmware.bin` in the project root (flashed at offset `0x10000`).

## Usage

Build and run directly on the Raspberry Pi:

```bash
cargo run --release
```

Or build the release binary first and execute it directly:

```bash
cargo build --release
./target/release/flash_firmware
```

The tool will automatically put the ESP32 into ROM bootloader mode, flash `firmware.bin` to `0x10000`, reset the chip into normal execution mode, and stream UART logs (`115,200` baud) to `stdout`.

## Modules

- **`src/gpio.rs` (`GpioSetup`)**: Controls `EN` and `GPIO0` timing sequences to enter and exit bootloader mode.
- **`src/flasher.rs` (`FirmwareFlasher`)**: Connects to `/dev/serial0` via `espflash` and writes `firmware.bin` at `0x10000`.
- **`src/monitor.rs` (`SerialMonitor`)**: Streams raw UART output from `/dev/serial0` (`115,200` baud) to `stdout`.
