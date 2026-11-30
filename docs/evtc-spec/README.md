# arcdps EVTC specification (reference copy)

Public reference text published by the arcdps author, kept here so that the
parser can be compared against the exact revision it was written for.

Fetched on 2026-11-30.

| File                      | Source                                                          | Upstream date |
| ------------------------- | --------------------------------------------------------------- | ------------- |
| `README.txt`              | <https://www.deltaconnected.com/arcdps/evtc/README.txt>         | 2026-10-20    |
| `writeencounter.cpp`      | <https://www.deltaconnected.com/arcdps/evtc/writeencounter.cpp> |               |
| `arcdps-changes-evtc.txt` | <https://www.deltaconnected.com/arcdps/> ("changes" section)    | 2026-11-15    |

`README.txt` and `writeencounter.cpp` are verbatim. `arcdps-changes-evtc.txt`
holds only the `evtc:` and `api:` lines of the change list, verbatim; the page
goes back no further than august 2026. The `evtc.h` and `example.cpp` that
older documentation links to are no longer published (HTTP 404).

## Newer than the README

The change list is newer than `README.txt`:

- `CBTS_ANIMATIONSPEED` (nov.15.2026) is not in the README. Elite Insights
  (`GW2EIEvtcParser/ParserHelpers/ArcDPSEnums.cs`) has it as statechange 92,
  with `src_agent` the agent and `value` a float holding the speed.
- "ability flags" were added to `CBTS_ABILITYINFO` (nov.15.2026) without a
  documented field.

## Cross-check

Where the README is terse, the field layouts were compared with Elite
Insights, the most complete EVTC parser:
<https://github.com/baaron4/GW2-Elite-Insights-Parser> (commit `c2b04de`,
2026-11-28).
