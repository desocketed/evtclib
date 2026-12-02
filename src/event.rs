//! Event definitions.
//!
//! This module contains the different types of events in their high-level form.
use super::{gamedata::Ruleset, raw};

use std::convert::TryFrom;
use std::fmt::Write;
use std::io;

use byteorder::{BigEndian, WriteBytesExt, LE};
use getset::{CopyGetters, Getters};
use num_traits::FromPrimitive;
use thiserror::Error;

/// Any error that can occur when trying to convert a raw [`CbtEvent`][raw::CbtEvent] to a
/// [`Event`][Event].
#[derive(Debug, Error)]
pub enum FromRawEventError {
    #[error("event contains an unknown state change: {0:?}")]
    UnknownStateChange(raw::CbtStateChange),
    #[error("event contains an unknown damage event")]
    UnknownDamageEvent,
    #[error("an unknown language byte was found")]
    UnknownLanguage,
    #[error("an unknown ruleset bit was found")]
    UnknownRuleset,
    #[error("the event contains invalid text")]
    InvalidText,
    #[error(transparent)]
    ParseError(raw::ParseError),
    #[error("an unexpected internal event was found")]
    UnexpectedInternalEvent,
}

/// A rusty enum for all possible combat events.
///
/// This makes dealing with [`CbtEvent`][raw::CbtEvent] a bit saner (and safer).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum EventKind {
    // State change events
    /// The agent has entered combat.
    EnterCombat { agent_addr: u64, subgroup: u64 },
    /// The agent has left combat.
    ExitCombat { agent_addr: u64 },
    /// The agent is now alive.
    ChangeUp { agent_addr: u64 },
    /// The agent is now downed.
    ChangeDown { agent_addr: u64 },
    /// The agent is now dead.
    ChangeDead { agent_addr: u64 },
    /// The agent is now in tracking range.
    Spawn { agent_addr: u64 },
    /// The agent has left the tracking range.
    Despawn { agent_addr: u64 },
    /// The agent has reached a health treshold.
    HealthUpdate {
        agent_addr: u64,
        /// The new health, as percentage multiplied by 10000.
        health: u16,
    },
    /// The logging has started.
    LogStart {
        server_timestamp: u32,
        local_timestamp: u32,
    },
    /// The logging has finished.
    LogEnd {
        server_timestamp: u32,
        local_timestamp: u32,
    },
    /// The agent has swapped the weapon set.
    WeaponSwap { agent_addr: u64, set: WeaponSet },
    /// The given agent has its max health changed.
    MaxHealthUpdate { agent_addr: u64, max_health: u64 },
    /// The given agent is the point-of-view.
    PointOfView { agent_addr: u64 },
    /// The given language is the text language.
    Language { language: raw::Language },
    /// The log was made with the given game build.
    Build { build: u64 },
    /// The shard id of the server.
    ShardId { shard_id: u64 },
    /// A reward has been awarded.
    Reward { reward_id: u64, reward_type: i32 },

    /// A skill has been used.
    SkillUse {
        source_agent_addr: u64,
        skill_id: u32,
        activation: Activation,
    },

    /// Condition damage tick.
    ConditionTick {
        source_agent_addr: u64,
        destination_agent_addr: u64,
        condition_id: u32,
        damage: i32,
    },

    /// Condition damage tick that was negated by invulnerability.
    InvulnTick {
        source_agent_addr: u64,
        destination_agent_addr: u64,
        condition_id: u32,
    },

    /// Physical damage.
    Physical {
        source_agent_addr: u64,
        destination_agent_addr: u64,
        skill_id: u32,
        damage: i32,
        result: raw::CbtResult,
    },

    /// Buff applied.
    BuffApplication {
        source_agent_addr: u64,
        destination_agent_addr: u64,
        buff_id: u32,
        duration: i32,
        overstack: u32,
        stack_id: u32,
    },

    /// Buff removed.
    BuffRemove {
        source_agent_addr: u64,
        destination_agent_addr: u64,
        buff_id: u32,
        total_duration: i32,
        longest_stack: i32,
        removal: raw::CbtBuffRemove,
        /// The removed stack, for single and manual removes.
        stack_id: u32,
    },

    /// Initial buff
    BuffInitial {
        source_agent_addr: u64,
        destination_agent_addr: u64,
        buff_id: u32,
        duration: i32,
        stack_id: u32,
    },

    /// Mark the given buff stack as active.
    StackActive { agent_addr: u64, stack_id: u32 },

    /// Reset the duration of the given stack.
    StackReset {
        agent_addr: u64,
        stack_id: u32,
        duration: i32,
    },

    /// Position of the agent has changed.
    Position {
        agent_addr: u64,
        x: f32,
        y: f32,
        z: f32,
    },

    /// Velocity of the agent has changed.
    Velocity {
        agent_addr: u64,
        x: f32,
        y: f32,
        z: f32,
    },

    /// The agent is facing in the given direction.
    Facing { agent_addr: u64, x: f32, y: f32 },

    /// The given agent changed their team.
    TeamChange { agent_addr: u64, team_id: u64 },

    /// Establishes an "attack target" relationship between two agents.
    ///
    /// Attack targets are somewhat not really documented, but the gist seems to be that some
    /// agents act as an "attack target" for other agents. This is mainly for the purpose of some
    /// status update events, such as [`Targetable`][EventKind::Targetable] or
    /// [`MaxHealthUpdate`][EventKind::MaxHealthUpdate].
    ///
    /// Damage events seem to not have attack targets as their target, so if your only goal is to
    /// calculate the damage dealt, you should be fine ignoring attack targets.
    ///
    /// Further sources:
    /// * [AttackTargetEvent.cs](https://github.com/baaron4/GW2-Elite-Insights-Parser/blob/8a0ccd381be8680d53a5840c569d0b8a111cea41/GW2EIParser/Parser/ParsedData/CombatEvents/StatusEvents/AttackTargetEvent.cs)
    /// * [Deimos.cs](https://github.com/baaron4/GW2-Elite-Insights-Parser/blob/8a0ccd381be8680d53a5840c569d0b8a111cea41/GW2EIParser/FightLogic/Raids/W4/Deimos.cs)
    /// * [ConjuredAmalgamate.cs](https://github.com/baaron4/GW2-Elite-Insights-Parser/blob/8a0ccd381be8680d53a5840c569d0b8a111cea41/GW2EIParser/FightLogic/Raids/W6/ConjuredAmalgamate.cs)
    /// * [Adina.cs](https://github.com/baaron4/GW2-Elite-Insights-Parser/blob/8a0ccd381be8680d53a5840c569d0b8a111cea41/GW2EIParser/FightLogic/Raids/W7/Adina.cs)
    AttackTarget {
        agent_addr: u64,
        parent_agent_addr: u64,
        targetable: bool,
    },

    /// Updates the targetable state for the given agent.
    Targetable { agent_addr: u64, targetable: bool },

    /// Information about the map id.
    MapId { map_id: u64 },

    /// Guild identification
    Guild {
        source_agent_addr: u64,
        raw_bytes: [u8; 16],
        api_guild_id: Option<String>,
    },

    /// An error was reported by arcdps.
    Error { text: String },

    /// The given agent has the tag.
    ///
    /// Note that the tag id is volatile and depends on the game build. Do not rely on the actual
    /// value of this!
    Tag { agent_addr: u64, tag_id: i32 },

    /// The given agent has a new barrier percentage.
    ///
    /// The percentage is given multiplied by 100, so 95% is given as 9500.
    BarrierUpdate { agent_addr: u64, percentage: u32 },

    /// The arcdps stats have been reset.
    ///
    /// The given ID is the species ID of the agent that triggered the reset.
    StatReset { species_id: u64 },

    /// When the map instance has been started.
    ///
    /// The instance age is given in milliseconds.
    InstanceStart { age: u64 },

    /// The log's boss agent changed.
    LogNpcUpdate {
        species_id: u64,
        agent_address: u64,
        timestamp: u32,
    },

    /// The fractal scale.
    FractalScale { scale: u32 },

    /// Which ruleset is active.
    Ruleset { ruleset: Ruleset },

    /// A squad ground marker has been placed.
    ///
    /// `x`/`y`/`z` give the coordinates. If they are zero or infinite, the marker has been
    /// removed.
    ///
    /// `marker_index` gives the index of the marker (e.g. 0 is arrow).
    SquadMarker {
        x: f32,
        y: f32,
        z: f32,
        marker_index: u8,
    },

    /// Version string of the arcdps build.
    ArcBuild { build: String },

    /// Glider state of the given agent.
    Glider { agent_addr: u64, deployed: bool },

    /// A stun has been broken early.
    Stunbreak {
        agent_addr: u64,
        remaining_duration: i32,
    },

    /// A graphical effect positioned in the world.
    EffectGround {
        /// The agent that caused this effect.
        source_agent_addr: u64,

        /// The X position of the effect.
        x: f32,

        /// The Y position of the effect.
        y: f32,

        /// The Z position of the effect.
        z: f32,

        /// How long (in milliseconds) the effect lasts.
        duration: u32,

        /// A Trackable ID of the effect.
        effect_id: u32,

        /// The X orientation of the effect times 1000
        orientation_x: i16,

        /// The Y orientation of the effect times 1000
        orientation_y: i16,

        /// The Z orientation of the effect times 1000
        orientation_z: i16,

        /// Whether the effect is on a static or moving platform.
        static_platform: bool,
    },

    /// A graphical effect positioned on an agent.
    EffectAgent {
        /// The agent that caused this effect.
        source_agent_addr: u64,

        /// The agent the effect is attached to.
        destination_agent_addr: u64,

        /// How long (in milliseconds) the effect lasts.
        duration: u8,

        /// A Trackable ID of the effect.
        effect_id: u32,

        /// The X orientation of the effect times 1000
        orientation_x: i16,

        /// The Y orientation of the effect times 1000
        orientation_y: i16,

        /// The Z orientation of the effect times 1000
        orientation_z: i16,

        /// Whether the effect is on a static or moving platform.
        static_platform: bool,
    },

    /// The duration of an active buff stack has changed.
    BuffChange {
        agent_addr: u64,
        buff_id: u32,
        stack_id: u32,
        /// By how much the duration changed, in milliseconds.
        duration_change: i32,
        /// The new duration in milliseconds.
        new_duration: u32,
    },

    /// A missile has been created.
    ///
    /// The missile is identified by its `tracking_id` in the events that follow.
    MissileCreate {
        source_agent_addr: u64,
        x: f32,
        y: f32,
        z: f32,
        skill_id: u32,
        /// The skin of the missile (players only).
        skin_id: u32,
        tracking_id: u32,
    },

    /// A missile has been launched.
    ///
    /// A missile can be launched more than once, for example when it is reflected.
    MissileLaunch {
        source_agent_addr: u64,
        /// The agent that the missile is launched at, or 0.
        target_agent_addr: u64,
        target_x: f32,
        target_y: f32,
        target_z: f32,
        x: f32,
        y: f32,
        z: f32,
        skill_id: u32,
        /// The speed of the missile, as given by arcdps.
        speed: i16,
        /// The radius of the motion, as given by arcdps.
        motion_radius: i16,
        first_launch: bool,
        tracking_id: u32,
    },

    /// A missile has been removed.
    MissileRemove {
        source_agent_addr: u64,
        x: f32,
        y: f32,
        z: f32,
        skill_id: u32,
        /// The total friendly fire damage.
        friendly_fire_damage: i32,
        /// Whether the missile hit at least one enemy along the way.
        hit: bool,
        tracking_id: u32,
    },

    /// A graphical effect has been played on the ground.
    ///
    /// This is what arcdps writes instead of [`EventKind::EffectGround`] since 2025-05-26.
    EffectGroundCreate {
        /// The agent that caused this effect, or 0.
        source_agent_addr: u64,
        x: f32,
        y: f32,
        z: f32,
        /// The orientation of the effect times 1000.
        orientation_x: i16,
        orientation_y: i16,
        orientation_z: i16,
        /// The id of the effect.
        ///
        /// The id is volatile and depends on the game build.
        effect_id: u32,
        /// How long (in milliseconds) the effect lasts. If this is zero, the effect may have a
        /// fixed duration.
        duration: u32,
        /// The scale of the effect.
        scale: f32,
        /// Whether the effect is on a platform that moves.
        moving_platform: bool,
        /// The id under which the effect is removed again, see
        /// [`EventKind::EffectGroundRemove`].
        tracking_id: u32,
    },

    /// A graphical effect on the ground has been stopped.
    EffectGroundRemove { tracking_id: u32 },

    /// A graphical effect has been played around an agent.
    ///
    /// This is what arcdps writes instead of [`EventKind::EffectAgent`] since 2025-05-26.
    EffectAgentCreate {
        /// The agent that caused this effect.
        source_agent_addr: u64,
        /// The agent that the effect is attached to.
        destination_agent_addr: u64,
        /// The id of the effect.
        ///
        /// The id is volatile and depends on the game build.
        effect_id: u32,
        /// How long (in milliseconds) the effect lasts. If this is zero, the effect may have a
        /// fixed duration.
        duration: u32,
        /// The id under which the effect is removed again, see
        /// [`EventKind::EffectAgentRemove`].
        tracking_id: u32,
    },

    /// A graphical effect around an agent has been stopped.
    EffectAgentRemove { agent_addr: u64, tracking_id: u32 },

    /// An effect has been applied to a missile.
    MissileEffect {
        /// The owner of the missile.
        agent_addr: u64,
        effect_id: u32,
        duration: u32,
        /// The tracking id of the missile.
        tracking_id: u32,
    },

    /// The address of a player has changed.
    ///
    /// This happens after the spawn, when the historical data of the player is loaded.
    AddrChange { old_addr: u64, new_addr: u64 },

    /// The map has changed.
    MapChange {
        map_id: u64,
        old_map_id: u64,
        map_type: i32,
    },

    /// The agent has transformed.
    ///
    /// A `transformation_id` of 0 means that the agent is not transformed any more.
    Transformation {
        agent_addr: u64,
        transformation_id: u32,
        duration: i32,
    },

    /// The agent has entered or left stealth.
    StealthChange { agent_addr: u64, stealthed: bool },

    /// The gadget plays a model animation.
    GadgetAnimation { agent_addr: u64, token: u64 },

    /// The name of the gadget is now shown or hidden.
    GadgetName { agent_addr: u64, visible: bool },

    /// A server tick report, written every 25 ticks.
    Tick {
        /// The current (extrapolated) tick.
        tick: u64,
        /// The ticks since the last real tick update.
        since_update: u64,
        /// The ping of the recording player in milliseconds.
        ping: i32,
    },

    /// The agent has teleported to the given position.
    Teleport {
        agent_addr: u64,
        x: f32,
        y: f32,
        z: f32,
    },

    /// The agent has left the ground (`airborne`) or has landed again.
    Jump { agent_addr: u64, airborne: bool },

    /// The agent starts (`start`) or stops to fly to the given position.
    FlyTo {
        agent_addr: u64,
        x: f32,
        y: f32,
        z: f32,
        speed: f32,
        start: bool,
    },

    /// The animation speed of the agent has changed.
    AnimationSpeed { agent_addr: u64, speed: f32 },
}

