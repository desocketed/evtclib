//! Tests of the file format on hand-made input: both event revisions, files that are cut short,
//! statechanges that are newer than the crate, and the events that current arcdps writes.
//!
//! The input is built from the struct definitions in `docs/evtc-spec/README.txt`, byte by byte,
//! so that the tests do not lean on the code that they test.

use std::convert::TryFrom;

use evtclib::{
    event::Activation,
    raw::{self, parser, CbtBuffRemove, CbtEvent, CbtResult, CbtStateChange, Language},
    Event, EventKind,
};
use num_traits::FromPrimitive;

/// The offsets of the fields of `cbtevent` (revision 1) that the tests write to.
mod at {
    pub const TIME: usize = 0;
    pub const SRC_AGENT: usize = 8;
    pub const DST_AGENT: usize = 16;
    pub const VALUE: usize = 24;
    pub const BUFF_DMG: usize = 28;
    pub const OVERSTACK_VALUE: usize = 32;
    pub const SKILLID: usize = 36;
    pub const SRC_INSTID: usize = 40;
    pub const SRC_MASTER_INSTID: usize = 44;
    pub const IFF: usize = 48;
    pub const BUFF: usize = 49;
    pub const RESULT: usize = 50;
    pub const IS_ACTIVATION: usize = 51;
    pub const IS_BUFFREMOVE: usize = 52;
    pub const IS_STATECHANGE: usize = 56;
    pub const IS_FLANKING: usize = 57;
    pub const IS_SHIELDS: usize = 58;
    pub const PAD61: usize = 60;
}

const EVENT_SIZE: usize = 64;

/// A revision 1 event with the given fields set and everything else zero.
fn event(fields: &[(usize, &[u8])]) -> [u8; EVENT_SIZE] {
    let mut bytes = [0; EVENT_SIZE];
    for (offset, value) in fields {
        bytes[*offset..*offset + value.len()].copy_from_slice(value);
    }
    bytes
}

