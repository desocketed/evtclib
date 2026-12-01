//! Golden tests on current logs, with the expected values taken from other parsers.
//!
//! The logs are not part of the repository (even anonymized, they are other people's fights).
//! They are looked for in `../samples`, or in the directory named by `EVTCLIB_SAMPLES`; a test
//! whose log is missing prints `SKIPPED` and passes. `docs/evtc-spec/README.md` tells where the
//! specification comes from, the logs come from
//! <https://github.com/darkharasho/axilog/tree/c1e970d65c170ddf7a0ddf7ba7121f802fcd8567/fixtures>.
//!
//! # Where the expected values come from
//!
//! Nothing here was copied from the output of `evtclib`:
//!
//! * `arcdps_build`, `revision`, `boss`, `agents`, `skills` and `events` are the "ArcDPS Build",
//!   "ArcDPS Combat Item Revision", "Trigger ID", "Agent Count", "Skill Count" and "Combat Event
//!   Count" that Elite Insights 3.33.1.0 prints into its trace for the same file.
//! * `gw2_build`, `map`, `fractal_scale`, `pov`, `start`, `end`, `players` and `specs` are
//!   `gW2Build`, `mapID`, `fractalScale`, `recordedAccountBy`, `timeStartStd`, `timeEndStd` and
//!   `players` (their count and their `profession`) of the JSON that Elite Insights writes.
//! * `player_downs` and `player_deaths` are the lengths of the "Downed" and "Dead" mechanics of
//!   that JSON.
//! * `statechanges` is the number of events per `is_statechange` byte, counted by a few lines of
//!   Python that read the file with `struct` and share no code with `evtclib`. Their sum is the
//!   "Combat Event Count" of Elite Insights.

use std::{collections::BTreeMap, env, fs::File, io::BufReader, path::PathBuf};

use evtclib::{
    raw::{self, CbtStateChange},
    EventKind, Log,
};
use num_traits::FromPrimitive;

struct Golden {
    file: &'static str,
    arcdps_build: &'static str,
    revision: u8,
    boss: u16,
    agents: usize,
    skills: usize,
    events: usize,
    statechanges: &'static [(u8, usize)],
    gw2_build: u64,
    map: u64,
    fractal_scale: Option<u32>,
    pov: &'static str,
    start: u32,
    end: u32,
    players: usize,
    /// Elite specialization (or profession) and the number of players that have it. `None` where
    /// Elite Insights lists other players than the log has agents for.
    specs: Option<&'static [(&'static str, usize)]>,
    player_downs: Option<usize>,
    player_deaths: Option<usize>,
}

fn sample(file: &str) -> Option<PathBuf> {
    let directory = env::var_os("EVTCLIB_SAMPLES")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../samples")));
    let path = directory.join(file);
    if path.exists() {
        Some(path)
    } else {
        println!("SKIPPED: {file} is not in {}", directory.display());
        None
    }
}

/// Every log in the samples, in `../incoming-2026`, next to the replay in `../main`, and under
/// the directory named by `EVTCLIB_LOGS` (an arcdps log folder, say): each one is read, and
/// its report printed. Only the report goes out, never a name of the log's players. The
/// samples must hold nothing that evtclib does not know.
#[test]
fn every_log_reads() {
    fn logs(directory: PathBuf, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                logs(path, found);
            } else if path
                .extension()
                .is_some_and(|ext| ext == "zevtc" || ext == "evtc")
            {
                found.push(path);
            }
        }
    }

    let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."));
    let samples = env::var_os("EVTCLIB_SAMPLES")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("samples"));
    let mut found = Vec::new();
    logs(samples, &mut found);
    let known = found.len();
    logs(root.join("incoming-2026"), &mut found);
    let replay = std::fs::read_dir(root.join("main")).into_iter().flatten();
    for entry in replay.flatten() {
        if entry.path().extension().is_some_and(|ext| ext == "zevtc") {
            found.push(entry.path());
        }
    }
    if let Some(directory) = env::var_os("EVTCLIB_LOGS") {
        logs(PathBuf::from(directory), &mut found);
    }
    if found.is_empty() {
        println!("SKIPPED: no logs found");
    }

    for (index, path) in found.iter().enumerate() {
        let compression = match path.extension().is_some_and(|ext| ext == "zevtc") {
            true => evtclib::Compression::Zip,
            false => evtclib::Compression::None,
        };
        let log = evtclib::process_file(path, compression)
            .unwrap_or_else(|err| panic!("{}: {}", path.display(), err));
        let name = path.file_name().unwrap().to_string_lossy();
        println!("{}: {}", name, log.report());
        if index < known {
            assert!(log.report().knows_all(), "{}: {}", name, log.report());
        }
    }
}

