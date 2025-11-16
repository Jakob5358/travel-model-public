use fnv::FnvBuildHasher;
use indexmap::IndexMap;
use std::{collections::HashMap, fs};
use travelmodel::{
    geometry::get_divs,
    load_json_file,
    ridership::{load_routes, new_prec_calc_ridership, TARGET_YEAR},
    statistics::error_mean,
    string_to_u64, Division, Line,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lines_val = load_json_file("./indata/new_2045_testing_lines_auto_gen.json")?;
    let mut lines: Vec<Line> = serde_json::from_value(lines_val)?;

    for (i, line) in lines.iter_mut().enumerate() {
        line.node_id = i;
        for (j, stop) in line.stops.iter_mut().enumerate() {
            stop.node_id = j;
        }
    }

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

    println!("Starting forecast...");

    let alt_routes = load_routes(&divisions, &lines_hash);

    println!("JSON loaded");

    let coeff = 18.894;
    new_prec_calc_ridership(
        &mut lines.iter_mut().collect(),
        &alt_routes,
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
        error_mean(&lines, coeff, "Final");
    }

    lines.iter_mut().for_each(|l| {
        l.stops.iter_mut().for_each(|s| {
            s.boarding.morning *= coeff;
            s.boarding.afternoon *= coeff;
            s.utilization.iter_mut().for_each(|(_, ridership)| {
                *ridership *= coeff;
            });
        });
    });

    println!("loaded");

    let result_file_path = format!("./{}_rust22.json", TARGET_YEAR,);

    fs::write(
        &result_file_path,
        serde_json::to_string_pretty::<Vec<Line>>(&lines)?,
    )?;

    println!("Done. Wrote {result_file_path}; Divs: {divs_path}; Target year: {TARGET_YEAR}");
    Ok(())
}
