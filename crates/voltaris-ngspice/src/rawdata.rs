//! Reading what ngspice writes: `wrdata` tables and ASCII rawfiles.

use std::collections::BTreeMap;

/// Column header `v(n3)` → `n3`, `i(vsb0_in)` → `vsb0_in#branch`: the names `.op` results use.
fn vector_name(header: &str) -> String {
    let h = header.trim().to_lowercase();
    if let Some(inner) = h.strip_prefix("v(").and_then(|x| x.strip_suffix(')')) {
        inner.to_owned()
    } else if let Some(inner) = h.strip_prefix("i(").and_then(|x| x.strip_suffix(')')) {
        format!("{inner}#branch")
    } else {
        h
    }
}

/// One recorded row: vector name to value.
pub type Row = BTreeMap<String, f64>;

/// Parses `wrdata` output (`wr_vecnames`, `wr_singlescale`): a header line, then rows of numbers
/// whose first column is time. Returns the times and, per row, a map of vector name to value.
pub fn parse_tran(text: &str) -> Option<(Vec<f64>, Vec<Row>)> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let names: Vec<String> = lines.next()?.split_whitespace().map(vector_name).collect();
    if names.first().map(String::as_str) != Some("time") {
        return None;
    }
    let mut times = Vec::new();
    let mut rows = Vec::new();
    for line in lines {
        let values: Vec<f64> = line
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        if values.len() != names.len() || values.iter().any(|v| !v.is_finite()) {
            return None;
        }
        times.push(values[0]);
        rows.push(
            names
                .iter()
                .zip(&values)
                .skip(1)
                .map(|(n, v)| (n.clone(), *v))
                .collect(),
        );
    }
    (!times.is_empty()).then_some((times, rows))
}

/// Parses an ASCII rawfile (`set filetype=ascii`, `write`): the variables, then every point as
/// its index followed by one value per variable. Returns the first variable (the scale, which
/// must be `scale`: `time`, `v-sweep`) and, per point, a map of the others by result name.
/// Much faster for ngspice to write than `wrdata` when there are thousands of vectors.
pub fn parse_raw(text: &str, scale: &str) -> Option<(Vec<f64>, Vec<Row>)> {
    let (head, values) = text.split_once("\nValues:")?;
    let (_, variables) = head.split_once("\nVariables:")?;
    let names: Vec<String> = variables
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(vector_name)
        .collect();
    if names.first().map(String::as_str) != Some(scale) {
        return None;
    }
    let numbers: Vec<f64> = values
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let width = names.len() + 1; // the point's index, then its values
    if numbers.is_empty() || !numbers.len().is_multiple_of(width) {
        return None;
    }
    let mut scales = Vec::new();
    let mut rows = Vec::new();
    for point in numbers.chunks(width) {
        let values = &point[1..];
        if values.iter().any(|v| !v.is_finite()) {
            return None;
        }
        scales.push(values[0]);
        rows.push(
            names
                .iter()
                .zip(values)
                .skip(1)
                .map(|(n, v)| (n.clone(), *v))
                .collect(),
        );
    }
    Some((scales, rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_ascii_rawfile() {
        let raw = "Title: x\nPlotname: DC transfer characteristic\nNo. Variables: 3\n\
                   No. Points: 2\nVariables:\n\t0\tv(v-sweep)\tvoltage\n\t1\tv(n0)\tvoltage\n\
                   \t2\ti(vsob1)\tcurrent\nValues:\n 0\t5.0e-01\n\t1.2e+01\n\t-2.0e-01\n\
                   \n 1\t1.0e+00\n\t1.1e+01\n\t-4.0e-01\n";
        let (scale, rows) = parse_raw(raw, "v-sweep").unwrap();
        assert_eq!(scale, [0.5, 1.0]);
        assert_eq!(rows[1]["n0"], 11.0);
        assert_eq!(rows[1]["vsob1#branch"], -0.4);
        assert!(parse_raw(raw, "time").is_none(), "another scale");
    }

    #[test]
    fn parses_wrdata_output() {
        let text = " time v(a) i(vsb0_in)\n 0.0 1.5 -2e-3\n 1.0e-3 2.5 3e-3\n";
        let (times, rows) = parse_tran(text).unwrap();
        assert_eq!(times, [0.0, 1.0e-3]);
        assert_eq!(rows[1]["a"], 2.5);
        assert_eq!(rows[0]["vsb0_in#branch"], -2e-3);
        assert!(parse_tran("").is_none());
        assert!(
            parse_tran("v(a)\n1\n").is_none(),
            "first column must be time"
        );
        assert!(parse_tran(" time v(a)\n 0 1 2\n").is_none(), "ragged row");
        assert!(parse_tran(" time v(a)\n 0 nan\n").is_none(), "not finite");
    }
}