fn i16s(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn f32s(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn parse(bytes: &[u8; EVENT_SIZE]) -> CbtEvent {
    parser::parse_event_rev1(&bytes[..]).unwrap()
}

fn kind(bytes: &[u8; EVENT_SIZE]) -> EventKind {
    Event::try_from(parse(bytes)).unwrap().kind().clone()
}

const HEADER_SIZE: usize = 16;
const AGENT_SIZE: usize = 96;
const SKILL_SIZE: usize = 68;

/// An evtc file with one NPC agent (address 1000) and one skill.
fn file(revision: u8, events: &[[u8; EVENT_SIZE]]) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(b"EVTC20260811");
    data.push(revision);
    data.extend_from_slice(&15429u16.to_le_bytes());
    data.push(0);

    data.extend_from_slice(&1u32.to_le_bytes());
    let mut agent = [0; AGENT_SIZE];
    agent[0..8].copy_from_slice(&1000u64.to_le_bytes());
    agent[8..12].copy_from_slice(&15429u32.to_le_bytes());
    agent[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    agent[28..32].copy_from_slice(b"Boss");
    data.extend_from_slice(&agent);

    data.extend_from_slice(&1u32.to_le_bytes());
    let mut skill = [0; SKILL_SIZE];
    skill[0..4].copy_from_slice(&9i32.to_le_bytes());
    skill[4..9].copy_from_slice(b"Skill");
    data.extend_from_slice(&skill);

    for event in events {
        data.extend_from_slice(event);
    }
    data
}

const EVENTS_START: usize = HEADER_SIZE + 4 + AGENT_SIZE + 4 + SKILL_SIZE;

/// A plain combat event of the agent 1000, with the given time, instance id and master.
fn combat(time: u64, instid: u16, master_instid: u16) -> [u8; EVENT_SIZE] {
    event(&[
        (at::TIME, &time.to_le_bytes()),
        (at::SRC_AGENT, &1000u64.to_le_bytes()),
        (at::SRC_INSTID, &instid.to_le_bytes()),
        (at::SRC_MASTER_INSTID, &master_instid.to_le_bytes()),
        (at::IFF, &[1]),
        (at::DST_AGENT, &2000u64.to_le_bytes()),
        (at::VALUE, &100i32.to_le_bytes()),
    ])
}

#[test]
fn revision_1_layout() {
    let mut bytes = [0; EVENT_SIZE];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = index as u8;
    }
    let parsed = parse(&bytes);
    assert_eq!(
        parsed,
        CbtEvent {
            time: 0x0706_0504_0302_0100,
            src_agent: 0x0f0e_0d0c_0b0a_0908,
            dst_agent: 0x1716_1514_1312_1110,
            value: 0x1b1a_1918,
            buff_dmg: 0x1f1e_1d1c,
            overstack_value: 0x2322_2120,
            skillid: 0x2726_2524,
            src_instid: 0x2928,
            dst_instid: 0x2b2a,
            src_master_instid: 0x2d2c,
            dst_master_instid: 0x2f2e,
            iff: 48,
            buff: 49,
            result: 50,
            is_activation: 51,
            is_buffremove: 52,
            is_ninety: 53,
            is_fifty: 54,
            is_moving: 55,
            is_statechange: 56,
            is_flanking: 57,
            is_shields: 58,
            is_offcycle: 59,
            padding_end: 0x3f3e_3d3c,
        }
    );
    assert_eq!(parsed.to_bytes(), bytes);
}

/// The old layout has 16 bit wide `overstack_value` and `skillid`, no `dst_master_instid`, and
/// nine bytes of garbage before `iff`.
#[test]
fn revision_0_layout() {
    let mut bytes = [0; EVENT_SIZE];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = index as u8;
    }
    assert_eq!(
        parser::parse_event_rev0(&bytes[..]).unwrap(),
        CbtEvent {
            time: 0x0706_0504_0302_0100,
            src_agent: 0x0f0e_0d0c_0b0a_0908,
            dst_agent: 0x1716_1514_1312_1110,
            value: 0x1b1a_1918,
            buff_dmg: 0x1f1e_1d1c,
            overstack_value: 0x2120,
            skillid: 0x2322,
            src_instid: 0x2524,
            dst_instid: 0x2726,
            src_master_instid: 0x2928,
            dst_master_instid: 0,
            iff: 51,
            buff: 52,
            result: 53,
            is_activation: 54,
            is_buffremove: 55,
            is_ninety: 56,
            is_fifty: 57,
            is_moving: 58,
            is_statechange: 59,
            is_flanking: 60,
            is_shields: 61,
            is_offcycle: 0,
            padding_end: 0,
        }
    );
}

#[test]
fn revision_decides_the_event_layout() {
    let mut bytes = [0; EVENT_SIZE];
    bytes[59] = 4;
    bytes[56] = 5;

    let new = raw::parse_file(&file(1, &[bytes])[..]).unwrap();
    assert_eq!(new.header.revision, 1);
    assert_eq!(new.events[0].is_statechange, 5);

    let old = raw::parse_file(&file(0, &[bytes])[..]).unwrap();
    assert_eq!(old.header.revision, 0);
    assert_eq!(old.events[0].is_statechange, 4);

    // A revision newer than 1 is read like 1, and says so in the report
    let newer = raw::parse_file(&file(2, &[bytes])[..]).unwrap();
    assert_eq!(newer.header.revision, 2);
    assert_eq!(newer.events[0].is_statechange, 5);
    let log = evtclib::process(&newer).unwrap();
    assert_eq!(log.report().revision, 2);
    assert!(log.report().to_string().contains("revision 2, read as 1"));
}

