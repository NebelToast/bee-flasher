# flash_firmware

An automated hardware-in-the-loop ESP32 firmware flasher, serial monitor, and Unity test runner written in Rust, running directly on a Raspberry Pi. It controls the ESP32 strapping pins via Raspberry Pi GPIO, flashes the firmware binary over hardware UART (`/dev/serial0`), and streams serial output live to `stdout`.

## Features

- **Automated Bootloader Entry:** Drives the ESP32 `EN` (reset) and `GPIO0` (boot) pins via Raspberry Pi GPIO (`rpi-pal`) so no physical button presses are required.
- **High-Speed UART Flashing:** Connects to the ESP32 ROM bootloader over `/dev/serial0` at `115,200` baud, uploads the RAM flasher stub, and writes firmware at `460,800` baud via `espflash`.
- **Built-in Serial Monitor:** Opens `/dev/serial0` before resetting the ESP32 so zero boot bytes are missed, then pipes UART logs directly to `stdout`.
- **Unity Test Runner Mode (`test`):** Flashes a Unity test firmware, streams UART output live until Unity prints its summary (`OK` / `FAIL`) or times out, and returns a clean exit code — ideal for PlatformIO remote hardware tests over SSH or CI/CD pipelines.
- **Cable Wiring Self-Test (`cable`):** Automatically verifies `GND`, `EN/RESET`, `ESP32 TX -> Pi RX`, `GPIO0/BOOT`, and `Pi TX -> ESP32 RX` step-by-step and reports which wire is disconnected or miswired.
- **Configurable CLI:** Pins, serial port, baud rate, firmware path, flash offset, and timeout can all be overridden via CLI flags.

## Tech Stack

- **Language:** Rust (2024 Edition)
- **Target:** Raspberry Pi (Linux / AArch64) -> ESP32
- **GPIO Control:** `rpi-pal`
- **Flashing & Serial:** `espflash`, `serialport`
- **CLI:** `clap`

## Hardware Wiring

| Raspberry Pi | ESP32 | Purpose |
|---|---|---|
| `GPIO 18` (Pin 12) | `EN` / `RESET` | 100 ms active-low reset pulse |
| `GPIO 17` (Pin 11) | `GPIO 0` / `BOOT` | Held LOW for ROM bootloader, HIGH for normal boot |
| `TXD0` / `GPIO 14` (Pin 8) | `U0RXD` | UART transmit |
| `RXD0` / `GPIO 15` (Pin 10) | `U0TXD` | UART receive |
| `GND` | `GND` | Common ground |

## Installation

1. Ensure [Rust and Cargo](https://www.rust-lang.org/tools/install) are installed on the Raspberry Pi (or cross-compile for `aarch64-unknown-linux-gnu` using the included `flake.nix` + `cargo-zigbuild`).
2. Enable hardware UART (`/dev/serial0`) and disable the Linux serial login shell (e.g. via `raspi-config`), and ensure your user has access to GPIO (`gpio` group) and UART (`dialout` group).
3. Build the release binary:
   ```bash
   cargo build --release
   ```

## Usage

### Flash & Monitor (`flash`, default)

```bash
# Flash firmware.bin to 0x10000 and open serial monitor (default subcommand)
./flash_firmware
./flash_firmware flash --firmware firmware.bin --offset 0x10000

# Flash and reset without staying attached to serial monitor
./flash_firmware flash --firmware firmware.bin --no-monitor
```

### Run Unity Hardware Tests (`test`)

```bash
# Standalone / CI mode: exits 0 on Unity OK, 1 on FAIL or timeout
./flash_firmware test --firmware firmware.bin --timeout 60

# PlatformIO mode: exits 0 whenever Unity finishes cleanly so PlatformIO parses PASS/FAIL itself
./flash_firmware test --pio-mode --firmware firmware.bin --timeout 90
```

### Verify Hardware Wiring (`cable`)

```bash
./flash_firmware cable
```

Runs three automated checks without flashing:
1. Pulses `EN`/`RESET` with `GPIO0` HIGH and waits for the ESP32 boot banner (`rst:0x...` / `boot:0x...`) → verifies `GND`, `RESET`, and `ESP32 TX -> Pi RX`.
2. Pulls `GPIO0` LOW, pulses `RESET`, and checks for `DOWNLOAD_BOOT` → verifies `BOOT`.
3. Performs an `espflash` ROM bootloader handshake, then reboots the ESP32 back to normal mode → verifies `Pi TX -> ESP32 RX`.

### Global Options

| Flag | Default | Description |
|---|---|---|
| `--port <PATH>` | `/dev/serial0` | Serial device wired to ESP32 UART0 |
| `--reset-pin <BCM>` | `18` | Raspberry Pi BCM GPIO wired to ESP32 `EN`/`RESET` |
| `--boot-pin <BCM>` | `17` | Raspberry Pi BCM GPIO wired to ESP32 `GPIO0`/`BOOT` |
| `--baud <RATE>` | `460800` | Flashing baud rate after ROM stub handshake |

## PlatformIO Remote Hardware Testing (over SSH)

You can run `pio test` locally on your machine without installing PlatformIO on the Raspberry Pi. PlatformIO builds the test firmware locally, copies it to the Pi via `scp`, and streams Unity results back over `ssh`:

```ini
[env:test-my-module-pi]
extends = env:test-my-module
upload_protocol = custom
upload_command = scp $SOURCE user@raspberrypi:~/firmware.bin
test_testing_command =
    ssh
    user@raspberrypi
    ~/flash_firmware test --pio-mode --firmware firmware.bin --timeout 90
```

Then run:

```bash
pio test -e test-my-module-pi
```

`--pio-mode` ensures `flash_firmware` returns exit code `0` after a clean Unity run (even when a test fails), allowing PlatformIO to parse and display the individual `FAILED` test cases instead of aborting with `ERRORED` — while `pio test` itself still exits non-zero on failure.

## Modules

- **`src/main.rs`**: `clap` CLI (`flash` / `test` / `cable` subcommands), orchestration, and exit-code handling.
- **`src/gpio.rs` (`GpioSetup`)**: Controls `EN` and `GPIO0` timing sequences to enter/exit bootloader mode (with `Drop` guard releasing `GPIO0` HIGH on panic/exit) and implements the `test_rx_rst` / `test_boot` wiring checks.
- **`src/flasher.rs` (`FirmwareFlasher`)**: Connects to the serial port via `espflash` and writes firmware binaries to the target flash offset.
- **`src/monitor.rs` (`SerialMonitor`)**: Streams raw UART output (`115,200` baud) to `stdout` (`serial_loop`) or runs line-buffered Unity test monitoring with timeout handling (`run_unity_tests`).
