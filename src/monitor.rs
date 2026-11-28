use serialport::TTYPort;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    time::{Duration, Instant},
};

pub struct SerialMonitor {
    port: TTYPort,
    stdout: io::Stdout,
    buf: [u8; 1024],
}

impl SerialMonitor {
    pub fn from_port(port_name: &str, baud_rate: u32) -> Result<Self, Box<dyn std::error::Error>> {
        let port = serialport::new(port_name, baud_rate)
            .timeout(Duration::from_millis(200))
            .open_native()?;

        Ok(Self {
            port,
            stdout: io::stdout(),
            buf: [0u8; 1024],
        })
    }

    pub fn serial_loop(mut self) -> Result<(), Box<dyn std::error::Error>> {
        loop {
            match self.port.read(&mut self.buf) {
                Ok(n) if n > 0 => {
                    self.stdout.write_all(&self.buf[..n])?;
                    self.stdout.flush()?;
                }
                Ok(_) => {}
                Err(e)
                    if e.kind() == io::ErrorKind::TimedOut
                        || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
    }


    pub fn run_unity_tests(
        mut self,
        timeout_secs: u64,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let start = Instant::now();
        let mut reader = BufReader::new(self.port);
        let mut line_bytes = Vec::new();
        let mut saw_summary = false;

        while start.elapsed() < Duration::from_secs(timeout_secs) {
            match reader.read_until(b'\n', &mut line_bytes) {
                Ok(0) => continue,
                Ok(_) => {
                    self.stdout.write_all(&line_bytes)?;
                    self.stdout.flush()?;

                    let text = String::from_utf8_lossy(&line_bytes);
                    let text = text.trim();

                    if text.contains("Guru Meditation Error")
                        || text.contains("abort() was called")
                    {
                        return Err(format!("ESP32 crashed during test run: {text}").into());
                    }

                    if saw_summary && !text.is_empty() {
                        return Ok(text == "OK");
                    }
                    if text.contains("Tests")
                        && text.contains("Failures")
                        && text.contains("Ignored")
                    {
                        saw_summary = true;
                    }
                    line_bytes.clear();
                }
                Err(e)
                    if e.kind() == io::ErrorKind::TimedOut
                        || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }

        Err(format!("Timed out after {timeout_secs}s waiting for Unity tests").into())
    }
}