#[test]
fn header_and_tables() {
    let log = raw::parse_file(&file(1, &[])[..]).unwrap();
    assert_eq!(log.header.arcdps_build, "20260811");
    assert_eq!(log.header.combat_id, 15429);
    assert_eq!(log.agents.len(), 1);
    assert_eq!(log.agents[0].addr, 1000);
    assert!(log.agents[0].is_character());
    assert_eq!(log.skills.len(), 1);
    assert_eq!(log.skills[0].name_string().as_deref(), Some("Skill"));
    assert!(log.events.is_empty());
}

#[test]
fn not_an_evtc_file() {
    let mut data = file(1, &[combat(100, 7, 0)]);
    data[0..4].copy_from_slice(b"PK\x03\x04");
    assert!(matches!(
        raw::parse_file(&data[..]),
        Err(raw::ParseError::MalformedHeader)
    ));
}

/// A file that ends in the header or in the tables is an error. A file that ends in the events
/// (arcdps did not get to finish it) gives all the events that are complete.
#[test]
fn truncated_file() {
    let data = file(1, &[combat(100, 7, 0), combat(200, 7, 0), combat(300, 7, 0)]);
    assert_eq!(data.len(), EVENTS_START + 3 * EVENT_SIZE);

    for length in 0..EVENTS_START {
        assert!(
            raw::parse_file(&data[..length]).is_err(),
            "a file of {} bytes was parsed",
            length
        );
    }
    for length in EVENTS_START..=data.len() {
        let log = raw::parse_file(&data[..length]).unwrap();
        assert_eq!(log.events.len(), (length - EVENTS_START) / EVENT_SIZE);
        for (index, event) in log.events.iter().enumerate() {
            assert_eq!(event.time, 100 * (index as u64 + 1));
        }
    }
}

/// A player of an elite specialization that is newer than evtclib stays in the log, without
/// one; an agent of an unknown profession is left out. Neither fails the log.
#[test]
fn unknown_specializations_are_reported() {
    let mut raw_log = raw::parse_file(&file(1, &[combat(100, 7, 0)])[..]).unwrap();
    let boss = raw_log.agents[0].clone();
    let player = |addr: u64, prof: u32, elite: u32| {
        let mut name = [0u8; 64];
        name[..13].copy_from_slice(b"Char\0:Acc.12\0");
        name[13] = b'1';
        raw::Agent {
            addr,
            prof,
            is_elite: elite,
            name,
            ..boss.clone()
        }
    };
    raw_log.agents.push(player(2000, 1, 99_999));
    raw_log.agents.push(player(3000, 99, 0));

    let log = evtclib::process(&raw_log).unwrap();
    let kept = log.agent_by_addr(2000).unwrap().as_player().unwrap();
    assert_eq!(kept.elite(), None);
    assert_eq!(kept.character_name(), "Char");
    assert!(log.agent_by_addr(3000).is_none());

    let report = log.report();
    let specs = std::collections::BTreeMap::from([(99_999, 1)]);
    assert_eq!(report.unknown_elite_specs, specs);
    assert_eq!(report.skipped_agents.values().sum::<usize>(), 1);
    let text = report.to_string();
    let expected = [
        "unknown elite specializations 99999",
        "1 agents left out: invalid profession id: 99",
    ];
    for part in expected {
        assert!(text.contains(part), "{}", text);
    }
}

