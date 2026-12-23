#include "wind_speed.h"
#include "pi.h"
#if USE_PI == 1
#include <wiringPi.h>
#include <stdio.h>
#include <time.h>
#include <math.h>
#include "test.h"

// CHANNEL and MEASURE_SECONDS have to be the same as PIN and MEASURE_SECONDS in src/c/wind_speed.rs
// The GPIO pin of the infrared sensor that sees the anemometer turn, pin 12 on the Pi
#define CHANNEL 18
// How long to count rotations
#define MEASURE_SECONDS 10
// Time between looking at the sensor, short enough to not miss a rotation
#define POLL_MICROSECONDS 1000
// Distance between the centers of two opposite cups, not between their outer edges (that is 135 mm)
// It is from the CAD file of the spinner (newspinner.stl). Measure it again if the spinner is changed,
// because the wind speed is proportional to it
#define VANE_DIAMETER_MM 100
#define MM_PER_M 1000
// The cups move slower than the wind, so their speed is multiplied by this
// The value is a guess, compare with a real anemometer to improve it
#define ANEMOMETER_FACTOR 2.5
#define MPH_PER_M_PER_S 2.237

void print_wind_speed () {
	wiringPiSetupGpio();
	pinMode(CHANNEL, INPUT);
    // How far the cups move in one rotation, in meters
    const double vane_circ = ((double)VANE_DIAMETER_MM/MM_PER_M)*M_PI;
    printf("Measuring wind speed...\n");
    double rotations = 0;
    // 1 while the sensor is on, so one pass of the marker is only counted once
    int trigger = 0;
    const long endtime = time(NULL) + MEASURE_SECONDS;
    const int sensorstart = digitalRead(CHANNEL)==HIGH;
    while (time(NULL)<endtime) {
        if (digitalRead(CHANNEL)==HIGH && trigger==0) {
            rotations++;
            trigger = 1;
        }
        if (digitalRead(CHANNEL)==LOW)
            trigger = 0;
    	delayMicroseconds(POLL_MICROSECONDS);
    }
    // If the sensor was already on and nothing moved, that one count is not a rotation
    if (rotations==1 && sensorstart==1)
        rotations = 0;
    double rots_per_second = ((double)rotations)/MEASURE_SECONDS;
    double windspeed = rots_per_second*vane_circ*ANEMOMETER_FACTOR;
    printf("%f rotations = %f rotations/second\n", rotations, rots_per_second);
    printf("Windspeed is %f m/s = %f mph\n", windspeed, windspeed*MPH_PER_M_PER_S);
}

void get_wind_speed (Wind_data* data) {
	wiringPiSetupGpio();
	pinMode(CHANNEL, INPUT);
    // How far the cups move in one rotation, in meters
    const double vane_circ = ((double)VANE_DIAMETER_MM/MM_PER_M)*M_PI;
    // printf("Measuring wind speed...\n");
    double rotations = 0;
    // 1 while the sensor is on, so one pass of the marker is only counted once
    int trigger = 0;
    const long endtime = time(NULL) + MEASURE_SECONDS;
    const int sensorstart = digitalRead(CHANNEL)==HIGH;
    while (time(NULL)<endtime) {
        if (digitalRead(CHANNEL)==HIGH && trigger==0) {
            rotations++;
            trigger = 1;
        }
        if (digitalRead(CHANNEL)==LOW)
            trigger = 0;
    	delayMicroseconds(POLL_MICROSECONDS);
    }
    // If the sensor was already on and nothing moved, that one count is not a rotation
    if (rotations==1 && sensorstart==1)
        rotations = 0;
    double rots_per_second = ((double)rotations)/MEASURE_SECONDS;
    double windspeed = rots_per_second*vane_circ*ANEMOMETER_FACTOR;
    data->rotations = rotations;
    data->rots_per_second = rots_per_second;
    data->windspeed = windspeed;
    data->windspeedMPH = windspeed*MPH_PER_M_PER_S;
    // printf("%d rotations = %f rotations/second", rotations, rots_per_second);
    // printf("Windspeed is %f m/s = %f mph", windspeed, windspeed*MPH_PER_M_PER_S);
}

#if TEST == 1
int main () {
    print_wind_speed();
    // get_wind_speed();
}
#endif
#endif
