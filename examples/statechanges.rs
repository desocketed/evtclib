//! Prints the header and a histogram of the `is_statechange` values of the given logs.
//!
//! Useful to see which statechanges a log (and thus an arcdps build) actually uses, and which of
//! them `evtclib` does not know yet.

use std::{collections::BTreeMap, env, fs::File, io::BufReader, process};

use evtclib::raw::{self, CbtStateChange};
use num_traits::FromPrimitive;

fn main() {
    let names = env::args().skip(1).collect::<Vec<_>>();
    if names.is_empty() {
        eprintln!("Expected at least one file name");
        process::exit(1);
    }

    for name in names {
        let file = BufReader::new(File::open(&name).unwrap());
        let log = if name.ends_with(".zip") || name.ends_with(".zevtc") {
            raw::parse_zip(file).unwrap()
        } else {
            raw::parse_file(file).unwrap()
        };

        println!(
            "{name}: arcdps {}, revision {}, boss {}, {} agents, {} skills, {} events",
            log.header.arcdps_build,
            log.header.revision,
            log.header.combat_id,
            log.agents.len(),
            log.skills.len(),
            log.events.len(),
        );

        let mut histogram = BTreeMap::<u8, usize>::new();
        for event in &log.events {
            *histogram.entry(event.is_statechange).or_default() += 1;
        }
        for (statechange, count) in histogram {
            match CbtStateChange::from_u8(statechange) {
                Some(known) => println!("  {statechange:3} {count:8} {known:?}"),
                None => println!("  {statechange:3} {count:8} (unknown)"),
            }
        }
    }
}
