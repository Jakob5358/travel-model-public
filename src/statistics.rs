use crate::Line;

pub fn find_coeff<T>(
    arr: &Vec<T>,
    test: &impl Fn(&Vec<T>, f64) -> f64,
    starting: f64,
    best: Option<f64>,
) -> f64 {
    return match best {
        Some(best) => {
            let precisions = [1.0, 0.1, 0.01, 0.001];

            for p in precisions {
                let correlation_plus = test(&arr, starting + p);
                if best > correlation_plus {
                    return find_coeff(arr, test, starting + p, Some(correlation_plus));
                }

                let correlation_minus = test(&arr, starting - p);
                if best > correlation_minus {
                    return find_coeff(arr, test, starting - p, Some(correlation_minus));
                }
            }

            starting
        }
        None => find_coeff(arr, test, starting, Some(test(&arr, starting))),
    };
}

pub fn error_mean(lines: &Vec<Line>, coeff: f64, label: &str) -> f64 {
    let fold = |lines: &Vec<Line>, filter: &dyn Fn(&&Line) -> bool| {
        lines.iter().filter(|l| filter(l)).fold(0.0, |acc, curr| {
            acc + curr
                .stops
                .iter()
                .fold(0.0, |acc, curr| acc + curr.boarding.sum())
        }) * coeff
    };

    let deviation = 0.8 * (980_400.8 - 232_000.0 - fold(lines, &|l| l.color == "Crimson")).abs()
        + (487_300.0 - fold(lines, &|l| l.name == "Green line")).abs()
        + (390_100.0 - fold(lines, &|l| l.name == "Red line")).abs()
        + (167_400.0 - fold(lines, &|l| l.name == "Blue line")).abs()
        + (345_600.0 - 7100.0 - 1800.0 - 2400.0 - 1900.0 - fold(lines, &|l| l.name == "Pendeltåg"))
            .abs()
        + (107_000.0 - fold(lines, &|l| l.name == "Tvärbanan")).abs()
        + (49_700.0 - fold(lines, &|l| l.name == "Roslagsbanan")).abs()
        + (232_000.0 - fold(lines, &|l| l.color == "DeepSkyBlue")).abs()
        + (112_600.0
            - fold(lines, &|l| {
                ["1", "2", "3", "4", "6"].contains(&l.service.as_str())
            }))
        .abs()
        + (12_600.0 - fold(lines, &|l| l.service == "21")).abs()
        // + (10_800.0 - fold(lines, &|l| l.name == "Saltsjöbanan")).abs()
        // + (10_500.0 - fold(lines, &|l| l.service == "7")).abs()
        + (9_500.0 - fold(lines, &|l| l.service == "12")).abs();

    if !label.is_empty() {
        println!("Deviation: {deviation}");

        println!(
            "--Boarding--
            Röd buss: {}
            Green: {}
            Red: {}
            Blue: {}
            Pendel: {}
            Tvärbanan: {}
            Roslagsbanan: {}
            Stombuss: {}
            Stombuss innerstan: {}
            ---
            Lidingöbanan: {}
            Saltsjöbanan: {}
            Spårväg city: {}
            Nockebybanan: {}
            ---
            Summa: {}
            ",
            fold(lines, &|l| l.color == "Crimson"),
            fold(lines, &|l| l.name == "Green line"),
            fold(lines, &|l| l.name == "Red line"),
            fold(lines, &|l| l.name == "Blue line"),
            fold(lines, &|l| l.name == "Pendeltåg"),
            fold(lines, &|l| l.name == "Tvärbanan"),
            fold(lines, &|l| l.name == "Roslagsbanan"),
            fold(lines, &|l| l.color == "DeepSkyBlue"),
            fold(lines, &|l| {
                ["1", "2", "3", "4", "6"].contains(&l.service.as_str())
            }),
            fold(lines, &|l| l.service == "21"),
            fold(lines, &|l| l.name == "Saltsjöbanan"),
            fold(lines, &|l| l.service == "7"),
            fold(lines, &|l| l.service == "12"),
            fold(lines, &|_| true)
        );
        println!(
            "--Diff vs reality--
            Röd buss: {}
            Green: {}
            Red: {}
            Blue: {}
            Pendel: {}
            Tvärbanan: {}
            Roslagsbanan: {}
            Stombuss: {}
            Stombuss innerstan: {}
            ---
            Lidingöbanan: {}
            Saltsjöbanan: {}
            Spårväg city: {}
            Nockebybanan: {}
            ---
            Summa: {}",
            -(980_400.0f64 - 232_000.0 - fold(lines, &|l| l.color == "Crimson")), // 748400
            -(487_300.0 - fold(lines, &|l| l.name == "Green line")),
            -(390_100.0 - fold(lines, &|l| l.name == "Red line")),
            -(167_400.0 - fold(lines, &|l| l.name == "Blue line")),
            -(345_600.0 - fold(lines, &|l| l.name == "Pendeltåg")),
            -(107_000.0 - fold(lines, &|l| l.name == "Tvärbanan")),
            -(49_700.0 - fold(lines, &|l| l.name == "Roslagsbanan")),
            -(232_000.0 - fold(lines, &|l| l.color == "DeepSkyBlue")),
            -(112_600.0
                - fold(lines, &|l| {
                    ["1", "2", "3", "4", "6"].contains(&l.service.as_str())
                })),
            -(12_600.0 - fold(lines, &|l| l.service == "21")),
            -(10_800.0 - fold(lines, &|l| l.name == "Saltsjöbanan")),
            -(10_500.0 - fold(lines, &|l| l.service == "7")),
            -(9_500.0 - fold(lines, &|l| l.service == "12")),
            -(2_550_300.0 - fold(lines, &|_| true)),
        );
    }

    return deviation;
}