/// A higher-level representation of a combat event.
///
/// Events can be many things, from damage events to general status messages (e.g. there's
/// [`EventKind::MapId`][EventKind::MapId] to give information about the current map). The main way
/// to use events is to match on the [`EventKind`][EventKind] stored in [`.kind`][Event::kind] and
/// then decide how to proceed. Note that all [`Event`][Event]s have certain fields that are always
/// present, but they might not always be useful or contain sensible information. This is just an
/// artifact of how arcdps saves the events.
///
/// The main way to deal with events is to iterate/use the [`.events()`][super::Log::events]
/// provided by a parsed [`Log`][super::Log]. However, if you end up working with raw events
/// ([`CbtEvent`][raw::CbtEvent]), then you can convert them to a "high-level" event using the
/// standard [`TryFrom`][TryFrom]/[`TryInto`][std::convert::TryInto] mechanisms:
///
/// ```no_run
/// # use evtclib::{raw, Event};
/// use std::convert::TryInto;
/// let raw_event: raw::CbtEvent = panic!();
/// let event: Event = raw_event.try_into().unwrap();
/// ```
///
/// Note that if you plan on re-using the raw event afterwards, you should use the implementation
/// that works on a reference instead: `Event::try_from(&raw_event)`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, CopyGetters, Getters)]
pub struct Event {
    /// The time when the event happened.
    ///
    /// This are the milliseconds since Windows has been started (`timeGetTime()`).
    #[get_copy = "pub"]
    time: u64,
    /// The kind of the event.
    #[get = "pub"]
    kind: EventKind,
    /// Whether the agent had more than 90% of its health.
    ///
    /// This is the scholar threshold.
    #[get_copy = "pub"]
    is_ninety: bool,
    /// Whether the target health was below 50%.
    ///
    /// This is the threshold for many runes and trait damage modifiers (e.g.
    /// *Bolt to the Heart*).
    #[get_copy = "pub"]
    is_fifty: bool,
    /// Whether the source agent was moving.
    #[get_copy = "pub"]
    is_moving: bool,
    /// Whether the source agent was flanking the target.
    #[get_copy = "pub"]
    is_flanking: bool,
    /// Whether some (or all) damage was mitigated by shields.
    #[get_copy = "pub"]
    is_shields: bool,
}