/// arcdps asks to skip the statechanges that a parser does not know. They stay in the raw log,
/// but must not become events and must not be read as if they were combat events.
#[test]
fn unknown_statechange_is_skipped() {
    for statechange in [93, 200, 255] {
        assert_eq!(CbtStateChange::from_u8(statechange), None);

        // One that would name a master if it were read as a combat event, and one that would
        // change the instance id and the time that the agent was last seen.
        let mut master = combat(150, 7, 7);
        master[at::IS_STATECHANGE] = statechange;
        let mut late = combat(5000, 99, 0);
        late[at::IS_STATECHANGE] = statechange;
        let data = file(1, &[combat(100, 7, 0), master, combat(200, 7, 0), late]);

        let raw_log = raw::parse_file(&data[..]).unwrap();
        assert_eq!(raw_log.events.len(), 4);
        assert_eq!(raw_log.events[1].is_statechange, statechange);
        assert!(Event::try_from(&raw_log.events[1]).is_err());
        assert!(Event::try_from(&raw_log.events[3]).is_err());

        let log = evtclib::process(&raw_log).unwrap();
        assert_eq!(
            log.events().iter().map(Event::time).collect::<Vec<_>>(),
            [100, 200]
        );
        let agent = log.agent_by_addr(1000).unwrap();
        assert_eq!(agent.instance_id(), 7);
        assert_eq!(agent.first_aware(), 100);
        assert_eq!(agent.last_aware(), 200);
        assert_eq!(agent.master_agent(), None);

        // and the report counts them
        let report = log.report();
        let counts = std::collections::BTreeMap::from([(statechange, 2)]);
        assert_eq!(report.unknown_statechanges, counts);
        assert!(!report.knows_all());
        assert!(report.to_string().contains(&format!("{} (2)", statechange)));
    }
}

/// Without the unknown statechange in between, the agent of the test above would be its own
/// master: this makes sure that the test above can fail.
#[test]
fn known_events_set_the_master() {
    let data = file(
        1,
        &[combat(100, 7, 0), combat(150, 7, 7), combat(200, 7, 0)],
    );
    let log = evtclib::process(&raw::parse_file(&data[..]).unwrap()).unwrap();
    assert_eq!(log.agent_by_addr(1000).unwrap().master_agent(), Some(1000));
}

/// Statechanges that are not combat events do not tell the instance id of an agent.
#[test]
fn statechanges_do_not_set_the_awareness() {
    let mut position = combat(5000, 99, 0);
    position[at::IS_STATECHANGE] = 19;
    let data = file(1, &[combat(100, 7, 0), position]);
    let log = evtclib::process(&raw::parse_file(&data[..]).unwrap()).unwrap();
    let agent = log.agent_by_addr(1000).unwrap();
    assert_eq!(agent.instance_id(), 7);
    assert_eq!(agent.last_aware(), 100);
}

/// Current arcdps writes skill activations and buff changes as statechanges. They have to count
/// for the awareness like the combat events that they were.
#[test]
fn split_off_events_set_the_awareness() {
    for statechange in [67, 68, 69, 71, 72] {
        let mut split = combat(300, 8, 0);
        split[at::IS_STATECHANGE] = statechange;
        let data = file(1, &[split, combat(400, 8, 0)]);
        let log = evtclib::process(&raw::parse_file(&data[..]).unwrap()).unwrap();
        let agent = log.agent_by_addr(1000).unwrap();
        assert_eq!(agent.instance_id(), 8);
        assert_eq!(agent.first_aware(), 300, "statechange {}", statechange);
    }
}

/// The numbers of the statechanges are those of the arcdps README.
#[test]
fn statechanges_match_the_readme() {
    let readme = include_str!("../docs/evtc-spec/README.txt");
    let names = readme
        .lines()
        .skip_while(|line| !line.starts_with("enum cbtstatechange"))
        .take_while(|line| !line.starts_with('}'))
        .filter_map(|line| line.strip_prefix("\tCBTS_"))
        .map(|line| {
            line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap()
        })
        .collect::<Vec<_>>();

    // 92 statechanges and the CBTS_UNKNOWN that ends the enum.
    assert_eq!(names.len(), 93);
    assert_eq!(names[0], "COMBAT");
    assert_eq!(names[92], "UNKNOWN");

    for (number, name) in names[..92].iter().enumerate() {
        let known = CbtStateChange::from_u8(number as u8)
            .unwrap_or_else(|| panic!("CBTS_{} ({}) is not known", name, number));
        // The older ones keep the names that they had when they were added to the crate.
        if number >= 57 {
            assert_eq!(
                format!("{:?}", known).to_lowercase(),
                name.replace('_', "").to_lowercase()
            );
        }
    }

    // Newer than the README, the number is the one of Elite Insights.
    assert_eq!(
        CbtStateChange::from_u8(92),
        Some(CbtStateChange::AnimationSpeed)
    );
    assert_eq!(CbtStateChange::from_u8(93), None);

    assert_eq!(CbtStateChange::from_u8(57), Some(CbtStateChange::MissileCreate));
    assert_eq!(CbtStateChange::from_u8(69), Some(CbtStateChange::BuffApply));
    assert_eq!(CbtStateChange::from_u8(91), Some(CbtStateChange::AbilityStep));
}