fn is_player(log: &Log, addr: u64) -> bool {
    log.agent_by_addr(addr)
        .is_some_and(|agent| agent.as_player().is_some())
}

fn check(golden: &Golden) {
    let Some(path) = sample(golden.file) else {
        return;
    };
    let raw_log = raw::parse_zip(BufReader::new(File::open(path).unwrap())).unwrap();

    assert_eq!(raw_log.header.arcdps_build, golden.arcdps_build);
    assert_eq!(raw_log.header.revision, golden.revision);
    assert_eq!(raw_log.header.combat_id, golden.boss);
    assert_eq!(raw_log.agents.len(), golden.agents);
    assert_eq!(raw_log.skills.len(), golden.skills);
    assert_eq!(raw_log.events.len(), golden.events);

    let mut statechanges = BTreeMap::<u8, usize>::new();
    for event in &raw_log.events {
        *statechanges.entry(event.is_statechange).or_default() += 1;
    }
    assert_eq!(
        statechanges.into_iter().collect::<Vec<_>>(),
        golden.statechanges
    );
    assert_eq!(
        golden.statechanges.iter().map(|(_, n)| n).sum::<usize>(),
        golden.events
    );
    for (statechange, _) in golden.statechanges {
        assert!(
            CbtStateChange::from_u8(*statechange).is_some(),
            "statechange {} is not known",
            statechange
        );
    }

    let log = evtclib::process(&raw_log).unwrap();
    assert_eq!(log.encounter_id(), golden.boss);
    assert_eq!(log.agents().len(), golden.agents);
    assert_eq!(log.players().count(), golden.players);
    assert_eq!(log.build_id(), Some(golden.gw2_build));

    if let Some(expected) = golden.specs {
        let mut specs = BTreeMap::<String, usize>::new();
        for player in log.players() {
            let spec = match player.elite() {
                Some(elite) => format!("{elite:?}"),
                None => format!("{:?}", player.profession()),
            };
            *specs.entry(spec).or_default() += 1;
        }
        let expected = expected
            .iter()
            .map(|(spec, count)| (spec.to_string(), *count))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(specs, expected);
    }

    let (mut downs, mut deaths) = (0, 0);
    let (mut map, mut fractal_scale, mut pov, mut start, mut end) = (None, None, None, None, None);
    for event in log.events() {
        match *event.kind() {
            EventKind::ChangeDown { agent_addr } if is_player(&log, agent_addr) => downs += 1,
            EventKind::ChangeDead { agent_addr } if is_player(&log, agent_addr) => deaths += 1,
            EventKind::MapId { map_id } => map = Some(map_id),
            EventKind::FractalScale { scale } => fractal_scale = Some(scale),
            EventKind::PointOfView { agent_addr } => {
                let player = log.agent_by_addr(agent_addr).unwrap().as_player().unwrap();
                pov = Some(player.account_name().trim_start_matches(':').to_owned());
            }
            EventKind::LogStart {
                server_timestamp, ..
            } => start = Some(server_timestamp),
            EventKind::LogEnd {
                server_timestamp, ..
            } => end = Some(server_timestamp),
            _ => {}
        }
    }
    assert_eq!(map, Some(golden.map));
    assert_eq!(fractal_scale, golden.fractal_scale);
    assert_eq!(pov.as_deref(), Some(golden.pov));
    assert_eq!(start, Some(golden.start));
    assert_eq!(end, Some(golden.end));
    if let Some(expected) = golden.player_downs {
        assert_eq!(downs, expected);
    }
    if let Some(expected) = golden.player_deaths {
        assert_eq!(deaths, expected);
    }
}

