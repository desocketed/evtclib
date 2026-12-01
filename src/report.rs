//! What processing a log left out, so that a reader can tell a log of a newer arcdps from one
//! that is broken.

use std::collections::BTreeMap;
use std::fmt;

/// A summary of what [`process`][crate::process] did not take over from the raw log.
///
/// Nothing in here is an error: arcdps asks parsers to skip what they do not know, and newer
/// builds keep adding statechanges. The report counts what was skipped, by why.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParseReport {
    /// The arcdps build that wrote the log, as `yyyymmdd`.
    pub arcdps_build: String,
    /// The revision of the file layout. Revisions past 1 are read as 1.
    pub revision: u8,
    /// Events with a statechange id that evtclib does not know, by id.
    pub unknown_statechanges: BTreeMap<u8, usize>,
    /// Events evtclib knows of but does not turn into [`Event`][crate::Event]s, by what they
    /// are: statechanges that are retired, undocumented or not modelled, and events whose
    /// fields do not make sense.
    pub skipped_events: BTreeMap<String, usize>,
    /// Elite specializations that are not known, by id. Their players are kept, without an
    /// elite specialization.
    pub unknown_elite_specs: BTreeMap<u32, usize>,
    /// Agents left out, by why.
    pub skipped_agents: BTreeMap<String, usize>,
}

impl ParseReport {
    /// Whether everything in the log is something evtclib knows. Known events it does not model
    /// do not count against this.
    pub fn knows_all(&self) -> bool {
        self.revision <= 1
            && self.unknown_statechanges.is_empty()
            && self.unknown_elite_specs.is_empty()
            && self.skipped_agents.is_empty()
    }
}

impl fmt::Display for ParseReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "arcdps {}, revision {}",
            self.arcdps_build, self.revision
        )?;
        if self.revision > 1 {
            write!(f, ", read as 1")?;
        }
        let total = |counts: &mut dyn Iterator<Item = &usize>| counts.sum::<usize>();
        if !self.unknown_statechanges.is_empty() {
            let ids: Vec<String> = self
                .unknown_statechanges
                .iter()
                .map(|(id, count)| format!("{id} ({count})"))
                .collect();
            write!(
                f,
                "; {} events of unknown statechanges {}",
                total(&mut self.unknown_statechanges.values()),
                ids.join(", ")
            )?;
        }
        if !self.skipped_events.is_empty() {
            write!(
                f,
                "; {} events skipped",
                total(&mut self.skipped_events.values())
            )?;
        }
        if !self.unknown_elite_specs.is_empty() {
            let ids: Vec<String> = self
                .unknown_elite_specs
                .keys()
                .map(u32::to_string)
                .collect();
            write!(f, "; unknown elite specializations {}", ids.join(", "))?;
        }
        for (why, count) in &self.skipped_agents {
            write!(f, "; {count} agents left out: {why}")?;
        }
        Ok(())
    }
}