#[test]
fn enums_match_the_readme() {
    assert_eq!(CbtResult::from_u8(10), Some(CbtResult::Breakbar));
    assert_eq!(CbtResult::from_u8(11), Some(CbtResult::SkillCast));
    assert_eq!(CbtResult::from_u8(12), Some(CbtResult::CrowdControl));
    assert_eq!(CbtResult::from_u8(13), Some(CbtResult::Invert));
    assert_eq!(CbtResult::from_u8(14), Some(CbtResult::BuffDamageCycle));
    assert_eq!(
        CbtResult::from_u8(18),
        Some(CbtResult::BuffDamageToTargetOnStackRemove)
    );
    assert_eq!(CbtResult::from_u8(19), None);

    assert_eq!(Language::from_u8(5), Some(Language::Cn));
    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[14]),
            (at::SRC_AGENT, &5u64.to_le_bytes())
        ])),
        EventKind::Language {
            language: Language::Cn
        }
    );
}

#[test]
fn skill_cast_result() {
    let bytes = event(&[
        (at::SRC_AGENT, &1u64.to_le_bytes()),
        (at::DST_AGENT, &2u64.to_le_bytes()),
        (at::VALUE, &10i32.to_le_bytes()),
        (at::SKILLID, &9u32.to_le_bytes()),
        (at::IFF, &[1]),
        (at::RESULT, &[11]),
    ]);
    assert_eq!(
        kind(&bytes),
        EventKind::Physical {
            source_agent_addr: 1,
            destination_agent_addr: 2,
            skill_id: 9,
            damage: 10,
            result: CbtResult::SkillCast,
        }
    );
}

/// A skill activation is the same event, whether it is an old combat event with `is_activation`
/// or a new `CBTS_ANIMATIONSTART`/`CBTS_ANIMATIONSTOP`.
#[test]
fn animation_is_skill_use() {
    let common: [(usize, &[u8]); 3] = [
        (at::SRC_AGENT, &1u64.to_le_bytes()),
        (at::SKILLID, &9u32.to_le_bytes()),
        (at::VALUE, &500i32.to_le_bytes()),
    ];
    let with = |extra: &[(usize, &[u8])]| kind(&event(&[&common[..], extra].concat()));
    let skill_use = |activation| EventKind::SkillUse {
        source_agent_addr: 1,
        skill_id: 9,
        activation,
    };

    assert_eq!(with(&[(at::IS_ACTIVATION, &[1])]), skill_use(Activation::Normal(500)));
    assert_eq!(with(&[(at::IS_STATECHANGE, &[67])]), skill_use(Activation::Normal(500)));

    let stops = [
        (3, Activation::CancelFire(500)),
        (4, Activation::CancelCancel(500)),
        (5, Activation::Reset),
        (6, Activation::NoData(500)),
    ];
    for (is_activation, activation) in stops {
        assert_eq!(
            with(&[(at::IS_ACTIVATION, &[is_activation])]),
            skill_use(activation)
        );
        assert_eq!(
            with(&[
                (at::IS_ACTIVATION, &[is_activation]),
                (at::IS_STATECHANGE, &[68])
            ]),
            skill_use(activation)
        );
    }

    // An animation cannot stop with a start.
    let bytes = event(&[(at::IS_STATECHANGE, &[68]), (at::IS_ACTIVATION, &[1])]);
    assert!(Event::try_from(parse(&bytes)).is_err());
}

