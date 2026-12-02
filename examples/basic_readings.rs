mod common;

use std::error::Error;
use std::time::Duration;
use tmag5273::MeasurementMode;

fn main() -> Result<(), Box<dyn Error>> {
    common::run(
        MeasurementMode::Basic,
        Duration::from_millis(300),
        |sensor| {
            let reading = sensor.read_basic()?;
            println!(
                "Data - Magnetic: [ X: {:.4}, Y: {:.4}, Z: {:.4} ] mT, Temp: {:.2} °C",
                reading.x_mt, reading.y_mt, reading.z_mt, reading.temperature_c
            );
            Ok(())
        },
    )
}
