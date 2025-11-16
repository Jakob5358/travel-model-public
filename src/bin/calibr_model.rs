use fnv::FnvBuildHasher;
use indexmap::IndexMap;
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use std::{
    collections::HashMap,
    fs,
    sync::{
        atomic::{AtomicI32, Ordering},
        Mutex,
    },
    time::Instant,
};
use travelmodel::{
    geometry::get_divs,
    load_json_file,
    ridership::{load_routes, new_prec_calc_ridership},
    statistics::{error_mean, find_coeff},
    string_to_u64, time, Division, Line,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lines_val = load_json_file("./indata/2024_testing_lines_auto_gen.json")?; // 2022AutoGenLinesTrim | 2024TrimmedAutoGenLines
    let mut lines: Vec<Line> = serde_json::from_value(lines_val)?;

    for (i, line) in lines.iter_mut().enumerate() {
        line.node_id = i;
        for (j, stop) in line.stops.iter_mut().enumerate() {
            stop.node_id = j;
        }
    }

    println!("Lines loaded");

    let divs_path = "../new_divs.json";
    let divisions: HashMap<i32, Division, FnvBuildHasher> = get_divs(divs_path)
        .into_iter()
        .map(|div| (div.sampers_id, div))
        .collect();

    let lines_hash: IndexMap<_, _, FnvBuildHasher> = lines
        .clone()
        .into_iter()
        .map(|l| (string_to_u64(&l.service).expect("Num"), l))
        .collect();

    let routes = load_routes(&divisions, &lines_hash);

    #[derive(Default, Debug, Clone, Copy)]
    struct Lowest {
        value: f64,
        freq_exp: f64,
        transit_time_exp: f64,
        coeff: f64,
        car_time_exp: f64,
        congest_factor: f64,
        car_factor: f64,
        pop_work_ratio: f64,
        foot_factor: f64,
        foot_time_exp: f64,
    }

    let lowest = Mutex::new(Lowest {
        value: f64::MAX,
        ..Default::default()
    });

    let only_heavy_rail = false;

    let counter = AtomicI32::new(0);

    time("All", || {
        (2*17..=2*25usize).into_par_iter().for_each(|transit_time_exp| {
        (1..=1).for_each(|car_time_exp| {
          (9..=9).for_each(|foot_time_exp| {
          (11..=13).for_each(|foot_factor| {
            (2..=4).for_each(|car_factor| {
              (2*3..2*10).for_each(|freq_exp| {
                let timer = Instant::now();
                  let freq_exp =   freq_exp as f64 / 20.0;
                  let transit_time_exp = transit_time_exp as f64 / 20.0;
                  let car_time_exp = car_time_exp as f64; // * 3.3 / 10.0; // 1.0;
                  let congest_factor = 0.5; // congest_factor as f64 / 10.0;
                  let car_factor = (car_factor) as f64; //car_factor as f64 / 10.0; //1.0;
                  let pop_work_ratio = 1.0; //pop_work_ratio as f64 / 10.0;
                  let foot_factor = (foot_factor) as f64; //foot_factor as f64 / 10.0;
                  let foot_time_exp = (foot_time_exp as f64) / 10.0;// * 3.3 / 10.0;

                  let mut result = lines.clone();

                  new_prec_calc_ridership(
                      &mut result.iter_mut().collect(),
                      &routes,
                      freq_exp,
                      transit_time_exp,
                      false,
                      congest_factor,
                      car_time_exp,
                      car_factor,
                      pop_work_ratio,
                      foot_factor,
                      foot_time_exp,
                      false,
                  );

                  let coeff =
                      find_coeff(
                          &result,
                          &|arr, coeff| error_mean(arr, coeff,  ""),
                          15.0,
                          None,
                      );

                  let value = error_mean(&result, coeff,   "");

                  let mut lowest = lowest.lock().unwrap();
                  if lowest.value > value {
                      *lowest = Lowest {
                          value,
                          freq_exp,
                          transit_time_exp,
                          coeff,
                          car_time_exp,
                          congest_factor,
                          car_factor,
                          pop_work_ratio,
                          foot_time_exp,
                          foot_factor
                      };
                  };

                  println!(
                    "{}ms, {}; {coeff}*1.35*({pop_work_ratio}*day_sum)*f^{freq_exp}/time^{transit_time_exp} gives {value}    (Lowest={}) {car_factor}*(cong:{congest_factor})/car_time^{car_time_exp} {foot_factor}/foot_time^{foot_time_exp}",
                    timer.elapsed().as_millis(),
                    counter.fetch_add(1, Ordering::Relaxed) + 1,
                    lowest.value
                  );
              });
            });
            });
          });
        });
      });
    });

    let lowest = lowest.lock().unwrap();

    println!(
        "{lowest:#?} {} {} {} {}",
        lowest.freq_exp, lowest.transit_time_exp, lowest.coeff, only_heavy_rail
    );

    new_prec_calc_ridership(
        &mut lines.iter_mut().collect(),
        &routes,
        lowest.freq_exp,
        lowest.transit_time_exp,
        true,
        lowest.congest_factor,
        lowest.car_time_exp,
        lowest.car_factor,
        lowest.pop_work_ratio,
        lowest.foot_factor,
        lowest.foot_time_exp,
        true,
    );

    error_mean(&lines, lowest.coeff, "Final results");

    lines.iter_mut().for_each(|l| {
        l.stops.iter_mut().for_each(|s| {
            s.boarding.morning *= lowest.coeff;
            s.boarding.afternoon *= lowest.coeff;
            s.utilization.iter_mut().for_each(|(_, ridership)| {
                *ridership *= lowest.coeff;
            });
        });
    });

    let file_path = format!("./calibr_rust21.json",);

    fs::write(
        &file_path,
        serde_json::to_string_pretty::<Vec<Line>>(&lines)?,
    )?;

    println!("Saved calibrated values to {}", file_path);

    Ok(())
}