impl TryFrom<raw::CbtEvent> for Event {
    type Error = FromRawEventError;
    /// Convenience method to avoid manual borrowing.
    ///
    /// Note that this conversion will consume the event, so if you plan on re-using it, use the
    /// `TryFrom<&raw::CbtEvent>` implementation that works with a reference.
    fn try_from(raw_event: raw::CbtEvent) -> Result<Self, Self::Error> {
        Event::try_from(&raw_event)
    }
}

impl TryFrom<&raw::CbtEvent> for Event {
    type Error = FromRawEventError;

    /// Transform a raw event to a "high-level" event.
    ///
    /// If the event is not known, or some other error occured, `None` is
    /// returned.
    ///
    /// * `raw_event` - the raw event to transform.
    fn try_from(raw_event: &raw::CbtEvent) -> Result<Self, Self::Error> {
        use raw::CbtStateChange;
        let state_change = CbtStateChange::from_u8(raw_event.is_statechange).ok_or(
            FromRawEventError::ParseError(raw::ParseError::UnknownStateChange(
                raw_event.is_statechange,
            )),
        )?;
        let kind = match state_change {
            // Check for state change events first.
            CbtStateChange::EnterCombat => EventKind::EnterCombat {
                agent_addr: raw_event.src_agent,
                subgroup: raw_event.dst_agent,
            },
            CbtStateChange::ExitCombat => EventKind::ExitCombat {
                agent_addr: raw_event.src_agent,
            },
            CbtStateChange::ChangeUp => EventKind::ChangeUp {
                agent_addr: raw_event.src_agent,
            },
            CbtStateChange::ChangeDead => EventKind::ChangeDead {
                agent_addr: raw_event.src_agent,
            },
            CbtStateChange::ChangeDown => EventKind::ChangeDown {
                agent_addr: raw_event.src_agent,
            },
            CbtStateChange::Spawn => EventKind::Spawn {
                agent_addr: raw_event.src_agent,
            },
            CbtStateChange::Despawn => EventKind::Despawn {
                agent_addr: raw_event.src_agent,
            },
            CbtStateChange::HealthUpdate => EventKind::HealthUpdate {
                agent_addr: raw_event.src_agent,
                health: raw_event.dst_agent as u16,
            },
            CbtStateChange::LogStart => EventKind::LogStart {
                server_timestamp: raw_event.value as u32,
                local_timestamp: raw_event.buff_dmg as u32,
            },
            CbtStateChange::LogEnd => EventKind::LogEnd {
                server_timestamp: raw_event.value as u32,
                local_timestamp: raw_event.buff_dmg as u32,
            },
            CbtStateChange::WeapSwap => EventKind::WeaponSwap {
                agent_addr: raw_event.src_agent,
                set: WeaponSet::from_u64(raw_event.dst_agent),
            },
            CbtStateChange::MaxHealthUpdate => EventKind::MaxHealthUpdate {
                agent_addr: raw_event.src_agent,
                max_health: raw_event.dst_agent,
            },
            CbtStateChange::PointOfView => EventKind::PointOfView {
                agent_addr: raw_event.src_agent,
            },
            CbtStateChange::Language => EventKind::Language {
                language: raw::Language::from_u64(raw_event.src_agent)
                    .ok_or(FromRawEventError::UnknownLanguage)?,
            },
            CbtStateChange::GwBuild => EventKind::Build {
                build: raw_event.src_agent,
            },
            CbtStateChange::ShardId => EventKind::ShardId {
                shard_id: raw_event.src_agent,
            },
            CbtStateChange::Reward => EventKind::Reward {
                reward_id: raw_event.dst_agent,
                reward_type: raw_event.value,
            },
            CbtStateChange::Guild => EventKind::Guild {
                source_agent_addr: raw_event.src_agent,
                raw_bytes: get_guild_id_bytes(raw_event),
                api_guild_id: get_api_guild_string(&get_guild_id_bytes(raw_event)),
            },
            CbtStateChange::Position => EventKind::Position {
                agent_addr: raw_event.src_agent,
                x: f32::from_bits((raw_event.dst_agent & 0xffff_ffff) as u32),
                y: f32::from_bits((raw_event.dst_agent >> 32) as u32),
                z: f32::from_bits(raw_event.value as u32),
            },
            CbtStateChange::Velocity => EventKind::Velocity {
                agent_addr: raw_event.src_agent,
                x: f32::from_bits((raw_event.dst_agent & 0xffff_ffff) as u32),
                y: f32::from_bits((raw_event.dst_agent >> 32) as u32),
                z: f32::from_bits(raw_event.value as u32),
            },
            CbtStateChange::Facing => EventKind::Facing {
                agent_addr: raw_event.src_agent,
                x: f32::from_bits((raw_event.dst_agent & 0xffff_ffff) as u32),
                y: f32::from_bits((raw_event.dst_agent >> 32) as u32),
            },
            CbtStateChange::MapId => EventKind::MapId {
                map_id: raw_event.src_agent,
            },
            CbtStateChange::TeamChange => EventKind::TeamChange {
                agent_addr: raw_event.src_agent,
                team_id: raw_event.dst_agent,
            },
            CbtStateChange::AttackTarget => EventKind::AttackTarget {
                agent_addr: raw_event.src_agent,
                parent_agent_addr: raw_event.dst_agent,
                targetable: raw_event.value != 0,
            },
            CbtStateChange::Targetable => EventKind::Targetable {
                agent_addr: raw_event.src_agent,
                targetable: raw_event.dst_agent != 0,
            },
            CbtStateChange::Error => {
                let data = get_error_bytes(raw_event);
                EventKind::Error {
                    text: raw::cstr_up_to_nul(&data)
                        .ok_or(FromRawEventError::InvalidText)?
                        .to_string_lossy()
                        .into_owned(),
                }
            }
            CbtStateChange::Tag => EventKind::Tag {
                agent_addr: raw_event.src_agent,
                tag_id: raw_event.value,
            },
            CbtStateChange::BuffInitial => EventKind::BuffInitial {
                source_agent_addr: raw_event.src_agent,
                destination_agent_addr: raw_event.dst_agent,
                buff_id: raw_event.skillid,
                duration: raw_event.value,
                stack_id: raw_event.padding_end,
            },
            // The README says "internal use, won't see anywhere", so if we find one, we treat it
            // as an error.
            CbtStateChange::ReplInfo
                | CbtStateChange::IdleEvent => {
                    return Err(FromRawEventError::UnexpectedInternalEvent)
                },
            CbtStateChange::StackActive => EventKind::StackActive {
                agent_addr: raw_event.src_agent,
                stack_id: raw_event.dst_agent as u32,
            },
            CbtStateChange::StackReset => EventKind::StackReset {
                agent_addr: raw_event.src_agent,
                stack_id: raw_event.padding_end,
                duration: raw_event.value,
            },
            CbtStateChange::BarrierUpdate => EventKind::BarrierUpdate {
                agent_addr: raw_event.src_agent,
                percentage: raw_event.dst_agent as u32,
            },
            CbtStateChange::StatReset => EventKind::StatReset {
                species_id: raw_event.src_agent
            },
            CbtStateChange::InstanceStart => EventKind::InstanceStart {
                age: raw_event.src_agent,
            },
            CbtStateChange::LogNpcUpdate => EventKind::LogNpcUpdate {
                species_id: raw_event.src_agent,
                agent_address: raw_event.dst_agent,
                timestamp: u32::from_le_bytes(raw_event.value.to_le_bytes()),
            },
            CbtStateChange::FractalScale => EventKind::FractalScale {
                scale: raw_event.src_agent as u32,
            },
            CbtStateChange::Ruleset => EventKind::Ruleset {
                ruleset: if raw_event.src_agent & 1 > 0 {
                    Ruleset::PvE
                } else if raw_event.src_agent & 2 > 0 {
                    Ruleset::WvW
                } else if raw_event.src_agent & 4 > 0 {
                    Ruleset::PvP
                } else {
                    return Err(FromRawEventError::UnknownRuleset);
                }
            },
            CbtStateChange::SquadMarker => EventKind::SquadMarker {
                x: f32::from_bits((raw_event.src_agent & 0xffff_ffff) as u32),
                y: f32::from_bits((raw_event.src_agent >> 32) as u32),
                z: f32::from_bits((raw_event.dst_agent & 0xffff_ffff) as u32),
                marker_index: raw_event.skillid as u8,
            },
            CbtStateChange::ArcBuild => {
                // Skip 8 bytes because the text starts at src_agent, and not at time.
                let data = &get_error_bytes(raw_event)[8..];
                EventKind::ArcBuild {
                    build: raw::cstr_up_to_nul(data)
                        .ok_or(FromRawEventError::InvalidText)?
                        .to_string_lossy()
                        .into_owned(),
                }
            },
            CbtStateChange::Glider => EventKind::Glider {
                agent_addr: raw_event.src_agent,
                deployed: raw_event.value > 0,
            },
            CbtStateChange::Stunbreak => EventKind::Stunbreak {
                agent_addr: raw_event.src_agent,
                remaining_duration: raw_event.value,
            },
            CbtStateChange::Effect2 => {
                if raw_event.dst_agent == 0 {
                    EventKind::EffectGround {
                        source_agent_addr: raw_event.src_agent,
                        x: f32::from_le_bytes(raw_event.value.to_le_bytes()),
                        y: f32::from_le_bytes(raw_event.buff_dmg.to_le_bytes()),
                        z: f32::from_le_bytes(raw_event.overstack_value.to_le_bytes()),
                        duration: u32::from_le_bytes(
                            [
                                raw_event.iff,
                                raw_event.buff,
                                raw_event.result,
                                raw_event.is_activation
                            ]),
                        effect_id: u32::from_le_bytes(
                            [raw_event.is_buffremove, raw_event.is_ninety, raw_event.is_fifty, raw_event.is_moving]),
                        orientation_x: i16::from_le_bytes([raw_event.is_shields, raw_event.is_offcycle]),
                        orientation_y: (raw_event.padding_end & 0xffff) as i16,
                        orientation_z: (raw_event.padding_end >> 16) as i16,
                        static_platform: raw_event.is_flanking != 0,
                    }
                } else {
                    EventKind::EffectAgent {
                        source_agent_addr: raw_event.src_agent,
                        destination_agent_addr: raw_event.dst_agent,
                        duration: raw_event.iff,
                        effect_id: u32::from_le_bytes(
                            [raw_event.is_buffremove, raw_event.is_ninety, raw_event.is_fifty, raw_event.is_moving]),
                        orientation_x: i16::from_le_bytes([raw_event.is_shields, raw_event.is_offcycle]),
                        orientation_y: (raw_event.padding_end & 0xffff) as i16,
                        orientation_z: (raw_event.padding_end >> 16) as i16,
                        static_platform: raw_event.is_flanking != 0,
                    }
                }
            },
            // Since 2026, arcdps writes skill activations and buff changes as statechanges of
            // their own instead of as plain combat events. They mean the same, so they become the
            // same events.
            CbtStateChange::AnimationStart => EventKind::SkillUse {
                source_agent_addr: raw_event.src_agent,
                skill_id: raw_event.skillid,
                activation: Activation::Normal(raw_event.value),
            },
            CbtStateChange::AnimationStop => EventKind::SkillUse {
                source_agent_addr: raw_event.src_agent,
                skill_id: raw_event.skillid,
                activation: stop_activation(raw_event)?,
            },
            CbtStateChange::BuffApply => EventKind::BuffApplication {
                source_agent_addr: raw_event.src_agent,
                destination_agent_addr: raw_event.dst_agent,
                buff_id: raw_event.skillid,
                duration: raw_event.value,
                overstack: raw_event.overstack_value,
                stack_id: raw_event.padding_end,
            },
            CbtStateChange::BuffRemoveSingle | CbtStateChange::BuffRemoveAll => {
                EventKind::BuffRemove {
                    source_agent_addr: raw_event.src_agent,
                    destination_agent_addr: raw_event.dst_agent,
                    buff_id: raw_event.skillid,
                    total_duration: raw_event.value,
                    longest_stack: raw_event.buff_dmg,
                    stack_id: raw_event.padding_end,
                    removal: match raw::CbtBuffRemove::from_u8(raw_event.is_buffremove) {
                        Some(raw::CbtBuffRemove::None) | None => {
                            return Err(FromRawEventError::ParseError(
                                raw::ParseError::InvalidData,
                            ))
                        }
                        Some(removal) => removal,
                    },
                }
            }
            CbtStateChange::BuffChange => EventKind::BuffChange {
                agent_addr: raw_event.dst_agent,
                buff_id: raw_event.skillid,
                stack_id: raw_event.padding_end,
                duration_change: raw_event.value,
                new_duration: raw_event.overstack_value,
            },
            CbtStateChange::MissileCreate => {
                let bytes = Bytes::from(raw_event);
                let [x, y, z] = bytes.position(Bytes::VALUE);
                EventKind::MissileCreate {
                    source_agent_addr: raw_event.src_agent,
                    x,
                    y,
                    z,
                    skill_id: raw_event.skillid,
                    skin_id: raw_event.overstack_value,
                    tracking_id: raw_event.padding_end,
                }
            }
            CbtStateChange::MissileLaunch => {
                let bytes = Bytes::from(raw_event);
                let [target_x, target_y, target_z] = bytes.position(Bytes::VALUE);
                let [x, y, z] = bytes.position(Bytes::VALUE + 6);
                EventKind::MissileLaunch {
                    source_agent_addr: raw_event.src_agent,
                    target_agent_addr: raw_event.dst_agent,
                    target_x,
                    target_y,
                    target_z,
                    x,
                    y,
                    z,
                    skill_id: raw_event.skillid,
                    speed: bytes.i16_at(Bytes::IS_SHIELDS),
                    motion_radius: bytes.i16_at(Bytes::RESULT),
                    first_launch: raw_event.is_flanking != 0,
                    tracking_id: raw_event.padding_end,
                }
            }
            CbtStateChange::MissileRemove => {
                let [x, y, z] = Bytes::from(raw_event).position(Bytes::BUFF_DMG);
                EventKind::MissileRemove {
                    source_agent_addr: raw_event.src_agent,
                    x,
                    y,
                    z,
                    skill_id: raw_event.skillid,
                    friendly_fire_damage: raw_event.value,
                    hit: raw_event.is_flanking != 0,
                    tracking_id: raw_event.padding_end,
                }
            }
            CbtStateChange::EffectGroundCreate => {
                let bytes = Bytes::from(raw_event);
                let [x, y, z] = bytes.position(Bytes::DST_AGENT);
                let scale = bytes.i16_at(Bytes::IS_SHIELDS);
                EventKind::EffectGroundCreate {
                    source_agent_addr: raw_event.src_agent,
                    x,
                    y,
                    z,
                    orientation_x: bytes.i16_at(Bytes::DST_AGENT + 6),
                    orientation_y: bytes.i16_at(Bytes::DST_AGENT + 8),
                    orientation_z: bytes.i16_at(Bytes::DST_AGENT + 10),
                    effect_id: raw_event.skillid,
                    duration: bytes.u32_at(Bytes::IFF),
                    scale: if scale == 0 {
                        1.0
                    } else {
                        f32::from(scale) / 1000.0
                    },
                    moving_platform: raw_event.is_flanking != 0,
                    tracking_id: raw_event.padding_end,
                }
            }
            CbtStateChange::EffectGroundRemove => EventKind::EffectGroundRemove {
                tracking_id: raw_event.padding_end,
            },
            CbtStateChange::EffectAgentCreate => EventKind::EffectAgentCreate {
                source_agent_addr: raw_event.src_agent,
                destination_agent_addr: raw_event.dst_agent,
                effect_id: raw_event.skillid,
                duration: Bytes::from(raw_event).u32_at(Bytes::IFF),
                tracking_id: raw_event.padding_end,
            },
            CbtStateChange::EffectAgentRemove => EventKind::EffectAgentRemove {
                agent_addr: raw_event.src_agent,
                tracking_id: raw_event.padding_end,
            },
            CbtStateChange::MissileEffect => EventKind::MissileEffect {
                agent_addr: raw_event.dst_agent,
                effect_id: raw_event.skillid,
                duration: raw_event.value as u32,
                tracking_id: raw_event.padding_end,
            },
            CbtStateChange::IidChange => EventKind::AddrChange {
                old_addr: raw_event.src_agent,
                new_addr: raw_event.dst_agent,
            },
            CbtStateChange::MapChange => EventKind::MapChange {
                map_id: raw_event.src_agent,
                old_map_id: raw_event.dst_agent,
                map_type: raw_event.value,
            },
            CbtStateChange::Transformation => EventKind::Transformation {
                agent_addr: raw_event.src_agent,
                transformation_id: raw_event.skillid,
                duration: raw_event.value,
            },
            CbtStateChange::StealthChange => EventKind::StealthChange {
                agent_addr: raw_event.src_agent,
                stealthed: raw_event.dst_agent == 1,
            },
            CbtStateChange::GadgetAnimation => EventKind::GadgetAnimation {
                agent_addr: raw_event.src_agent,
                token: raw_event.dst_agent,
            },
            CbtStateChange::GadgetName => EventKind::GadgetName {
                agent_addr: raw_event.src_agent,
                visible: raw_event.dst_agent == 1,
            },
            CbtStateChange::Tick => EventKind::Tick {
                tick: raw_event.src_agent,
                since_update: raw_event.dst_agent,
                ping: raw_event.value,
            },
            CbtStateChange::Teleport => {
                let bytes = Bytes::from(raw_event);
                EventKind::Teleport {
                    agent_addr: raw_event.src_agent,
                    x: bytes.f32_at(Bytes::DST_AGENT),
                    y: bytes.f32_at(Bytes::DST_AGENT + 4),
                    z: bytes.f32_at(Bytes::DST_AGENT + 8),
                }
            }
            CbtStateChange::Jump => EventKind::Jump {
                agent_addr: raw_event.src_agent,
                airborne: raw_event.dst_agent == 1,
            },
            CbtStateChange::FlyTo => {
                let bytes = Bytes::from(raw_event);
                let [x, y, z] = bytes.position(Bytes::DST_AGENT);
                EventKind::FlyTo {
                    agent_addr: raw_event.src_agent,
                    x,
                    y,
                    z,
                    speed: f32::from(bytes.i16_at(Bytes::DST_AGENT + 6)) * 10.0,
                    start: raw_event.is_flanking != 0,
                }
            }
            CbtStateChange::AnimationSpeed => EventKind::AnimationSpeed {
                agent_addr: raw_event.src_agent,
                speed: Bytes::from(raw_event).f32_at(Bytes::VALUE),
            },
            // The README says "internal use", so if we find one, we treat it as an error.
            CbtStateChange::EarlyExit => {
                return Err(FromRawEventError::UnexpectedInternalEvent)
            }
            // XXX: implement proper handling of those events!
            CbtStateChange::BuffInfo
            | CbtStateChange::BuffFormula
            | CbtStateChange::SkillInfo
            | CbtStateChange::SkillTiming
            | CbtStateChange::BreakbarState
            | CbtStateChange::BreakbarPercent
            | CbtStateChange::RateHealth
            | CbtStateChange::IdToGuid
            | CbtStateChange::WvwTeams
            | CbtStateChange::WvwObjectiveStatus
            | CbtStateChange::GadgetCaptureOutlineShow
            | CbtStateChange::GadgetCaptureSplitPercent
            | CbtStateChange::GadgetCaptureOutlineHide
            | CbtStateChange::GadgetCaptureOutlinePoint
            | CbtStateChange::PvpScoreUpdate
            // Undocumented client data:
            | CbtStateChange::GadgetModelInfo
            | CbtStateChange::AgentInfo
            | CbtStateChange::AbilityStep
            // Probably not too useful for us:
            | CbtStateChange::Extension
            | CbtStateChange::ApiDelayed
            | CbtStateChange::ExtensionCombat
            // Retired, would need to find docs first:
            | CbtStateChange::Last90BeforeDown
            | CbtStateChange::Effect => {
                return Err(FromRawEventError::UnknownStateChange(
                    state_change
                ))
            }

            CbtStateChange::None => check_activation(raw_event)?,
        };
        Ok(Event {
            time: raw_event.time,
            kind,
            is_ninety: raw_event.is_ninety != 0,
            is_fifty: raw_event.is_fifty != 0,
            is_moving: raw_event.is_moving != 0,
            is_flanking: raw_event.is_flanking != 0,
            is_shields: raw_event.is_shields != 0,
        })
    }
}