/// The same for buffs: an old combat event with `buff` or `is_buffremove`, or a new
/// `CBTS_BUFFAPPLY`/`CBTS_BUFFREMOVE_*`.
#[test]
fn buff_statechanges_are_buff_events() {
    let common: [(usize, &[u8]); 5] = [
        (at::SRC_AGENT, &1u64.to_le_bytes()),
        (at::DST_AGENT, &2u64.to_le_bytes()),
        (at::SKILLID, &740u32.to_le_bytes()),
        (at::VALUE, &3000i32.to_le_bytes()),
        (at::PAD61, &42u32.to_le_bytes()),
    ];
    let with = |extra: &[(usize, &[u8])]| kind(&event(&[&common[..], extra].concat()));

    let application = EventKind::BuffApplication {
        source_agent_addr: 1,
        destination_agent_addr: 2,
        buff_id: 740,
        duration: 3000,
        overstack: 0,
        stack_id: 42,
    };
    assert_eq!(with(&[(at::BUFF, &[1])]), application);
    assert_eq!(with(&[(at::IS_STATECHANGE, &[69])]), application);

    let removes = [
        (71, 2, CbtBuffRemove::Single),
        (71, 3, CbtBuffRemove::Manual),
        (72, 1, CbtBuffRemove::All),
    ];
    for (statechange, is_buffremove, removal) in removes {
        let remove = EventKind::BuffRemove {
            source_agent_addr: 1,
            destination_agent_addr: 2,
            buff_id: 740,
            total_duration: 3000,
            longest_stack: 0,
            removal,
            stack_id: 42,
        };
        assert_eq!(with(&[(at::IS_BUFFREMOVE, &[is_buffremove])]), remove);
        assert_eq!(
            with(&[
                (at::IS_BUFFREMOVE, &[is_buffremove]),
                (at::IS_STATECHANGE, &[statechange])
            ]),
            remove
        );
    }

    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[70]),
            (at::DST_AGENT, &2u64.to_le_bytes()),
            (at::SKILLID, &740u32.to_le_bytes()),
            (at::VALUE, &(-500i32).to_le_bytes()),
            (at::OVERSTACK_VALUE, &2500u32.to_le_bytes()),
            (at::PAD61, &42u32.to_le_bytes()),
        ])),
        EventKind::BuffChange {
            agent_addr: 2,
            buff_id: 740,
            stack_id: 42,
            duration_change: -500,
            new_duration: 2500,
        }
    );
}

#[test]
fn ground_effect() {
    let bytes = event(&[
        (at::IS_STATECHANGE, &[60]),
        (at::SRC_AGENT, &1u64.to_le_bytes()),
        // origin x/y/z divided by 10, orientation x/y/z multiplied by 1000
        (at::DST_AGENT, &i16s(&[141, -447, -191, 1000, -2000, 3000])),
        (at::SKILLID, &555u32.to_le_bytes()),
        (at::IFF, &5000u32.to_le_bytes()),
        (at::IS_FLANKING, &[1]),
        (at::IS_SHIELDS, &1500i16.to_le_bytes()),
        (at::PAD61, &77u32.to_le_bytes()),
    ]);
    assert_eq!(
        kind(&bytes),
        EventKind::EffectGroundCreate {
            source_agent_addr: 1,
            x: 1410.0,
            y: -4470.0,
            z: -1910.0,
            orientation_x: 1000,
            orientation_y: -2000,
            orientation_z: 3000,
            effect_id: 555,
            duration: 5000,
            scale: 1.5,
            moving_platform: true,
            tracking_id: 77,
        }
    );

    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[61]),
            (at::PAD61, &77u32.to_le_bytes())
        ])),
        EventKind::EffectGroundRemove { tracking_id: 77 }
    );
}

