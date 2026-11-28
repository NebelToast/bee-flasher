use serialport::TTYPort;
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    time::{Duration, Instant},
};

struct UnityCase {
    classname: String,
    name: String,
    status: String,
    message: String,
}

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
        junit_path: Option<&Path>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let start = Instant::now();
        let mut reader = BufReader::new(self.port);
        let mut line_bytes = Vec::new();
        let mut saw_summary = false;
        let mut cases: Vec<UnityCase> = Vec::new();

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
                        let msg = format!("ESP32 crashed during test run: {text}");
                        if let Some(path) = junit_path {
                            cases.push(UnityCase {
                                classname: "esp32".to_string(),
                                name: "runtime_crash".to_string(),
                                status: "FAIL".to_string(),
                                message: msg.clone(),
                            });
                            write_junit_xml(path, &cases)?;
                        }
                        return Err(msg.into());
                    }

                    if let Some(case) = parse_unity_case(text) {
                        cases.push(case);
                    }

                    if saw_summary && !text.is_empty() {
                        if let Some(path) = junit_path {
                            write_junit_xml(path, &cases)?;
                        }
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

        let msg = format!("Timed out after {timeout_secs}s waiting for Unity tests");
        if let Some(path) = junit_path {
            cases.push(UnityCase {
                classname: "esp32".to_string(),
                name: "test_timeout".to_string(),
                status: "FAIL".to_string(),
                message: msg.clone(),
            });
            write_junit_xml(path, &cases)?;
        }
        Err(msg.into())
    }
}


fn parse_unity_case(line: &str) -> Option<UnityCase> {
    let parts: Vec<&str> = line.splitn(5, ':').collect();
    if parts.len() < 4 {
        return None;
    }
    parts[1].trim().parse::<u32>().ok()?;
    let status = parts[3].trim();
    if !matches!(status, "PASS" | "FAIL" | "IGNORE") {
        return None;
    }

    let classname = Path::new(parts[0].trim())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(parts[0].trim())
        .to_string();

    Some(UnityCase {
        classname,
        name: parts[2].trim().to_string(),
        status: status.to_string(),
        message: parts.get(4).map(|s| s.trim()).unwrap_or("").to_string(),
    })
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn write_junit_xml(path: &Path, cases: &[UnityCase]) -> io::Result<()> {
    let failures = cases.iter().filter(|c| c.status == "FAIL").count();
    let skipped = cases.iter().filter(|c| c.status == "IGNORE").count();

    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuite name=\"esp32-unity\" tests=\"{}\" failures=\"{}\" skipped=\"{}\">\n",
        cases.len(),
        failures,
        skipped
    );

    for c in cases {
        let class = xml_escape(&c.classname);
        let name = xml_escape(&c.name);
        match c.status.as_str() {
            "FAIL" => {
                let msg = xml_escape(&c.message);
                xml.push_str(&format!(
                    "  <testcase classname=\"{class}\" name=\"{name}\">\n    <failure message=\"{msg}\"/>\n  </testcase>\n"
                ));
            }
            "IGNORE" => {
                let msg = xml_escape(&c.message);
                xml.push_str(&format!(
                    "  <testcase classname=\"{class}\" name=\"{name}\">\n    <skipped message=\"{msg}\"/>\n  </testcase>\n"
                ));
            }
            _ => {
                xml.push_str(&format!(
                    "  <testcase classname=\"{class}\" name=\"{name}\"/>\n"
                ));
            }
        }
    }

    xml.push_str("</testsuite>\n");
    fs::write(path, xml)
}