#[test]
fn kanaxai() {
    check(&Golden {
        file: "fractal-kanaxai-wipe.anon.zevtc",
        arcdps_build: "20260807",
        revision: 1,
        boss: 25577,
        agents: 378,
        skills: 458,
        events: 85556,
        statechanges: &[
            (0, 6830), (1, 210), (2, 210), (3, 1), (4, 283), (6, 310), (7, 310), (8, 2730),
            (9, 1), (10, 1), (11, 418), (12, 399), (13, 1), (14, 1), (15, 1), (16, 1), (17, 1),
            (18, 292), (19, 4969), (20, 3789), (21, 5197), (22, 379), (24, 402), (25, 1),
            (27, 1545), (28, 156), (29, 5), (30, 315), (31, 347), (32, 143), (33, 1430),
            (34, 402), (35, 640), (37, 400), (38, 663), (40, 1), (42, 1), (46, 676), (47, 1),
            (49, 1409), (50, 1), (54, 1), (56, 6), (57, 1366), (58, 1460), (59, 1361),
            (60, 2889), (61, 119), (62, 2180), (67, 2319), (68, 2319), (69, 15623), (70, 1794),
            (71, 14975), (72, 3391), (73, 43), (76, 332), (77, 9), (78, 67), (79, 118),
            (84, 312),
        ],
        gw2_build: 204489,
        map: 1500,
        fractal_scale: Some(99),
        pov: "Anon310.3470",
        start: 1786249303,
        end: 1786249615,
        players: 5,
        specs: Some(&[
            ("Berserker", 1),
            ("Chronomancer", 2),
            ("Reaper", 1),
            ("Spellbreaker", 1),
        ]),
        player_downs: Some(0),
        player_deaths: Some(1),
    });
}

#[test]
fn whispering_shadow() {
    check(&Golden {
        file: "fractal-whispering-shadow-kill.anon.zevtc",
        arcdps_build: "20260807",
        revision: 1,
        boss: 27010,
        agents: 123,
        skills: 395,
        events: 44995,
        statechanges: &[
            (0, 3818), (1, 83), (2, 78), (4, 95), (6, 109), (7, 107), (8, 1225), (9, 1),
            (10, 1), (11, 153), (12, 122), (13, 1), (14, 1), (15, 1), (16, 1), (17, 1),
            (18, 490), (19, 1467), (20, 1426), (21, 1452), (22, 123), (24, 125), (25, 1),
            (27, 1042), (28, 76), (29, 5), (30, 262), (31, 251), (32, 133), (33, 1311),
            (34, 129), (35, 215), (37, 133), (38, 441), (40, 1), (42, 1), (46, 630), (47, 1),
            (49, 988), (50, 1), (54, 1), (56, 1), (57, 646), (58, 699), (59, 646), (60, 1916),
            (61, 517), (62, 1270), (67, 1060), (68, 1059), (69, 8820), (70, 1209), (71, 8701),
            (72, 1503), (73, 16), (76, 116), (77, 1), (78, 8), (79, 179), (84, 126),
        ],
        gw2_build: 204489,
        map: 1584,
        fractal_scale: Some(95),
        pov: "Anon106.4922",
        start: 1786250848,
        end: 1786250973,
        players: 5,
        specs: Some(&[
            ("Berserker", 2),
            ("Chronomancer", 1),
            ("Reaper", 1),
            ("Troubadour", 1),
        ]),
        player_downs: Some(0),
        player_deaths: Some(0),
    });
}

#[test]
fn kitty_golem() {
    check(&Golden {
        file: "golem-kitty-kill.anon.zevtc",
        arcdps_build: "20260718",
        revision: 1,
        boss: 16199,
        agents: 32,
        skills: 182,
        events: 5919,
        statechanges: &[
            (0, 653), (1, 6), (2, 7), (4, 6), (6, 4), (7, 4), (8, 130), (9, 1), (10, 1),
            (11, 7), (12, 31), (13, 1), (14, 1), (15, 1), (16, 1), (18, 261), (19, 64),
            (20, 61), (21, 80), (22, 32), (24, 32), (25, 1), (27, 32), (28, 3), (29, 1),
            (30, 164), (31, 276), (32, 18), (33, 158), (34, 32), (35, 32), (37, 32), (38, 32),
            (40, 1), (42, 1), (46, 224), (47, 1), (54, 1), (57, 208), (58, 208), (59, 199),
            (60, 54), (61, 3), (62, 132), (67, 77), (68, 78), (69, 1079), (70, 104),
            (71, 1098), (72, 199), (73, 1), (76, 27), (78, 5), (79, 20), (84, 34),
        ],
        gw2_build: 204489,
        map: 1154,
        fractal_scale: None,
        pov: "Anon4.1148",
        start: 1785092033,
        end: 1785092066,
        players: 1,
        specs: Some(&[("Virtuoso", 1)]),
        player_downs: Some(0),
        player_deaths: Some(0),
    });
}

