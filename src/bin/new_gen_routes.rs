use fast_paths::InputGraph;
use fnv::FnvBuildHasher;
use geo::algorithm::Haversine;
use geo::Distance;
use geo_types::Point;
use rayon::prelude::*;
use rmp_serde::to_vec;
use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Instant;
use travelmodel::geometry::get_divs;
use travelmodel::ridership::{new_prec_calc_ridership, process_routes, TARGET_YEAR};
use travelmodel::statistics::error_mean;
use travelmodel::{
    load_json_file, old_lowest_frequency, read_csv, string_to_u64, time, walking_time, Division,
    Line, Mode, TransportMode, ENCODING_CONSTANT,
};

fn gen_routes(
    lines: &Vec<Line>,
    divisions: &Vec<Division>,
    foot_travel: &HashMap<i32, HashMap<i32, f64, FnvBuildHasher>, FnvBuildHasher>,
    car_travel: &HashMap<i32, HashMap<i32, f64, FnvBuildHasher>, FnvBuildHasher>,
    all_stops: &Vec<(i32, u64)>,
    transfer_map: &HashMap<(i32, i32), f64, FnvBuildHasher>,
) -> Result<Vec<(i32, Vec<Mode>)>, Box<dyn std::error::Error>> {
    let mut graph = InputGraph::new();

    time("Transfers", || {
        for line in lines.iter() {
            for (i, stop) in line.stops.iter().enumerate() {
                for other_line in lines.iter() {
                    if other_line.service == line.service {
                        continue;
                    }

                    for other_stop in other_line.stops.iter() {
                        let entry = transfer_map.get(&(stop.stop_id, other_stop.stop_id));
                        if let Some(change_time) = entry {
                            let wait_time = if line.name == other_line.name {
                                (0.5 * 60.0) / other_line.frequency
                            } else {
                                other_stop.wait_time
                            };

                            graph.add_edge(
                                stop.node_id,
                                other_stop.node_id,
                                (ENCODING_CONSTANT * (wait_time + (change_time / 60.0))) as usize,
                            );
                        }
                    }
                }

                if i > 0 {
                    let prev = &line.stops[i - 1];
                    let time =
                        (ENCODING_CONSTANT * prev.travel_time.expect("Traveltime1")) as usize;

                    graph.add_edge(stop.node_id, prev.node_id, time);
                }

                if i < (line.stops.len() - 1) {
                    let next = &line.stops[i + 1];
                    let time =
                        (ENCODING_CONSTANT * stop.travel_time.expect("Traveltime2")) as usize;

                    graph.add_edge(stop.node_id, next.node_id, time);
                }
            }
        }
    });

    time("graph.freeze()", || graph.freeze());

    println!(
        "Node count: {} Edge count: {}",
        graph.get_num_nodes(),
        graph.get_num_edges()
    );

    let fast_graph = time("graph.prepare()", || fast_paths::prepare(&graph));

    let count = AtomicI32::new(0);

    let results: Vec<_> = divisions
        .par_iter()
        .enumerate()
        .map(|(i, div)| {
            let timer = Instant::now();
            let mut all_destinations = Vec::with_capacity(1099 * 2);
            let mut path_calculator = fast_paths::create_calculator(&fast_graph);

            for d in divisions.iter() {
                if div.sampers_id == d.sampers_id {
                    continue;
                }

                let mut sources = Vec::with_capacity(200);
                let mut targets = Vec::with_capacity(200);

                for line in lines.iter() {
                    for stop in line.stops.iter() {
                        let stop_point: Point = stop.coords.into();

                        let dist1 = Haversine.distance(div.centroid, stop_point);
                        let entry_time = if line.color == "Crimson"
                            || line.color == "DeepSkyBlue"
                            || line.name == "Tvärbanan"
                            || line.name == "7"
                            || line.name == "Spårväg Syd"
                            || line.name == "Nockebybanan"
                            || line.name == "Saltsjöbanan"
                            || line.name == "80"
                            || line.name == "Lidingöbanan"
                            || line.name == "Roslagsbanan"
                        {
                            0.0
                        } else {
                            2.0
                        };
                        if dist1 < 2000.0 {
                            let time =
                                walking_time(foot_travel, &div.sampers_id, &stop.stop_id, dist1);
                            sources.push((
                                stop.node_id,
                                (ENCODING_CONSTANT * (time + entry_time + stop.wait_time)) as usize,
                            ));
                        }

                        let dist2 = Haversine.distance(stop_point, d.centroid);
                        if dist2 < 2000.0 {
                            let time =
                                walking_time(foot_travel, &stop.stop_id, &d.sampers_id, dist2);
                            targets.push((
                                stop.node_id,
                                (ENCODING_CONSTANT * (time + entry_time + stop.wait_time)) as usize,
                            ));
                        }
                    }
                }

                let car_time = car_travel
                    .get(&div.sampers_id)
                    .and_then(|m| m.get(&d.sampers_id))
                    .map(|e| 10.0 + 2.0 * e)
                    .expect("Car");

                let in_area1 = Haversine.distance(Point::new(18.07, 59.33), div.centroid) < 3150.0;
                let in_area2 = Haversine.distance(Point::new(18.07, 59.33), d.centroid) < 3150.0;

                let car = Mode {
                    d_id: d.sampers_id,
                    travel_time: car_time,
                    mode: TransportMode::Car(in_area1, in_area2),
                };
                all_destinations.push(car);

                if sources.len() > 0 && targets.len() > 0 {
                    let maybe_path = path_calculator.calc_path_multiple_sources_and_targets(
                        &fast_graph,
                        sources,
                        targets,
                    );

                    if let Some(p) = maybe_path {
                        let paths = p.get_nodes();
                        if paths.len() > 1 {
                            let metro_paths: Vec<_> = paths
                                .iter()
                                .map(|id| all_stops[*id]) //*all_stops.get(id).expect("ID"))
                                .collect();
                            let freq = old_lowest_frequency(&metro_paths, &lines);

                            all_destinations.push(Mode {
                                d_id: d.sampers_id,
                                travel_time: (p.get_weight() as f64) / ENCODING_CONSTANT,
                                mode: TransportMode::Transit(metro_paths, freq),
                            })
                        }
                    };
                }

                let distance_km = Haversine.distance(div.centroid, d.centroid) / 1000.0;
                if distance_km < 3.0 {
                    let wt =
                        walking_time(&foot_travel, &div.sampers_id, &d.sampers_id, distance_km);
                    all_destinations.push(Mode {
                        d_id: d.sampers_id,
                        travel_time: wt,
                        mode: TransportMode::Foot,
                    });
                }
            }

            println!(
                "{}/{}; Worker on {}: {}ms",
                count.fetch_add(1, Ordering::Relaxed) + 1,
                divisions.len(),
                i,
                timer.elapsed().as_millis(),
            );
            return (div.sampers_id, all_destinations);
        })
        .collect();

    return Ok(results);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lines_val = load_json_file("./indata/new_2045_testing_lines_auto_gen.json")?; // 2024_testing_lines_auto_gen | 2024TrimmedAutoGenLines | new_2045_testing_lines_auto_gen
    let mut lines: Vec<Line> = serde_json::from_value(lines_val)?;
    let divisions = get_divs("../new_divs.json");

    println!("Starting forecast... Target year: {TARGET_YEAR}");

    let other_lines = lines.clone();

    lines.iter_mut().for_each(|line| {
        line.stops.iter_mut().for_each(|stop| {
            stop.wait_time = 0.4 * 60.0
                / other_lines
                    .iter()
                    .filter(|li| {
                        li.name == line.name && li.stops.iter().any(|st| st.stop_id == stop.stop_id)
                    })
                    .fold(0.0, |acc, curr| acc + curr.frequency);
        });
    });

    let all_stops: Vec<(i32, u64)> = lines
        .iter_mut()
        .flat_map(|l| {
            l.stops
                .iter_mut()
                .map(|s| (s, string_to_u64(&l.service).expect("u64")))
        })
        .enumerate()
        .map(|(i, (s, l_id))| {
            s.node_id = i;
            (s.stop_id, l_id)
        })
        .collect();

    let foot_json = fs::read_to_string("./all_2045_rust_foot_times.json").expect("Foot json"); // 2045_rust_foot_times all_2024_rust_foot_times
    let foot_travel: HashMap<i32, HashMap<i32, f64, FnvBuildHasher>, FnvBuildHasher> =
        serde_json::from_str(&foot_json)?;

    let car_json = fs::read_to_string(if TARGET_YEAR >= 2030 {
        println!("Using förbifart stockholm");
        "./rust_car_construction_times.json"
    } else {
        "./rust_car_times.json"
    })
    .expect("Car json");
    let car_travel: HashMap<i32, HashMap<i32, f64, FnvBuildHasher>, FnvBuildHasher> =
        serde_json::from_str(&car_json)?;

    let mut transfer_map: HashMap<_, _, FnvBuildHasher> = time("Process CSV", || {
        read_csv("transfers.txt")
            .iter()
            .filter_map(|arr| {
                arr[4].is_empty().then(|| {
                    (
                        (arr[0].parse().expect("Num"), arr[1].parse().expect("Num")),
                        arr[3].parse().expect("Num"),
                    )
                })
            })
            .collect()
    });

    println!("Affected divisions: {}", divisions.len());

    if TARGET_YEAR > 2025 {
        println!("Adding extra transfers");
        transfer_map.insert((740020101, 740077425), 360.0); // Slussen T-bana->Slussen bussterminal
        transfer_map.insert((740077425, 740020101), 360.0); // Slussen bussterminal->Slussen T-bana
        transfer_map.insert((740077425, 740077425), 360.0); // Slussen bussterminal->Slussen bussterminal

        transfer_map.insert((1118, 1118), 300.0); // Nacka T-bana
    }

    let routes = time("Create forecast", || {
        gen_routes(
            &lines,
            &divisions,
            &foot_travel,
            &car_travel,
            &all_stops,
            &transfer_map,
        )
    })?;

    let routes_file_path = format!(
        "./new_routes_{}_idx_2.msgpack",
        if TARGET_YEAR > 2045 {
            2045
        } else {
            TARGET_YEAR
        }
    );

    fs::write(&routes_file_path, to_vec(&routes).expect("msg"))?;

    for (i, line) in lines.iter_mut().enumerate() {
        line.node_id = i;
        for (j, stop) in line.stops.iter_mut().enumerate() {
            stop.node_id = j;
        }
    }

    let routes = process_routes(
        &divisions
            .into_iter()
            .map(|div| (div.sampers_id, div))
            .collect(),
        &other_lines
            .into_iter()
            .map(|l| (string_to_u64(&l.service).expect("msg"), l))
            .collect(),
        routes,
    );

    let coeff = 18.894;
    new_prec_calc_ridership(
        &mut lines.iter_mut().collect(),
        &routes,
        0.75,
        2.0,
        true,
        0.5,
        1.0,
        0.5,
        1.0,
        0.8,
        0.8,
        true,
    );

    if TARGET_YEAR == 2024 {
        error_mean(&lines, coeff, "Results")
    } else {
        0.0
    };

    lines.iter_mut().for_each(|l| {
        l.stops.iter_mut().for_each(|s| {
            s.boarding.morning *= coeff;
            s.boarding.afternoon *= coeff;
            s.utilization.iter_mut().for_each(|(_, ridership)| {
                *ridership *= coeff;
            });
        });
    });

    let result_file_path = format!("./{TARGET_YEAR}_all_rust22.json",);

    fs::write(&result_file_path, serde_json::to_string_pretty(&lines)?)?;

    println!("Done. Wrote routes for: {routes_file_path}; Results for: {result_file_path}; Target year: {TARGET_YEAR}");
    Ok(())
}