fn check_activation(raw_event: &raw::CbtEvent) -> Result<EventKind, FromRawEventError> {
    use crate::raw::CbtActivation;

    match raw_event.is_activation {
        0 => check_buffremove(raw_event),

        activation => Ok(EventKind::SkillUse {
            source_agent_addr: raw_event.src_agent,
            skill_id: raw_event.skillid,
            activation: match CbtActivation::from_u8(activation)
                .ok_or(FromRawEventError::ParseError(raw::ParseError::InvalidData))?
            {
                CbtActivation::Quickness => Activation::Quickness(raw_event.value),
                CbtActivation::Normal => Activation::Normal(raw_event.value),
                CbtActivation::CancelFire => Activation::CancelFire(raw_event.value),
                CbtActivation::CancelCancel => Activation::CancelCancel(raw_event.value),
                CbtActivation::Reset => Activation::Reset,
                CbtActivation::NoData => Activation::NoData(raw_event.value),
                // Already checked and handled above
                CbtActivation::None => unreachable!(),
            },
        }),
    }
}

/// Returns how the animation of an [`AnimationStop`][raw::CbtStateChange::AnimationStop] ended.
fn stop_activation(raw_event: &raw::CbtEvent) -> Result<Activation, FromRawEventError> {
    use crate::raw::CbtActivation;

    match CbtActivation::from_u8(raw_event.is_activation) {
        Some(CbtActivation::CancelFire) => Ok(Activation::CancelFire(raw_event.value)),
        Some(CbtActivation::CancelCancel) => Ok(Activation::CancelCancel(raw_event.value)),
        Some(CbtActivation::Reset) => Ok(Activation::Reset),
        Some(CbtActivation::NoData) => Ok(Activation::NoData(raw_event.value)),
        // Those start an animation, they cannot stop one.
        Some(CbtActivation::None | CbtActivation::Normal | CbtActivation::Quickness) | None => {
            Err(FromRawEventError::ParseError(raw::ParseError::InvalidData))
        }
    }
}