#[test]
fn gorseval() {
    check(&Golden {
        file: "raid-w1-gorseval-kill.anon.zevtc",
        arcdps_build: "20260811",
        revision: 1,
        boss: 15429,
        agents: 395,
        skills: 613,
        events: 143764,
        statechanges: &[
            (0, 14062), (1, 117), (2, 115), (3, 1), (4, 130), (5, 1), (6, 267), (7, 260),
            (8, 3138), (9, 1), (10, 1), (11, 410), (12, 400), (13, 1), (14, 1), (15, 1),
            (16, 1), (18, 204), (19, 5231), (20, 4803), (21, 4993), (22, 395), (24, 391),
            (25, 1), (27, 5142), (28, 208), (29, 10), (30, 362), (31, 390), (32, 251),
            (33, 2033), (34, 408), (35, 469), (37, 410), (38, 2487), (40, 1), (42, 1),
            (46, 1182), (47, 1), (49, 2638), (53, 8), (54, 1), (56, 22), (57, 3618),
            (58, 3682), (59, 3544), (60, 3933), (61, 247), (62, 8290), (67, 3801), (68, 3802),
            (69, 27917), (70, 1441), (71, 26273), (72, 4459), (73, 129), (76, 225), (77, 194),
            (78, 182), (79, 752), (84, 191), (85, 135),
        ],
        gw2_build: 205505,
        map: 1062,
        fractal_scale: None,
        pov: "Anon260.1620",
        start: 1786677482,
        end: 1786677673,
        players: 10,
        specs: Some(&[
            ("Conduit", 1),
            ("Deadeye", 1),
            ("Luminary", 1),
            ("Mechanist", 1),
            ("Reaper", 1),
            ("Ritualist", 1),
            ("Scourge", 1),
            ("Troubadour", 2),
            ("Virtuoso", 1),
        ]),
        player_downs: Some(1),
        player_deaths: Some(0),
    });
}

#[test]
fn slothasor() {
    check(&Golden {
        file: "raid-w2-slothasor-kill.anon.zevtc",
        arcdps_build: "20260815",
        revision: 1,
        boss: 16123,
        agents: 207,
        skills: 577,
        events: 151850,
        statechanges: &[
            (0, 13941), (1, 66), (2, 66), (3, 14), (4, 67), (5, 14), (6, 96), (7, 85),
            (8, 3918), (9, 1), (10, 1), (11, 152), (12, 199), (13, 1), (14, 1), (15, 1),
            (16, 1), (17, 2), (18, 212), (19, 8071), (20, 7732), (21, 7143), (22, 222),
            (24, 220), (25, 1), (27, 3964), (28, 233), (29, 10), (30, 349), (31, 398),
            (32, 228), (33, 1771), (34, 216), (35, 373), (37, 218), (38, 2319), (40, 1),
            (42, 1), (46, 1058), (47, 1), (49, 5355), (53, 8), (54, 1), (56, 26), (57, 2213),
            (58, 2388), (59, 2213), (60, 3450), (61, 256), (62, 6320), (63, 8), (67, 3530),
            (68, 3530), (69, 31385), (70, 621), (71, 30873), (72, 4377), (73, 114), (76, 103),
            (77, 835), (78, 116), (79, 406), (84, 249), (85, 106),
        ],
        gw2_build: 205505,
        map: 1149,
        fractal_scale: None,
        pov: "Anon85.4145",
        start: 1786847630,
        end: 1786847878,
        players: 10,
        specs: Some(&[
            ("Catalyst", 1),
            ("Conduit", 1),
            ("Evoker", 1),
            ("Harbinger", 1),
            ("Mechanist", 1),
            ("Reaper", 1),
            ("Scourge", 1),
            ("Tempest", 1),
            ("Troubadour", 2),
        ]),
        player_downs: Some(14),
        player_deaths: Some(1),
    });
}