/// A scale of zero means that the effect has its normal size.
#[test]
fn ground_effect_without_scale() {
    let bytes = event(&[(at::IS_STATECHANGE, &[60])]);
    assert!(matches!(
        kind(&bytes),
        EventKind::EffectGroundCreate { scale, .. } if scale == 1.0
    ));
}

#[test]
fn agent_effect() {
    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[62]),
            (at::SRC_AGENT, &1u64.to_le_bytes()),
            (at::DST_AGENT, &2u64.to_le_bytes()),
            (at::SKILLID, &555u32.to_le_bytes()),
            (at::IFF, &70000u32.to_le_bytes()),
            (at::PAD61, &78u32.to_le_bytes()),
        ])),
        EventKind::EffectAgentCreate {
            source_agent_addr: 1,
            destination_agent_addr: 2,
            effect_id: 555,
            duration: 70000,
            tracking_id: 78,
        }
    );
    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[63]),
            (at::SRC_AGENT, &1u64.to_le_bytes()),
            (at::PAD61, &78u32.to_le_bytes()),
        ])),
        EventKind::EffectAgentRemove {
            agent_addr: 1,
            tracking_id: 78,
        }
    );
}

#[test]
fn missile() {
    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[57]),
            (at::SRC_AGENT, &1u64.to_le_bytes()),
            (at::VALUE, &i16s(&[10, -20, 30])),
            (at::OVERSTACK_VALUE, &4u32.to_le_bytes()),
            (at::SKILLID, &9u32.to_le_bytes()),
            (at::PAD61, &79u32.to_le_bytes()),
        ])),
        EventKind::MissileCreate {
            source_agent_addr: 1,
            x: 100.0,
            y: -200.0,
            z: 300.0,
            skill_id: 9,
            skin_id: 4,
            tracking_id: 79,
        }
    );
    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[58]),
            (at::SRC_AGENT, &1u64.to_le_bytes()),
            (at::DST_AGENT, &2u64.to_le_bytes()),
            // target x/y/z, current x/y/z, divided by 10
            (at::VALUE, &i16s(&[1, 2, 3, 4, 5, 6])),
            (at::SKILLID, &9u32.to_le_bytes()),
            (at::RESULT, &120i16.to_le_bytes()),
            (at::IS_FLANKING, &[1]),
            (at::IS_SHIELDS, &900i16.to_le_bytes()),
            (at::PAD61, &79u32.to_le_bytes()),
        ])),
        EventKind::MissileLaunch {
            source_agent_addr: 1,
            target_agent_addr: 2,
            target_x: 10.0,
            target_y: 20.0,
            target_z: 30.0,
            x: 40.0,
            y: 50.0,
            z: 60.0,
            skill_id: 9,
            speed: 900,
            motion_radius: 120,
            first_launch: true,
            tracking_id: 79,
        }
    );
    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[59]),
            (at::SRC_AGENT, &1u64.to_le_bytes()),
            (at::VALUE, &250i32.to_le_bytes()),
            (at::BUFF_DMG, &i16s(&[7, 8, -9])),
            (at::SKILLID, &9u32.to_le_bytes()),
            (at::IS_FLANKING, &[1]),
            (at::PAD61, &79u32.to_le_bytes()),
        ])),
        EventKind::MissileRemove {
            source_agent_addr: 1,
            x: 70.0,
            y: 80.0,
            z: -90.0,
            skill_id: 9,
            friendly_fire_damage: 250,
            hit: true,
            tracking_id: 79,
        }
    );
}

