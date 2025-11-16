use geo::Point;
use geojson::Feature;
use geojson::{GeoJson, Geometry as GeoJsonGeometry, Value as GeoJsonValue};
use std::fs;

use crate::pop_change::BASE_POP;
use crate::Division;

pub const BANNED: &[i32] = &[
    1200016, 1200017, 1200020, 1360030, 1360031, 1360038, 1880006, 1880028, 1880036, 1880043,
    1880052, 1880066, 1920014, 1920019, 1920022,
];
pub const INCLUDED_MUNICIPS: [&'static str; 26] = [
    "Botkyrka",
    "Danderyd",
    "Ekerö",
    "Haninge",
    "Huddinge",
    "Järfälla",
    "Lidingö",
    "Nacka",
    "Norrtälje",
    "Nykvarn",
    "Nynäshamn",
    "Salem",
    "Sigtuna",
    "Sollentuna",
    "Solna",
    "Stockholm",
    "Sundbyberg",
    "Södertälje",
    "Tyresö",
    "Täby",
    "Upplands-Bro",
    "Upplands Väsby",
    "Vallentuna",
    "Vaxholm",
    "Värmdö",
    "Österåker",
];

pub fn get_divs(path: &str) -> Vec<Division> {
    let json_str = fs::read_to_string(path).expect("No redone.json");
    let divs_str = format!("{{ \"type\": \"FeatureCollection\", \"features\": {json_str} }}");
    let geo = divs_str.parse::<GeoJson>().expect("Not GeoJSON");
    let features: Vec<Feature> = match geo {
        GeoJson::FeatureCollection(fc) => fc.features,
        _ => vec![],
    };

    let mut divisions: Vec<Division> = Vec::with_capacity(features.len());

    for feat in features.into_iter() {
        let props = feat.properties.clone().expect("Props");
        let id = props.get("ID").and_then(|v| v.as_str()).expect("ID");
        let geom = feat.geometry.expect("feature missing geometry");

        match geom.value.clone() {
            GeoJsonValue::Polygon(_) => {
                let center = bbox_center_geometry(&geom).expect(&("Centroid".to_owned() + id));

                let kom_namn = props
                    .get("kom_namn")
                    .and_then(|v| v.as_str())
                    .map(|v| v.to_string());

                let sampers_id =
                    props.get("SAMPERSID").and_then(|v| v.as_i64()).expect("ID") as i32;

                let passed = kom_namn.is_some()
                    && INCLUDED_MUNICIPS.contains(&kom_namn.clone().unwrap().as_str())
                    && !BANNED.contains(&sampers_id);

                if passed {
                    let day_sum = props
                        .get("day_sum")
                        .and_then(|v| v.as_f64())
                        .expect("Day_sum");
                    let night_sum = props
                        .get("night_sum")
                        .and_then(|v| v.as_f64())
                        .expect("Night sum");

                    let kom_idx = BASE_POP
                        .iter()
                        .position(|p| p.0 == kom_namn.clone().unwrap())
                        .expect("Kommun");

                    if id != "01810018" {
                        divisions.push(Division {
                            sampers_id,
                            day_sum,
                            night_sum,
                            centroid: Point::new(center.0, center.1),
                            kom_idx,
                        });
                    }
                }
            }
            GeoJsonValue::Point(coords) => {
                let kom_namn = props
                    .get("kom_namn")
                    .and_then(|v| v.as_str())
                    .map(|v| v.to_string());

                let sampers_id =
                    props.get("SAMPERSID").and_then(|v| v.as_i64()).expect("ID") as i32;

                let passed = kom_namn.is_some()
                    && INCLUDED_MUNICIPS.contains(&kom_namn.clone().unwrap().as_str())
                    && !BANNED.contains(&sampers_id);

                if passed {
                    let day_sum = props
                        .get("day_sum")
                        .and_then(|v| v.as_f64())
                        .expect("Day_sum");
                    let night_sum = props
                        .get("night_sum")
                        .and_then(|v| v.as_f64())
                        .expect("Night sum");
                    let kom_idx = BASE_POP
                        .iter()
                        .position(|p| p.0 == kom_namn.clone().unwrap())
                        .expect("Kommun");

                    if id != "01810018" {
                        divisions.push(Division {
                            sampers_id,
                            day_sum,
                            night_sum,
                            centroid: Point::new(coords[0], coords[1]),
                            kom_idx,
                        });
                    }
                }
            }
            _ => {
                // println!("Other type"),
            }
        }
    }

    divisions
}

fn collect_coords(value: &GeoJsonValue, out: &mut Vec<(f64, f64)>) {
    match value {
        GeoJsonValue::Point(pt) => {
            out.push((pt[0], pt[1]));
        }
        GeoJsonValue::MultiPoint(pts) | GeoJsonValue::LineString(pts) => {
            for p in pts {
                out.push((p[0], p[1]));
            }
        }
        GeoJsonValue::MultiLineString(lines) | GeoJsonValue::Polygon(lines) => {
            for line in lines {
                for p in line {
                    out.push((p[0], p[1]));
                }
            }
        }
        GeoJsonValue::MultiPolygon(polys) => {
            for poly in polys {
                for ring in poly {
                    for p in ring {
                        out.push((p[0], p[1]));
                    }
                }
            }
        }
        GeoJsonValue::GeometryCollection(collection) => {
            for g in collection {
                collect_coords(&g.value, out);
            }
        }
    }
}

fn bbox_center_geometry(geom: &GeoJsonGeometry) -> Option<(f64, f64)> {
    let mut coords = Vec::new();
    collect_coords(&geom.value, &mut coords);

    if coords.is_empty() {
        return None;
    }

    let (mut minx, mut miny) = coords[0];
    let (mut maxx, mut maxy) = coords[0];

    for &(x, y) in &coords {
        if x < minx {
            minx = x;
        }
        if x > maxx {
            maxx = x;
        }
        if y < miny {
            miny = y;
        }
        if y > maxy {
            maxy = y;
        }
    }

    Some(((minx + maxx) / 2.0, (miny + maxy) / 2.0))
}
