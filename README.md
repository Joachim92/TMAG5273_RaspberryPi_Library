# TMAG5273 RaspberryPi Library

This Raspberry Pi library reads the Texas Instruments TMAG5273 low-power linear 3D Hall-effect sensor over I2C. The Rust crate supports basic XYZ and temperature readings and XY angle calculations.

This is based on the [SparkFun TMAG5273 Arduino Library](https://github.com/sparkfun/SparkFun_TMAG5273_Arduino_Library).

## How to connect sensor to RaspberryPi

| Name |Pin | Qwiic Color |
| ----------- | ----------- | ----------- |
| 3.3v | 1 | red |
| SDA (Data) | 3 | blue |
| SCL (Clock) | 5 | yellow |
| GND | 9 | black |

[RaspberryPi Pinout](https://pinout.xyz/pinout/i2c)

## Ensure i2c is enabled and working
```
sudo apt-get install i2c-tools
sudo i2cdetect -y 1
```

## Run the Rust examples

On Raspberry Pi OS, enable I2C and use a current stable Rust toolchain with Cargo. The examples use `/dev/i2c-1` and the SparkFun board's default address, `0x22`. Run them from the repository root with a user that can access the I2C device.

```sh
cargo run --locked --example basic_readings
cargo run --locked --example angle_calculations
```

`basic_readings` prints XYZ magnetic field in mT and temperature in °C every 300 ms. `angle_calculations` prints the sensor's XY angle in degrees every second using XYX sampling and 32× averaging. Press Ctrl-C to place the sensor in standby before exiting. Use one example at a time because each configures the sensor on startup.

## Setup Python project
From the main folder path execcute the following commands.
```
python3 -m venv .venv
source .venv/bin/activate
pip3 install smbus2
pip3 install -e .
```

# Run an example
```
python3 examples/Example1_BasicReadings.py
```

## Additional References
[SparkFun Qwiic Hall Effect Sensor TMAG5273](https://docs.sparkfun.com/SparkFun_Qwiic_Hall_Effect_Sensor_TMAG5273/introduction/)