/// `(float*)&dst_agent is float[3], x/y/z`: x is first in memory, so it is the low half of
/// `dst_agent`. Elite Insights reads it the same way (`MovementEvent.UnpackMovementData`).
#[test]
fn float_arrays_are_in_memory_order() {
    let floats = f32s(&[1.0, 2.0, 3.0]);
    let moved = |statechange: u8| {
        kind(&event(&[
            (at::IS_STATECHANGE, &[statechange]),
            (at::SRC_AGENT, &1u64.to_le_bytes()),
            (at::DST_AGENT, &floats),
        ]))
    };
    assert_eq!(
        moved(19),
        EventKind::Position {
            agent_addr: 1,
            x: 1.0,
            y: 2.0,
            z: 3.0
        }
    );
    assert_eq!(
        moved(20),
        EventKind::Velocity {
            agent_addr: 1,
            x: 1.0,
            y: 2.0,
            z: 3.0
        }
    );
    assert_eq!(
        moved(21),
        EventKind::Facing {
            agent_addr: 1,
            x: 1.0,
            y: 2.0
        }
    );
    assert_eq!(
        moved(85),
        EventKind::Teleport {
            agent_addr: 1,
            x: 1.0,
            y: 2.0,
            z: 3.0
        }
    );
    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[53]),
            (at::SRC_AGENT, &floats),
            (at::SKILLID, &2u32.to_le_bytes()),
        ])),
        EventKind::SquadMarker {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            marker_index: 2
        }
    );
}

/// The retired `CBTS_EFFECT2`: `(int16_t*)&is_shields is int16_t[3], orientation x/y/z`.
#[test]
fn old_ground_effect_orientation() {
    let bytes = event(&[
        (at::IS_STATECHANGE, &[51]),
        (at::SRC_AGENT, &1u64.to_le_bytes()),
        (at::VALUE, &f32s(&[1.0, 2.0, 3.0])),
        (at::IS_SHIELDS, &i16s(&[100, -200, 300])),
    ]);
    assert!(matches!(
        kind(&bytes),
        EventKind::EffectGround {
            x,
            y,
            z,
            orientation_x: 100,
            orientation_y: -200,
            orientation_z: 300,
            ..
        } if (x, y, z) == (1.0, 2.0, 3.0)
    ));
}

#[test]
fn smaller_new_statechanges() {
    let agent = |statechange: u8, dst_agent: u64| {
        kind(&event(&[
            (at::IS_STATECHANGE, &[statechange]),
            (at::SRC_AGENT, &1u64.to_le_bytes()),
            (at::DST_AGENT, &dst_agent.to_le_bytes()),
            (at::VALUE, &30i32.to_le_bytes()),
            (at::SKILLID, &9u32.to_le_bytes()),
        ]))
    };
    assert_eq!(
        agent(64, 2),
        EventKind::AddrChange {
            old_addr: 1,
            new_addr: 2
        }
    );
    assert_eq!(
        agent(65, 2),
        EventKind::MapChange {
            map_id: 1,
            old_map_id: 2,
            map_type: 30
        }
    );
    assert_eq!(
        agent(73, 0),
        EventKind::Transformation {
            agent_addr: 1,
            transformation_id: 9,
            duration: 30
        }
    );
    assert_eq!(
        agent(76, 1),
        EventKind::StealthChange {
            agent_addr: 1,
            stealthed: true
        }
    );
    // 2 means "unsupported".
    assert_eq!(
        agent(76, 2),
        EventKind::StealthChange {
            agent_addr: 1,
            stealthed: false
        }
    );
    assert_eq!(
        agent(84, 2),
        EventKind::Tick {
            tick: 1,
            since_update: 2,
            ping: 30
        }
    );
    assert_eq!(
        agent(86, 1),
        EventKind::Jump {
            agent_addr: 1,
            airborne: true
        }
    );
    assert_eq!(
        kind(&event(&[
            (at::IS_STATECHANGE, &[92]),
            (at::SRC_AGENT, &1u64.to_le_bytes()),
            (at::VALUE, &1.25f32.to_le_bytes()),
        ])),
        EventKind::AnimationSpeed {
            agent_addr: 1,
            speed: 1.25
        }
    );
}
