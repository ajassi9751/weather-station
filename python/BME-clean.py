# Import modules for time and to access sensor
import time
from smbus import SMBus
from bme280 import BME280

# Initialise the BME280
bus = SMBus(1)
bme280 = BME280(i2c_dev=bus)

# The first read resets the sensor and returns before a measurement is finished,
# so throw it away and wait for real values (a measurement takes about 0.1 s)
bme280.get_temperature()
time.sleep(1)

# Get data
temperature = bme280.get_temperature()
pressure = bme280.get_pressure()
humidity = bme280.get_humidity()
# Print
print('{}\n{}\n{}'.format(temperature, humidity, pressure))