#[test]
fn xera() {
    check(&Golden {
        file: "raid-w3-xera-wipe.anon.zevtc",
        arcdps_build: "20260801",
        revision: 1,
        boss: 16246,
        agents: 735,
        skills: 590,
        events: 186035,
        statechanges: &[
            (0, 17521), (1, 248), (2, 222), (4, 299), (5, 1), (6, 500), (7, 530), (8, 4686),
            (9, 1), (10, 1), (11, 578), (12, 740), (13, 1), (14, 1), (15, 1), (16, 1), (17, 1),
            (18, 250), (19, 11703), (20, 8957), (21, 9946), (22, 735), (24, 755), (25, 1),
            (27, 3983), (28, 301), (29, 10), (30, 373), (31, 405), (32, 217), (33, 1784),
            (34, 746), (35, 778), (37, 798), (38, 1780), (40, 1), (42, 1), (46, 1061), (47, 1),
            (49, 2342), (53, 9), (54, 1), (55, 241), (56, 7), (57, 3823), (58, 4159),
            (59, 3824), (60, 5334), (61, 85), (62, 8410), (63, 10), (67, 4059), (68, 4060),
            (69, 35326), (70, 675), (71, 33522), (72, 6775), (73, 133), (76, 500), (77, 1655),
            (78, 289), (79, 510), (84, 368),
        ],
        gw2_build: 204489,
        map: 1156,
        fractal_scale: None,
        pov: "Anon530.2610",
        start: 1785641634,
        end: 1785642002,
        players: 10,
        specs: Some(&[
            ("Amalgam", 1),
            ("Chronomancer", 2),
            ("Harbinger", 2),
            ("Mechanist", 1),
            ("Reaper", 2),
            ("Ritualist", 1),
            ("Troubadour", 1),
        ]),
        player_downs: Some(1),
        // Elite Insights has one "Dead" where the log has two such events for players, so
        // there is no number to hold on to.
        player_deaths: None,
    });
}

#[test]
fn samarog() {
    check(&Golden {
        file: "raid-w4-samarog-kill.anon.zevtc",
        arcdps_build: "20260811",
        revision: 1,
        boss: 17188,
        agents: 970,
        skills: 610,
        events: 219666,
        statechanges: &[
            (0, 20688), (1, 215), (2, 212), (3, 3), (4, 244), (5, 3), (6, 690), (7, 706),
            (8, 6690), (9, 1), (10, 1), (11, 670), (12, 976), (13, 1), (14, 1), (15, 1),
            (16, 1), (17, 1), (18, 286), (19, 12292), (20, 11473), (21, 11320), (22, 970),
            (23, 5), (24, 968), (25, 1), (27, 5982), (28, 476), (29, 10), (30, 352), (31, 385),
            (32, 258), (33, 2039), (34, 987), (35, 1501), (37, 977), (38, 2048), (40, 1),
            (42, 1), (46, 1065), (47, 1), (49, 3787), (53, 8), (54, 1), (56, 6), (57, 5119),
            (58, 5210), (59, 5119), (60, 5621), (61, 310), (62, 8948), (67, 7654), (68, 7655),
            (69, 38844), (70, 606), (71, 37412), (72, 6576), (73, 131), (76, 581), (77, 81),
            (78, 386), (79, 538), (84, 470), (85, 101),
        ],
        gw2_build: 205299,
        map: 1188,
        fractal_scale: None,
        pov: "Anon706.9122",
        start: 1786506841,
        end: 1786507310,
        players: 10,
        specs: Some(&[
            ("Chronomancer", 1),
            ("Conduit", 1),
            ("Daredevil", 1),
            ("Elementalist", 1),
            ("Harbinger", 1),
            ("Mechanist", 2),
            ("Reaper", 2),
            ("Troubadour", 1),
        ]),
        player_downs: Some(3),
        player_deaths: Some(1),
    });
}

#[test]
fn boneskinner() {
    check(&Golden {
        file: "strike-boneskinner-kill.anon.zevtc",
        arcdps_build: "20260811",
        revision: 1,
        boss: 22521,
        agents: 184,
        skills: 465,
        events: 94288,
        statechanges: &[
            (0, 8875), (1, 92), (2, 83), (3, 5), (4, 107), (5, 9), (6, 135), (7, 138),
            (8, 2946), (9, 1), (10, 1), (11, 159), (12, 174), (13, 1), (14, 1), (15, 1),
            (16, 1), (17, 1), (18, 281), (19, 3172), (20, 2739), (21, 3175), (22, 184),
            (24, 224), (25, 1), (27, 3727), (28, 181), (29, 10), (30, 304), (31, 355),
            (32, 161), (33, 1211), (34, 187), (35, 202), (37, 231), (38, 703), (40, 1),
            (42, 1), (46, 769), (47, 1), (49, 3671), (53, 8), (54, 1), (56, 2), (57, 2212),
            (58, 2239), (59, 2213), (60, 3062), (61, 164), (62, 2675), (67, 2498), (68, 2498),
            (69, 19569), (70, 1117), (71, 18524), (72, 2608), (73, 32), (76, 141), (77, 59),
            (78, 64), (79, 241), (84, 139), (85, 1),
        ],
        gw2_build: 205299,
        map: 1339,
        fractal_scale: None,
        pov: "Anon138.6106",
        start: 1786504946,
        end: 1786505085,
        players: 10,
        specs: Some(&[
            ("Chronomancer", 1),
            ("Conduit", 1),
            ("Elementalist", 1),
            ("Harbinger", 1),
            ("Mechanist", 3),
            ("Reaper", 2),
            ("Troubadour", 1),
        ]),
        player_downs: Some(9),
        player_deaths: Some(4),
    });
}

