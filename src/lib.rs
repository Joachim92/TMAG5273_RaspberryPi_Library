//! Raspberry Pi driver for the TMAG5273 basic and XY angle reading workflows.
//! Based on the SparkFun TMAG5273 Arduino Library. See LICENSE-SparkFun.

use std::io;

use rppal::i2c::I2c;

pub const DEFAULT_ADDRESS: u16 = 0x22;

const DEVICE_CONFIG_1: u8 = 0x00;
const DEVICE_CONFIG_2: u8 = 0x01;
const SENSOR_CONFIG_1: u8 = 0x02;
const SENSOR_CONFIG_2: u8 = 0x03;
const TEMPERATURE_CONFIG: u8 = 0x07;
const DEVICE_ID: u8 = 0x0d;
const TEMPERATURE_RESULT: u8 = 0x10;
const ANGLE_RESULT: u8 = 0x19;
const DEVICE_STATUS: u8 = 0x1c;

const OPERATING_MODE_MASK: u8 = 0b0000_0011;
const LOW_NOISE_MASK: u8 = 0b0001_0000;
const AVERAGING_MASK: u8 = 0b0001_1100;
const CHANNEL_MASK: u8 = 0b1111_0000;
const ANGLE_AND_RANGE_MASK: u8 = 0b0000_1111;

#[derive(Clone, Copy, Debug)]
pub enum MeasurementMode {
    Basic,
    XyAngle,
}

#[derive(Clone, Copy, Debug)]
pub struct BasicReading {
    pub x_mt: f32,
    pub y_mt: f32,
    pub z_mt: f32,
    pub temperature_c: f32,
}

pub struct Tmag5273 {
    i2c: I2c,
    low_range_mt: f32,
}

impl Tmag5273 {
    /// Opens the Pi's I²C bus and checks the sensor identity before changing settings.
    pub fn open(bus: u8, address: u16) -> io::Result<Self> {
        let mut i2c = I2c::with_bus(bus).map_err(io::Error::other)?;
        i2c.set_slave_address(address).map_err(io::Error::other)?;

        let mut identity = [0; 3];
        i2c.write_read(&[DEVICE_ID], &mut identity)
            .map_err(io::Error::other)?;
        let manufacturer = u16::from_le_bytes([identity[1], identity[2]]);
        if manufacturer != 0x5449 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unexpected TMAG5273 manufacturer ID {manufacturer:#06x}"),
            ));
        }

        let low_range_mt = match identity[0] & 0x03 {
            1 => 40.0,
            2 => 133.0,
            version => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Unsupported TMAG5273 device version {version}"),
                ));
            }
        };
        Ok(Self { i2c, low_range_mt })
    }

    /// Selects the lower magnetic range and starts continuous measurements.
    pub fn start(&mut self, mode: MeasurementMode) -> io::Result<()> {
        self.standby()?;
        let (averaging, channels, angle) = match mode {
            MeasurementMode::Basic => (0, 0x70, 0),
            MeasurementMode::XyAngle => (5 << 2, 0x80, 1 << 2),
        };
        self.update_register(DEVICE_CONFIG_1, AVERAGING_MASK, averaging)?;
        self.update_register(SENSOR_CONFIG_1, CHANNEL_MASK, channels)?;
        self.update_register(SENSOR_CONFIG_2, ANGLE_AND_RANGE_MASK, angle)?;
        self.update_register(TEMPERATURE_CONFIG, 1, 1)?;
        self.update_register(DEVICE_CONFIG_2, LOW_NOISE_MASK, 0)?;

        let [status] = self.read(DEVICE_STATUS)?;
        if status & 0x0f != 0 {
            return Err(io::Error::other(format!(
                "TMAG5273 device status {status:#04x}"
            )));
        }
        self.update_register(DEVICE_CONFIG_2, OPERATING_MODE_MASK, 2)
    }

    /// Reads temperature and all three axes after starting in Basic mode.
    pub fn read_basic(&self) -> io::Result<BasicReading> {
        let [t_hi, t_lo, x_hi, x_lo, y_hi, y_lo, z_hi, z_lo] = self.read(TEMPERATURE_RESULT)?;
        Ok(BasicReading {
            x_mt: magnetic_mt([x_hi, x_lo], self.low_range_mt),
            y_mt: magnetic_mt([y_hi, y_lo], self.low_range_mt),
            z_mt: magnetic_mt([z_hi, z_lo], self.low_range_mt),
            temperature_c: temperature_c([t_hi, t_lo]),
        })
    }

    /// Reads the XY angle in degrees after starting in XyAngle mode.
    pub fn read_angle_degrees(&self) -> io::Result<f32> {
        Ok(angle_degrees(self.read(ANGLE_RESULT)?))
    }

    /// Stops continuous measurements.
    pub fn standby(&mut self) -> io::Result<()> {
        self.update_register(DEVICE_CONFIG_2, OPERATING_MODE_MASK, 0)
    }

    fn read<const N: usize>(&self, register: u8) -> io::Result<[u8; N]> {
        let mut data = [0; N];
        self.i2c
            .write_read(&[register], &mut data)
            .map_err(io::Error::other)?;
        Ok(data)
    }

    fn update_register(&mut self, register: u8, mask: u8, value: u8) -> io::Result<()> {
        let [current] = self.read(register)?;
        let next = (current & !mask) | (value & mask);
        self.i2c
            .smbus_write_byte(register, next)
            .map_err(io::Error::other)
    }
}

fn magnetic_mt(bytes: [u8; 2], range_mt: f32) -> f32 {
    f32::from(i16::from_be_bytes(bytes)) * range_mt / 32768.0
}

fn temperature_c(bytes: [u8; 2]) -> f32 {
    25.0 + (f32::from(i16::from_be_bytes(bytes)) - 17508.0) / 60.1
}

fn angle_degrees(bytes: [u8; 2]) -> f32 {
    f32::from(u16::from_be_bytes(bytes) & 0x1fff) / 16.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magnetic_conversion_uses_signed_samples_and_variant_range() {
        assert_eq!(magnetic_mt([0x40, 0x00], 40.0), 20.0);
        assert_eq!(magnetic_mt([0xc0, 0x00], 40.0), -20.0);
        assert_eq!(magnetic_mt([0x80, 0x00], 133.0), -133.0);
    }

    #[test]
    fn temperature_conversion_uses_signed_samples() {
        assert_eq!(temperature_c(17508_i16.to_be_bytes()), 25.0);
        assert!(temperature_c([0xff, 0xff]) < 25.0);
    }

    #[test]
    fn angle_conversion_keeps_fraction_and_ignores_reserved_bits() {
        assert_eq!(angle_degrees([0xe5, 0xa8]), 90.5);
    }
}
