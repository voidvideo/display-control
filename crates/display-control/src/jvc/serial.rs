//! OS port enumeration, with no projector probes or writes.
use crate::{Error, Result, Transmission};
use serde::Serialize;
#[derive(Debug, Serialize)]
pub struct SerialPort {
    pub name: String,
    pub usb: Option<UsbAdapter>,
}
#[derive(Debug, Serialize)]
pub struct UsbAdapter {
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial_number: Option<String>,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
}
pub fn serial_ports() -> Result<Vec<SerialPort>> {
    tokio_serial::available_ports()
        .map_err(|source| Error::Transport {
            transmission: Transmission::NotAttempted,
            source: source.into(),
        })
        .map(|ports| {
            ports
                .into_iter()
                .map(|port| {
                    let usb = match port.port_type {
                        tokio_serial::SerialPortType::UsbPort(info) => Some(UsbAdapter {
                            vendor_id: info.vid,
                            product_id: info.pid,
                            serial_number: info.serial_number,
                            manufacturer: info.manufacturer,
                            product: info.product,
                        }),
                        tokio_serial::SerialPortType::BluetoothPort
                        | tokio_serial::SerialPortType::PciPort
                        | tokio_serial::SerialPortType::Unknown => None,
                    };
                    SerialPort {
                        name: port.port_name,
                        usb,
                    }
                })
                .collect()
        })
}