#[test]
fn harvest_temple() {
    check(&Golden {
        file: "strike-harvest-temple-wipe.anon.zevtc",
        arcdps_build: "20260815",
        revision: 1,
        boss: 43488,
        agents: 299,
        skills: 617,
        events: 277974,
        statechanges: &[
            (0, 17345), (1, 181), (2, 150), (3, 28), (4, 182), (5, 28), (6, 233), (7, 244),
            (8, 5713), (9, 1), (10, 1), (11, 326), (12, 306), (13, 1), (14, 1), (15, 1),
            (16, 1), (17, 1), (18, 226), (19, 26223), (20, 21123), (21, 20797), (22, 299),
            (23, 6), (24, 350), (25, 1), (27, 8078), (28, 431), (29, 10), (30, 367), (31, 278),
            (32, 250), (33, 1714), (34, 326), (35, 1674), (37, 442), (38, 2474), (40, 1),
            (42, 1), (46, 1156), (47, 1), (49, 6574), (53, 12), (54, 1), (56, 40), (57, 8321),
            (58, 8398), (59, 8294), (60, 6909), (61, 583), (62, 9548), (63, 52), (67, 6759),
            (68, 6759), (69, 45182), (70, 4698), (71, 44567), (72, 7574), (73, 232), (76, 280),
            (77, 518), (78, 51), (79, 725), (84, 744), (85, 182),
        ],
        gw2_build: 205505,
        map: 1437,
        fractal_scale: None,
        pov: "Anon243.9991",
        start: 1786852280,
        end: 1786853024,
        players: 10,
        specs: Some(&[
            ("Catalyst", 1),
            ("Conduit", 1),
            ("Evoker", 1),
            ("Mechanist", 2),
            ("Reaper", 2),
            ("Tempest", 1),
            ("Troubadour", 2),
        ]),
        player_downs: Some(28),
        player_deaths: Some(0),
    });
}

/// A log from before arcdps split the combat events (2026-01-14), so skill activations and buff
/// changes are still plain combat events here.
#[test]
fn wvw() {
    check(&Golden {
        file: "wvw-small.anon.zevtc",
        arcdps_build: "20260114",
        revision: 1,
        boss: 1,
        agents: 173,
        skills: 969,
        events: 120435,
        statechanges: &[
            (0, 61183), (1, 58), (2, 54), (3, 13), (4, 54), (5, 25), (6, 86), (7, 104),
            (8, 2515), (9, 1), (10, 1), (11, 167), (12, 54), (13, 1), (14, 1), (15, 1),
            (16, 1), (18, 2438), (19, 11665), (20, 11390), (21, 8199), (22, 173), (24, 214),
            (25, 1), (27, 1958), (28, 383), (29, 38), (30, 475), (31, 582), (32, 494),
            (33, 2150), (34, 249), (35, 224), (37, 181), (38, 1080), (40, 1), (42, 1), (43, 6),
            (46, 1890), (49, 2065), (53, 13), (54, 1), (55, 2), (56, 31), (57, 838), (58, 865),
            (59, 829), (60, 2591), (62, 5056), (63, 33),
        ],
        gw2_build: 193778,
        map: 95,
        fractal_scale: None,
        pov: "Anon104.4848",
        start: 1768702180,
        end: 1768702229,
        // Elite Insights has 41 players (4 of them not in the squad) and 33 enemy players as
        // targets. The log has one player agent for each of them.
        players: 41 + 33,
        specs: None,
        // The mechanics of Elite Insights only cover the squad here.
        player_downs: None,
        player_deaths: None,
    });
}
