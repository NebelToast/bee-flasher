mod flasher;
mod gpio;
mod monitor;

use clap::{Parser, Subcommand};
use flasher::FirmwareFlasher;
use gpio::GpioSetup;
use monitor::SerialMonitor;
use std::{fs, path::PathBuf, process::ExitCode, thread, time::Duration};

#[derive(Parser)]
#[command(name = "flash_firmware", about = "ESP32 hardware flasher")]
struct Cli {
    #[arg(long, global = true, default_value = "/dev/serial0")]
    port: String,

    #[arg(long, global = true, default_value_t = 18)]
    reset_pin: u8,

    #[arg(long, global = true, default_value_t = 17)]
    boot_pin: u8,

    #[arg(long, global = true, default_value_t = 460_800)]
    baud: u32,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    Flash {
        #[arg(long, default_value = "firmware.bin")]
        firmware: PathBuf,

        #[arg(long, default_value = "0x10000", value_parser = parse_offset)]
        offset: u32,

        #[arg(long)]
        no_monitor: bool,
    },

    Test {
        #[arg(long, default_value = "firmware.bin")]
        firmware: PathBuf,

        #[arg(long, default_value = "0x10000", value_parser = parse_offset)]
        offset: u32,

        #[arg(long, default_value_t = 60)]
        timeout: u64,

        #[arg(long)]
        pio_mode: bool,

        #[arg(long)]
        junit: Option<PathBuf>,
    },
    Cable,
}

fn parse_offset(s: &str) -> Result<u32, String> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).map_err(|e| format!("Invalid hex offset '{s}': {e}"))
    } else {
        s.parse::<u32>()
            .map_err(|e| format!("Invalid offset '{s}': {e}"))
    }
}

fn connect_flasher_with_retry(
    gpio: &mut GpioSetup,
    port: &str,
    baud: u32,
    attempts: u8,
) -> Result<FirmwareFlasher, Box<dyn std::error::Error>> {
    let mut last_err = None;
    for attempt in 1..=attempts {
        gpio.enter_flashingmode();
        match FirmwareFlasher::from_port(port, baud) {
            Ok(flasher) => return Ok(flasher),
            Err(err) => {
                eprintln!("Bootloader handshake attempt {attempt}/{attempts} failed: {err}");
                last_err = Some(err);
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
    Err(last_err.unwrap())
}

fn flash_binary(
    gpio: &mut GpioSetup,
    port: &str,
    baud: u32,
    firmware: &PathBuf,
    offset: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let bin_data = fs::read(firmware)?;
    let mut flasher = connect_flasher_with_retry(gpio, port, baud, 3)?;
    flasher.flash_firmware(offset, &bin_data)?;
    Ok(())
}

fn run(cli: Cli) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut gpio = GpioSetup::new(cli.reset_pin, cli.boot_pin);

    match cli.command.unwrap_or(Commands::Flash {
        firmware: PathBuf::from("firmware.bin"),
        offset: 0x10000,
        no_monitor: false,
    }) {
        Commands::Flash {
            firmware,
            offset,
            no_monitor,
        } => {
            flash_binary(&mut gpio, &cli.port, cli.baud, &firmware, offset)?;
            if no_monitor {
                gpio.exit_flashingmode();
                return Ok(ExitCode::SUCCESS);
            }
            let monitor = SerialMonitor::from_port(&cli.port, 115_200)?;
            gpio.exit_flashingmode();
            monitor.serial_loop()?;
            Ok(ExitCode::SUCCESS)
        }

        Commands::Test {
            firmware,
            offset,
            timeout,
            pio_mode,
            junit,
        } => {
            flash_binary(&mut gpio, &cli.port, cli.baud, &firmware, offset)?;
            let monitor = SerialMonitor::from_port(&cli.port, 115_200)?;
            gpio.exit_flashingmode();

            let passed = monitor.run_unity_tests(timeout, junit.as_deref())?;
            if passed || pio_mode {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::FAILURE)
            }
        }
        Commands::Cable => {
            gpio.test_rx_rst(&cli.port)?;
            println!("RX and RST is working");
            gpio.test_boot(&cli.port)?;
            println!("BOOT is working");
            let tx_res = FirmwareFlasher::from_port(&cli.port, 115_200);
            gpio.exit_flashingmode();
            tx_res.map_err(|e| format!("TX connection failed (check Pi TX -> ESP32 RX): {e}"))?;
            println!("TX worked, everything is connected right");

            Ok(ExitCode::SUCCESS)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}
