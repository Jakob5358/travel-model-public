use fnv::FnvBuildHasher;
use indexmap::IndexMap;
use rmp_serde::from_slice;
use std::{collections::HashMap, fs};

use crate::{
    pop_change::{BASE_POP, TWENTY_FOURTY_FIVE_POP, TWENTY_THIRTY_POP, TWENTY_TWENTY_FOUR_POP},
    time, Division, Line, Mode, TransportMode,
};

pub const TARGET_YEAR: i32 = 2045;

pub fn process_routes(
    divs: &HashMap<i32, Division, FnvBuildHasher>,
    lines_hash: &IndexMap<u64, Line, FnvBuildHasher>,
    routes: Vec<(i32, Vec<Mode>)>,
) -> Vec<(Division, Vec<(Division, Mode<(usize, usize)>)>)> {
    routes
        .into_iter()
        .map(|(id, destinations)| {
            (
                divs.get(&id).expect("Div").clone(),
                destinations
                    .into_iter()
                    .map(|dest| {
                        (
                            divs.get(&dest.d_id).expect("D").clone(),
                            Mode {
                                d_id: dest.d_id,
                                travel_time: dest.travel_time,
                                mode: match dest.mode {
                                    TransportMode::Transit(metro_paths, freq) => {
                                        TransportMode::Transit(
                                            metro_paths
                                                .iter()
                                                .map(|(stop_id, l)| {
                                                    let line = lines_hash.get(l).expect("Line");
                                                    let stop = line
                                                        .stops
                                                        .iter()
                                                        .find(|s| s.stop_id == *stop_id)
                                                        .expect("Stop");
                                                    (stop.node_id, line.node_id)
                                                })
                                                .collect(),
                                            freq,
                                        )
                                    }
                                    TransportMode::Car(a, b) => TransportMode::Car(a, b),
                                    TransportMode::Foot => TransportMode::Foot,
                                },
                            },
                        )
                    })
                    .collect(),
            )
        })
        .collect()
}

pub fn load_routes(
    divs: &HashMap<i32, Division, FnvBuildHasher>,
    lines_hash: &IndexMap<u64, Line, FnvBuildHasher>,
) -> Vec<(Division, Vec<(Division, Mode<(usize, usize)>)>)> {
    let routes: Vec<(i32, Vec<Mode>)> = time("Load routes", || {
        from_slice(&fs::read("new_routes_2045_idx_2.msgpack").expect("read routes"))
            .expect("process routes")
    });

    process_routes(divs, lines_hash, routes)
}

pub fn new_prec_calc_ridership(
    lines: &mut Vec<&mut Line>,
    routes: &Vec<(Division, Vec<(Division, Mode<(usize, usize)>)>)>,
    freq_exp: f64,
    transit_time_exp: f64,
    calc_utilization: bool,
    congest_factor: f64,
    car_time_exp: f64,
    car_factor: f64,
    pop_work_ratio: f64,
    foot_factor: f64,
    foot_time_exp: f64,
    print: bool,
) {
    let mut car_trips = 0.0;
    let mut transit_trips = 0.0;
    let mut foot_trips = 0.0;

    let pop_forecast = match TARGET_YEAR {
        2019 => BASE_POP,
        2024 => TWENTY_TWENTY_FOUR_POP,
        2030 => TWENTY_THIRTY_POP,
        2045 => TWENTY_FOURTY_FIVE_POP,
        _ => panic!("Target year?"),
    };

    for (div, destinations) in routes {
        let mut tot = 0.0;

        let destination_factors: Vec<_> = destinations
            .iter()
            .map(|(d, destination)| {
                let target_pop = d.day_sum * pop_work_ratio + d.night_sum * (1.0 - pop_work_ratio);
                match &destination.mode {
                    TransportMode::Car(in_congest_zone1, in_congest_zone2) => {
                        let congestion_charge = *in_congest_zone1 || *in_congest_zone2;
                        let congest_factor = if congestion_charge {
                            congest_factor
                        } else {
                            1.0
                        };
                        let factor = car_factor * target_pop * congest_factor
                            / destination.travel_time.powf(car_time_exp);
                        tot += factor;
                        (factor, destination)
                    }
                    TransportMode::Transit(_, frequency) => {
                        let factor = 1.35 * target_pop * (frequency / 12.0).powf(freq_exp)
                            / destination.travel_time.powf(transit_time_exp);
                        tot += factor;
                        (factor, destination)
                    }
                    TransportMode::Foot => {
                        let factor =
                            foot_factor * target_pop / destination.travel_time.powf(foot_time_exp);
                        tot += factor;
                        (factor, destination)
                    }
                }
            })
            .collect();

        for (factor, mode) in destination_factors {
            let pop_multiplier = pop_forecast[div.kom_idx].1 / BASE_POP[div.kom_idx].1;

            let ridership = div.night_sum * pop_multiplier * factor / tot;
            match &mode.mode {
                TransportMode::Car(_, _) => car_trips += ridership,
                TransportMode::Foot => foot_trips += ridership,
                TransportMode::Transit(metro_paths, _) => {
                    transit_trips += ridership;

                    let wind = metro_paths.windows(2);
                    let len = wind.len();
                    for (i, w) in wind.enumerate() {
                        let (prev_stop_id, prev_line) = w[0];
                        let (cur_stop_id, cur_line) = w[1];

                        if i == 0 {
                            lines[prev_line].stops[prev_stop_id].boarding.morning += ridership;
                        }
                        if i == len - 1 {
                            lines[cur_line].stops[cur_stop_id].boarding.morning += ridership;
                        }

                        if prev_line != cur_line {
                            lines[cur_line].stops[cur_stop_id].boarding.morning += ridership;

                            lines[prev_line].stops[prev_stop_id].boarding.morning += ridership;
                        } else if calc_utilization {
                            let cur_stop_id = lines[cur_line].stops[cur_stop_id].stop_id;
                            let u = lines[prev_line].stops[prev_stop_id]
                                .utilization
                                .entry(cur_stop_id)
                                .or_insert(0.0);

                            *u += ridership;
                        }
                    }
                }
            }
        }
    }

    if print {
        println!("Foot trips: {}", foot_trips.round());
        println!("Car trips: {}", car_trips.round());
        println!("Transit trips: {}", transit_trips.round());
    }
}