/// The bytes of a raw event, to read the values that arcdps stores across its fields.
struct Bytes([u8; raw::CbtEvent::SIZE]);

impl From<&raw::CbtEvent> for Bytes {
    fn from(raw_event: &raw::CbtEvent) -> Self {
        Self(raw_event.to_bytes())
    }
}

impl Bytes {
    const DST_AGENT: usize = 16;
    const VALUE: usize = 24;
    const BUFF_DMG: usize = 28;
    const IFF: usize = 48;
    const RESULT: usize = 50;
    const IS_SHIELDS: usize = 58;

    fn i16_at(&self, offset: usize) -> i16 {
        i16::from_le_bytes([self.0[offset], self.0[offset + 1]])
    }

    fn u32_at(&self, offset: usize) -> u32 {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(&self.0[offset..offset + 4]);
        u32::from_le_bytes(bytes)
    }

    fn f32_at(&self, offset: usize) -> f32 {
        f32::from_bits(self.u32_at(offset))
    }

    /// Reads a position that arcdps stored as `int16[3]`, divided by 10.
    fn position(&self, offset: usize) -> [f32; 3] {
        [0, 2, 4].map(|coordinate| f32::from(self.i16_at(offset + coordinate)) * 10.0)
    }
}

fn check_buffremove(raw_event: &raw::CbtEvent) -> Result<EventKind, FromRawEventError> {
    use raw::CbtBuffRemove;
    match CbtBuffRemove::from_u8(raw_event.is_buffremove)
        .ok_or(FromRawEventError::ParseError(raw::ParseError::InvalidData))?
    {
        CbtBuffRemove::All => Ok(EventKind::BuffRemove {
            source_agent_addr: raw_event.src_agent,
            destination_agent_addr: raw_event.dst_agent,
            buff_id: raw_event.skillid,
            total_duration: raw_event.value,
            longest_stack: raw_event.buff_dmg,
            removal: CbtBuffRemove::All,
            stack_id: raw_event.padding_end,
        }),
        CbtBuffRemove::Single => Ok(EventKind::BuffRemove {
            source_agent_addr: raw_event.src_agent,
            destination_agent_addr: raw_event.dst_agent,
            buff_id: raw_event.skillid,
            total_duration: raw_event.value,
            longest_stack: raw_event.buff_dmg,
            removal: CbtBuffRemove::Single,
            stack_id: raw_event.padding_end,
        }),
        CbtBuffRemove::Manual => Ok(EventKind::BuffRemove {
            source_agent_addr: raw_event.src_agent,
            destination_agent_addr: raw_event.dst_agent,
            buff_id: raw_event.skillid,
            total_duration: raw_event.value,
            longest_stack: raw_event.buff_dmg,
            removal: CbtBuffRemove::Manual,
            stack_id: raw_event.padding_end,
        }),
        _ => check_damage(raw_event),
    }
}

