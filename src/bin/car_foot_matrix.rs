use std::{
    collections::HashMap,
    fs,
    sync::{atomic::AtomicU16, Mutex},
    time::{Duration, Instant},
};

use geo::{Distance, Haversine, Point};
use rayon::prelude::*;
use serde::Deserialize;
use travelmodel::{geometry::get_divs, load_json_file, Division, Line};
use ureq::Agent;

const PROFILE: &'static str = "foot"; // car_construction
pub const ONLY_STOPS: bool = true;

fn main() {
    rayon::ThreadPoolBuilder::new()
        .num_threads(6)
        .build_global()
        .unwrap();

    if ONLY_STOPS && PROFILE != "foot" {
        panic!("Wut");
    }

    let lines_val = load_json_file("./indata/new_2045_testing_lines_auto_gen.json").expect("Lines"); // 2024_testing_lines_auto_gen
    let lines: Vec<Line> = serde_json::from_value(lines_val).expect("Lines");
    let divisions: Vec<Division> = get_divs("../new_divs.json");

    let base_foot = load_json_file("./base_rust_foot_times.json").expect("Lines");
    let base_foot: HashMap<i32, HashMap<i32, f64>> =
        serde_json::from_value(base_foot).expect("Lines");

    println!("{}", divisions.len());
    println!("Profile: {PROFILE}");
    println!("Only Stops: {ONLY_STOPS}");

    let results = create_travel_time_map(divisions, lines, base_foot);

    println!("Profile: {PROFILE}");
    println!("Only Stops: {ONLY_STOPS}");

    let file_path = format!("./all_2045_rust_{PROFILE}_times.json");

    fs::write(
        &file_path,
        serde_json::to_string::<HashMap<i32, HashMap<i32, f64>>>(&results).expect("JSON to string"),
    )
    .expect("Write JSOn");

    println!("Wrote {file_path}");
}
#[derive(Deserialize, Debug, Clone, Copy)]
struct Path {
    #[allow(dead_code)]
    distance: f64,
    #[allow(dead_code)]
    weight: f64,
    time: f64,
}

#[derive(Deserialize, Debug, Clone)]
struct Trip {
    paths: Vec<Path>,
}

fn get_travel_time(agent: &Agent, point1: Point<f64>, point2: Point<f64>) -> f64 {
    let url = format!(
      "http://localhost:8080/route?point={},{}&point={},{}&profile={PROFILE}&locale=en&calc_points=false",
      point1.y(),
      point1.x(),
      point2.y(),
      point2.x()
    );

    let text: String = agent
        .get(url)
        .call()
        .expect("Call")
        .body_mut()
        .read_to_string()
        .expect("Read to string");

    let trip: Trip = serde_json::from_str(&text).unwrap();
    let path = trip.paths[0];
    let time_min = path.time / 1000.0 / 60.0;

    time_min
}

fn create_travel_time_map(
    divisions: Vec<Division>,
    lines: Vec<Line>,
    base_foot: HashMap<i32, HashMap<i32, f64>>,
) -> HashMap<i32, HashMap<i32, f64>> {
    let hash1 = Mutex::new(if ONLY_STOPS {
        base_foot
    } else {
        HashMap::new()
    });
    let counter = AtomicU16::new(0);

    divisions.par_iter().enumerate().for_each(|(i, div)| {
        let config = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(5)))
            .build();

        let agent: Agent = config.into();

        let mut hash2 = HashMap::new();

        let timer = Instant::now();
        if ONLY_STOPS {
            for line in lines.iter() {
                for stop in line.stops.iter() {
                    if Haversine.distance(div.centroid, stop.coords.into()) > 3220.0 {
                        continue;
                    }
                    let time_min = get_travel_time(&agent, div.centroid, stop.coords.into());

                    let mut handle = hash1.lock().unwrap();
                    handle
                        .get_mut(&div.sampers_id)
                        .expect("Find div")
                        .insert(stop.stop_id, time_min);

                    let map = handle.entry(stop.stop_id).or_insert(HashMap::new());
                    map.insert(div.sampers_id, time_min);
                }
            }
        } else {
            for d in divisions.iter() {
                if div.sampers_id == d.sampers_id {
                    continue;
                }
                if PROFILE == "foot" && Haversine.distance(div.centroid, d.centroid) > 3000.0 {
                    continue;
                }

                let time_min = get_travel_time(&agent, div.centroid, d.centroid);

                hash2.insert(d.sampers_id, time_min);
            }
        }

        println!(
            "{i}/{} ({}): {}ms",
            divisions.len(),
            counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            timer.elapsed().as_millis()
        );

        if !ONLY_STOPS {
            hash1.lock().unwrap().insert(div.sampers_id, hash2);
        }
    });

    let x = hash1.lock().unwrap();
    x.clone()
}
