// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
//! Offline inference on public, aligned rows only. Never called by Q9.
use rusklm_core::{Dictionary, Engine, Model};
use std::fs::{read, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
fn main() -> std::io::Result<()> {
    let mut engine = Engine::new(
        Some(Model::open(read("data/model.bin")?).unwrap()),
        Dictionary::from_bytes(&read("data/words.bin")?).unwrap(),
    );
    let prefix = std::env::args().nth(1).unwrap_or("target/gate/rows".into());
    let mut out = BufWriter::new(File::create(format!("{prefix}.out"))?);
    for line in BufReader::new(File::open(format!("{prefix}.tsv"))?).lines() {
        let line = line?;
        let parts: Vec<_> = line.splitn(4, '\t').collect();
        let [split, word, gold, context] = parts.as_slice() else {
            panic!("training data")
        };
        let mut x = [0.; 32];
        if let Some(f) = engine.assess(context, word, |features| x = features) {
            write!(
                out,
                "{split} {word} {gold} {} {}",
                f.to.to_lowercase(),
                f.confidence
            )?;
            for v in x {
                write!(out, " {v}")?
            }
            writeln!(out)?;
        }
    }
    out.flush()
}