fn check_damage(raw_event: &raw::CbtEvent) -> Result<EventKind, FromRawEventError> {
    if raw_event.buff == 0
        && raw::IFF::from_u8(raw_event.iff).unwrap_or_default() == raw::IFF::Foe
        && raw_event.dst_agent != 0
    {
        Ok(EventKind::Physical {
            source_agent_addr: raw_event.src_agent,
            destination_agent_addr: raw_event.dst_agent,
            skill_id: raw_event.skillid,
            damage: raw_event.value,
            result: raw::CbtResult::from_u8(raw_event.result)
                .ok_or(FromRawEventError::ParseError(raw::ParseError::InvalidData))?,
        })
    } else if raw_event.buff == 1
        && raw_event.buff_dmg != 0
        && raw_event.dst_agent != 0
        && raw_event.value == 0
    {
        Ok(EventKind::ConditionTick {
            source_agent_addr: raw_event.src_agent,
            destination_agent_addr: raw_event.dst_agent,
            condition_id: raw_event.skillid,
            damage: raw_event.buff_dmg,
        })
    } else if raw_event.buff == 1 && raw_event.buff_dmg == 0 && raw_event.value != 0 {
        Ok(EventKind::BuffApplication {
            source_agent_addr: raw_event.src_agent,
            destination_agent_addr: raw_event.dst_agent,
            buff_id: raw_event.skillid,
            duration: raw_event.value,
            overstack: raw_event.overstack_value,
            stack_id: raw_event.padding_end,
        })
    } else if raw_event.buff == 1 && raw_event.buff_dmg == 0 && raw_event.value == 0 {
        Ok(EventKind::InvulnTick {
            source_agent_addr: raw_event.src_agent,
            destination_agent_addr: raw_event.dst_agent,
            condition_id: raw_event.skillid,
        })
    } else {
        Err(FromRawEventError::UnknownDamageEvent)
    }
}

