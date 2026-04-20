from fastapi import FastAPI, Request
from fastapi.responses import HTMLResponse, JSONResponse
from fastapi.templating import Jinja2Templates
from fastapi.staticfiles import StaticFiles
import redis
from enum import Enum
from datetime import datetime, date
from datetime import time as dt_time
import time
from pydantic import BaseModel

# redis documents
measurements_set = "measurements"
refills_set = "refills"

tank_liters = 300

class Period(Enum):
    SECOND = 1
    DAY = 86400
    WEEK = 86400*7
    MONTH = 86400*30

app = FastAPI()

app.mount("/static", StaticFiles(directory="app/static"), name="static")

templates = Jinja2Templates(directory="app/templates")


def double_to_date(time) -> str:
    return datetime.fromtimestamp(time).strftime('%d-%b-%Y %H:%M:%S')


def get_dummy_measurement():
    ts = time.time()
    return { 
        "time": ts,
        "time_as_text": double_to_date(ts),
        "temperature": 20,
        "level": 80,
        "liters": 240
    }


def get_dummy_refill():
    ts = time.time()
    return {
        "time": ts,
        "time_as_text": double_to_date(ts), 
        "level": 80,
        "liters": 240
    }


def get_latest_refill(r):
    refills = r.zrevrange(refills_set, 0, 0)
    if not refills:
        return get_dummy_refill()
    latest_refill_key = refills[0]
    latest_refill = r.json().get(latest_refill_key)
    return latest_refill


def level_to_liters(level) -> int:
    return int((level/100) * tank_liters)


def get_latest_measurement(r):
    measurements = r.zrevrange(measurements_set, 0, 0)
    if not measurements:
        return get_dummy_measurement()
    latest_measurement_key = measurements[0]
    latest_measurement = r.json().get(latest_measurement_key)
    return latest_measurement


def calculate_avg_consumption(latest_refill, latest_measurement, period: Period) -> int:
    """in liters"""
    start_time = latest_refill['time']
    start_level = latest_refill['level']
    level_diff = start_level - latest_measurement['level']
    litters_diff = level_to_liters(level_diff)
    time_diff_seconds = latest_measurement['time'] - start_time
    time_diff_period = time_diff_seconds / period.value

    if time_diff_period == 0:
        return 0
    return (litters_diff) / time_diff_period


def when_gas_will_be_empty(ts, liters, consumption_per_second):
    if consumption_per_second == 0:
        return "Not enough data"
    seconds_left = liters / consumption_per_second
    empty_time = ts + seconds_left
    return datetime.fromtimestamp(empty_time).strftime('%d-%b-%Y')


def get_measurements_since_last_refill(r, latest_refill, latest_measurement) -> list:
    measurement_ids = r.zrangebyscore(measurements_set, latest_refill['time'], latest_measurement['time'])
    measurements = []
    seen_days = set()

    for id in measurement_ids:
        measurement = r.json().get(id)
        day = datetime.fromtimestamp(measurement['time']).date()
        if day not in seen_days:
            seen_days.add(day)
            measurements.append(measurement)
    return measurements


def calculate_avg_consumption_between_dates(r, start_date: date, end_date:date) -> str:
    # Validate input dates ---
    if (end_date <= start_date):
        return "end_date must be newer than start date"

    refill_keys = r.zrevrange(refills_set, 0, -1)

    prev_refill_date = None
    next_refill_date = None

    for refill_key in refill_keys:
        refill = r.json().get(refill_key)
        refill_ts = refill['time']
        refill_date = date.fromtimestamp(refill_ts)

        if prev_refill_date == None and start_date > refill_date:
            prev_refill_date = refill_date

        if start_date < refill_date:
            next_refill_date = refill_date

    if (prev_refill_date == None):
        error_msg = f"There is no data before {next_refill_date}. Please select different dates."
        return error_msg
    
    if next_refill_date == None:
        next_refill_date = date.today()
    
    if end_date < prev_refill_date or end_date > next_refill_date:
        error_msg = f"The start and end dates are not in the same refill timespan. Please select different dates. refill_one: [{prev_refill_date}], refill_two: [{next_refill_date}]"
        return error_msg
    # Dates validated ---

    # start date measurement
    start_of_the_day = datetime.combine(start_date, dt_time.min).timestamp()
    end_of_the_day = datetime.combine(start_date, dt_time.max).timestamp()
    measurement_keys = r.zrevrangebyscore(measurements_set, end_of_the_day, start_of_the_day)
    first_measurement_of_the_day = r.json().get(measurement_keys[-1])
    start_liters = first_measurement_of_the_day['liters']

    # end date measurement
    start_of_the_day = datetime.combine(end_date, dt_time.min).timestamp()
    end_of_the_day = datetime.combine(end_date, dt_time.max).timestamp()
    measurement_keys = r.zrevrangebyscore(measurements_set, end_of_the_day, start_of_the_day)
    last_measurement_of_the_day = r.json().get(measurement_keys[0])
    end_liters = last_measurement_of_the_day['liters']

    delta = end_date - start_date
    days_difference = delta.days
    litters_dif = start_liters - end_liters
    result = litters_dif / days_difference
    return f"{result:.2f}"


@app.get("/", response_class=HTMLResponse)
def home(request: Request):
    r = redis.Redis(host='localhost', port='6379', decode_responses=True)
    latest_refill = get_latest_refill(r)
    latest_measurement = get_latest_measurement(r)
    average_consumption = calculate_avg_consumption(latest_refill, latest_measurement, Period.SECOND)
    gas_empty_on = when_gas_will_be_empty(latest_measurement['time'], latest_measurement['liters'], average_consumption)
    measurements = get_measurements_since_last_refill(r, latest_refill, latest_measurement)
    labels = [m["time_as_text"][:6] for m in measurements]
    values = [m["level"] for m in measurements]

    r.close()

    return templates.TemplateResponse(
        "index.html",
        {
            "request": request,
            "latest_measurement": latest_measurement,
            "latest_refill": latest_refill,
            "average_consumption": average_consumption,
            "gas_empty_on": gas_empty_on,
            "measurements": measurements,
            "labels": labels,
            "values": values
        }
    )


class DateRange(BaseModel):
    start: str
    end: str


@app.post("/consumption_between_dates", response_class=JSONResponse)
def home2(data: DateRange):
    r = redis.Redis(host='localhost', port='6379', decode_responses=True)
    start_date = date.fromisoformat(data.start)
    end_date = date.fromisoformat(data.end)
    daily_consumption = calculate_avg_consumption_between_dates(r, start_date, end_date)
    r.close()

    return JSONResponse(content={
        "daily_consumption": daily_consumption,
    });