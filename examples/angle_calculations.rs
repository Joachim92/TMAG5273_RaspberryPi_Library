mod common;

use std::error::Error;
use std::time::Duration;
use tmag5273::MeasurementMode;

fn main() -> Result<(), Box<dyn Error>> {
    common::run(MeasurementMode::XyAngle, Duration::from_secs(1), |sensor| {
        println!("angleCalculation: {:.4}", sensor.read_angle_degrees()?);
        Ok(())
    })
}