fn get_guild_id_bytes(raw_event: &raw::CbtEvent) -> [u8; 16] {
    let mut result = [0; 16];
    let mut cursor = io::Cursor::new(&mut result as &mut [u8]);
    cursor.write_u64::<BigEndian>(raw_event.dst_agent).unwrap();
    cursor.write_i32::<BigEndian>(raw_event.value).unwrap();
    cursor.write_i32::<BigEndian>(raw_event.buff_dmg).unwrap();
    result
}

fn get_api_guild_string(bytes: &[u8; 16]) -> Option<String> {
    if bytes == &[0; 16] {
        return None;
    }
    static PACKS: &[&[usize]] = &[
        &[4, 5, 6, 7],
        &[2, 3],
        &[0, 1],
        &[11, 10],
        &[9, 8, 15, 14, 13, 12],
    ];
    let result = PACKS
        .iter()
        .map(|p| {
            p.iter().fold(String::new(), |mut output, i| {
                let _ = write!(output, "{:02X}", bytes[*i]);
                output
            })
        })
        .collect::<Vec<String>>()
        .join("-");
    Some(result)
}

fn get_error_bytes(raw_event: &raw::CbtEvent) -> [u8; 32] {
    let mut result = [0; 32];
    let mut cursor = io::Cursor::new(&mut result as &mut [u8]);
    cursor.write_u64::<LE>(raw_event.time).unwrap();
    cursor.write_u64::<LE>(raw_event.src_agent).unwrap();
    cursor.write_u64::<LE>(raw_event.dst_agent).unwrap();
    cursor.write_i32::<LE>(raw_event.value).unwrap();
    cursor.write_i32::<LE>(raw_event.buff_dmg).unwrap();
    result
}

