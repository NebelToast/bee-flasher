use rpi_pal::gpio::{Gpio, OutputPin};
use serialport::SerialPort;
use std::io::{self, BufRead, BufReader};
use std::thread;
use std::time::{Duration, Instant};

pub struct GpioSetup {
    reset_pin: OutputPin,
    flash_pin: OutputPin,
}

impl GpioSetup {
    pub fn new(reset_pin_number: u8, flash_pin_number: u8) -> Self {
        let gpio = Gpio::new().expect("Couldn't create Gpio");
        let reset_pin = gpio
            .get(reset_pin_number)
            .expect("Couldn't get pin")
            .into_output();
        let flash_pin = gpio
            .get(flash_pin_number)
            .expect("Couldn't get pin")
            .into_output();
        Self {
            reset_pin,
            flash_pin,
        }
    }

    pub fn enter_flashingmode(&mut self) {
        self.flash_pin.set_low();
        self.reset();
        thread::sleep(Duration::from_millis(100));
    }

    pub fn reset(&mut self) {
        self.reset_pin.set_low();
        thread::sleep(Duration::from_millis(100));
        self.reset_pin.set_high();
        thread::sleep(Duration::from_millis(100));
    }

    pub fn exit_flashingmode(&mut self) {
        self.flash_pin.set_high();
        self.reset();
    }
    pub fn test_rx_rst(&mut self, port: &str) -> Result<(), Box<dyn std::error::Error>> {
        let port = serialport::new(port, 115_200)
            .timeout(Duration::from_millis(200))
            .open_native()?;
        port.clear(serialport::ClearBuffer::Input)?;

        self.flash_pin.set_high();
        self.reset();

        let start = Instant::now();
        let mut reader = BufReader::new(port);
        let mut line_bytes = Vec::new();

        while start.elapsed() < Duration::from_secs(2) {
            match reader.read_until(b'\n', &mut line_bytes) {
                Ok(0) => continue,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&line_bytes);
                    if text.contains("rst:0x") && text.contains("boot:0x") {
                        drop(reader);
                        return Ok(());
                    }
                    line_bytes.clear();
                }
                Err(e)
                    if e.kind() == io::ErrorKind::TimedOut
                        || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }

        Err("No ESP32 boot banner received (check GND, EN/RESET, and TX->RX)".into())
    }

    pub fn test_boot(&mut self, port: &str) -> Result<(), Box<dyn std::error::Error>> {
        let port = serialport::new(port, 115_200)
            .timeout(Duration::from_millis(200))
            .open_native()?;
        port.clear(serialport::ClearBuffer::Input)?;

        self.enter_flashingmode();

        let start = Instant::now();
        let mut reader = BufReader::new(port);
        let mut line_bytes = Vec::new();

        while start.elapsed() < Duration::from_secs(2) {
            match reader.read_until(b'\n', &mut line_bytes) {
                Ok(0) => continue,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&line_bytes);
                    if text.contains("rst:0x")
                        && text.contains("boot:0x")
                        && text.contains("DOWNLOAD_BOOT")
                    {
                        drop(reader);
                        return Ok(());
                    }
                    line_bytes.clear();
                }
                Err(e)
                    if e.kind() == io::ErrorKind::TimedOut
                        || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
        self.exit_flashingmode();
        Err("No ESP32 flashing mode boot banner received (check BOOT/Flash pin)".into())
    }
}

impl Drop for GpioSetup {
    fn drop(&mut self) {
        self.flash_pin.set_high();
    }
}
