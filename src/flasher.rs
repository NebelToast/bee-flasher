use espflash::{
    connection::{Connection, ResetAfterOperation, ResetBeforeOperation},
    flasher::Flasher,
    target::DefaultProgressCallback,
};
use serialport::UsbPortInfo;
use std::time::Duration;

pub struct FirmwareFlasher {
    flasher: Flasher,
}

impl FirmwareFlasher {
    pub fn new(connection: Connection, baud: u32) -> Result<Self, Box<dyn std::error::Error>> {
        let flasher = Flasher::connect(connection, true, true, false, None, Some(baud))?;
        Ok(Self { flasher })
    }

    pub fn from_port(port_path: &str, baud: u32) -> Result<Self, Box<dyn std::error::Error>> {
        let serial = serialport::new(port_path, 115_200)
            .timeout(Duration::from_secs(3))
            .open_native()?;

        let dummy_port_info = UsbPortInfo {
            vid: 0,
            pid: 0,
            serial_number: None,
            manufacturer: None,
            product: None,
        };

        let connection = Connection::new(
            serial,
            dummy_port_info,
            ResetAfterOperation::NoReset,
            ResetBeforeOperation::NoReset,
            115_200,
        );

        Self::new(connection, baud)
    }

    pub fn flash_firmware(
        &mut self,
        addr: u32,
        data: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        eprintln!("Writing {} bytes to address {:#x}...", data.len(), addr);
        self.flasher
            .write_bin_to_flash(addr, data, &mut DefaultProgressCallback)?;
        eprintln!("Flash succeeded.");
        Ok(())
    }
}