/// The different weapon-sets in game.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeaponSet {
    /// First water weapon set.
    Water0,
    /// Second water weapon set.
    Water1,
    /// First land set.
    Land0,
    /// Second land set.
    Land1,
    /// An unknown weapon set.
    ///
    /// This can be caused by bundles or anything else that uses the "weapon swap"
    /// event but is not a normal weapon set.
    Unknown(u8),
}

impl WeaponSet {
    /// Parse a given integer into the correct enum value.
    fn from_u64(value: u64) -> WeaponSet {
        match value {
            // magic constants from arcdps README
            0 => WeaponSet::Water0,
            1 => WeaponSet::Water1,
            4 => WeaponSet::Land0,
            5 => WeaponSet::Land1,
            _ => WeaponSet::Unknown(value as u8),
        }
    }
}

/// The different types to activate a skill.
///
/// The parameter is the animation time in milliseconds.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Activation {
    /// The skill was activated with quickness.
    Quickness(i32),
    /// The skill was activated normally.
    Normal(i32),
    /// The skill was cancelled with reaching the channel time.
    CancelFire(i32),
    /// The skill was cancelled without reaching the channel time.
    CancelCancel(i32),
    /// The channel was completed successfully.
    Reset,
    /// Like [`CancelFire`][Activation::CancelFire], but the expected duration of the skill was
    /// zero or uncertain.
    NoData(i32),
}
