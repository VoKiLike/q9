// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Offline: map synthetic training pairs to the exact features used by Q9.
use rusklm_core::ranker::features;
use std::io::{self, BufRead, BufWriter, Write};
fn main() -> io::Result<()> {
    let input = io::BufReader::new(std::fs::File::open("data/pairs.tsv")?);
    let mut output = BufWriter::new(std::fs::File::create("data/pairs.f32")?);
    for line in input.lines() {
        let line = line?;
        let parts: Vec<_> = line.split_whitespace().collect();
        let [typed, target, f, label] = parts.as_slice() else {
            panic!("invalid training pair")
        };
        for x in features(typed, target, f.parse().unwrap())
            .into_iter()
            .chain([label.parse::<f32>().unwrap()])
        {
            output.write_all(&x.to_le_bytes())?;
        }
    }
    output.flush()
}
