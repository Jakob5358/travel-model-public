use csv::ReaderBuilder;
use fnv::FnvBuildHasher;
use geo_types::Point;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;
pub mod geometry;
pub mod pop_change;
pub mod ridership;
pub mod statistics;

pub const ENCODING_CONSTANT: f64 = 1_000_000.0;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Line<S = Vec<Stop>> {
    pub name: String,
    pub service: String,
    pub color: String,
    pub stops: S,
    pub frequency: f64,
    #[serde(default)]
    pub node_id: usize,
}

pub fn read_csv(file_name: &str) -> Vec<Vec<String>> {
    let path = format!("./indata/sweden-20241205/{}", file_name); // 20221201 | 20241205 | 20250908
    let file = fs::File::open(path).expect(&("could not open file".to_string() + file_name));

    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(file);

    let headers = rdr.headers().unwrap();
    println!("{}: {:?}", file_name, headers);

    rdr.records()
        .map(|rec| rec.unwrap().iter().map(|s| s.to_string()).collect())
        .collect()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Stop {
    pub name: String,
    #[serde(rename = "stopId")]
    pub stop_id: i32,

    #[serde(default)]
    pub wait_time: f64,

    #[serde(default)]
    pub node_id: usize,

    pub node_name: Option<String>,

    pub coords: Coords,
    #[serde(rename = "travelTime")]
    #[serde(skip_serializing)]
    pub travel_time: Option<f64>,

    #[serde(default)]
    pub kom_namn: String,

    #[serde(default)]
    pub boarding: Boarding,
    #[serde(default)]
    pub utilization: HashMap<i32, f64>,
}

pub fn walking_time(
    foot_travel: &HashMap<i32, HashMap<i32, f64, FnvBuildHasher>, FnvBuildHasher>,
    div1: &i32,
    div2: &i32,
    distance_km: f64,
) -> f64 {
    if let Some(m) = foot_travel.get(div1) {
        if let Some(entry) = m.get(div2) {
            return *entry;
        }
    }
    println!("Fallback! {}->{} ({}km)", div1, div2, distance_km);
    60.0 * (distance_km / 3.1)
}

pub fn load_json_file<P: AsRef<Path>>(
    path: P,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let s = fs::read_to_string(path)?;
    let v = serde_json::from_str(&s)?;
    Ok(v)
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy)]
pub struct Coords {
    pub lat: f64,
    pub lng: f64,
}

impl From<Coords> for Point {
    fn from(value: Coords) -> Self {
        Point::new(value.lng, value.lat)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Boarding {
    pub morning: f64,
    pub afternoon: f64,
}

impl Boarding {
    pub fn sum(&self) -> f64 {
        return self.morning + self.afternoon;
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Division {
    pub sampers_id: i32,
    pub day_sum: f64,
    pub night_sum: f64,
    pub centroid: Point<f64>,
    pub kom_idx: usize,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub enum TransportMode<T> {
    Foot,
    Transit(Vec<T>, f64),
    Car(bool, bool),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Mode<T = (i32, u64)> {
    pub d_id: i32,
    pub travel_time: f64,
    pub mode: TransportMode<T>,
}

#[derive(Clone)]
pub struct Timers<'a>(HashMap<&'a str, u128, FnvBuildHasher>);

impl<'a> Timers<'a> {
    pub fn new() -> Self {
        Self(HashMap::with_hasher(FnvBuildHasher::new()))
    }

    pub fn print_timers(&self) {
        self.0.iter().for_each(|(label, elapsed)| {
            println!("{label}: {}ms", elapsed / 10_u128.pow(3));
        });
    }

    pub fn add_to_timer<T>(&mut self, label: &'a str, func: impl FnOnce() -> T) -> T {
        let t = Instant::now();
        let res = func();
        let elapsed = t.elapsed().as_micros();

        let entry = self.0.entry(label).or_insert(0);
        *entry += elapsed;

        return res;
    }
}

pub fn time<T>(label: &str, func: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let res = func();
    println!("{label}: {}ms", t.elapsed().as_millis());
    return res;
}

pub fn old_lowest_frequency(metro_paths: &Vec<(i32, u64)>, lines: &Vec<Line>) -> f64 {
    let changes: Vec<_> = metro_paths
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            *i == metro_paths.len() - 1
                || *i == 0
                || p.1 != metro_paths[i + 1].1
                || p.1 != metro_paths[i - 1].1
        })
        .map(|(_, p)| p)
        .collect();
    let mut worst_freq = 1000.0;

    for i in (0..changes.len()).step_by(2) {
        let (from_stop, _) = changes[i]; //.split_once("+").unwrap();
        let to_stop = changes.get(i + 1).map(|s| &s.0); //split_once("+").unwrap().0);
        if let Some(to_stop) = to_stop {
            let applicable_lines = lines.iter().filter(|l| {
                l.stops.iter().any(|s| s.stop_id == *from_stop)
                    && l.stops.iter().any(|s| s.stop_id == *to_stop)
            });
            let freq = applicable_lines.fold(0.0, |acc, curr| acc + curr.frequency);
            if worst_freq > freq {
                worst_freq = freq
            };
        }
    }

    if worst_freq == 1000.0 {
        println!("{:?}", metro_paths);
        panic!("worstFreq==1000");
    }

    return worst_freq;
}

pub fn string_to_u64(s: &str) -> Option<u64> {
    let bytes = s.as_bytes();
    if bytes.len() > 8 {
        return None;
    }

    let mut num = 0u64;
    for &b in bytes {
        num = (num << 8) | b as u64;
    }
    Some(num)
}

pub fn u64_to_string(mut n: u64) -> String {
    let mut bytes = Vec::new();
    while n > 0 {
        bytes.push((n & 0xFF) as u8);
        n >>= 8;
    }
    bytes.reverse();
    String::from_utf8(bytes).unwrap()
}
