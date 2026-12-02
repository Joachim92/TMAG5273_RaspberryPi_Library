use std::error::Error;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use tmag5273::{MeasurementMode, Tmag5273, DEFAULT_ADDRESS};

pub fn run(
    mode: MeasurementMode,
    interval: Duration,
    print_reading: impl Fn(&Tmag5273) -> io::Result<()>,
) -> Result<(), Box<dyn Error>> {
    static INTERRUPTED: AtomicBool = AtomicBool::new(false);
    let main_thread = thread::current();
    ctrlc::set_handler(move || {
        INTERRUPTED.store(true, Ordering::Relaxed);
        main_thread.unpark();
    })?;

    let mut sensor = Tmag5273::open(1, DEFAULT_ADDRESS)?;
    let readings = (|| {
        sensor.start(mode)?;
        // Allow the first conversion to finish before reading.
        thread::park_timeout(interval);
        while !INTERRUPTED.load(Ordering::Relaxed) {
            print_reading(&sensor)?;
            thread::park_timeout(interval);
        }
        Ok::<(), io::Error>(())
    })();

    let standby = sensor.standby();
    if let Err(error) = readings {
        if let Err(standby_error) = standby {
            eprintln!("Could not put the sensor in standby: {standby_error}");
        }
        return Err(error.into());
    }
    Ok(standby?)
}
