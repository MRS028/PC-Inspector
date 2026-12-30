# Assessment methodology

Methodology version **1**. The rules live in `src-tauri/core/src/assessment.rs`; the number changes when they change.
There is no learned model and no hidden weight: the Buying assistant shows every deduction.

## Score

| Area | Share | What is judged |
|---|---|---|
| Drive condition | 25 | health of every internal drive, recorded drive errors |
| Battery condition | 15 | capacity left; only for computers with a battery |
| Errors and stability | 20 | hardware errors, unexpected shutdowns, device problems, memory test, temperatures, speed limits |
| Physical condition | 25 | the 17 checks done by the user; parts that do not exist are left out |
| Fit for the use | 15 | processor cores, memory, SSD size, dedicated graphics memory |

Each area starts at 100. A critical diagnostic costs 70 points, a warning 25, a physical part that does not work 30, a
concern 12, a component below the minimum 30 and one below the recommendation 10. Keeping less than 85% of the speed
under constant load costs 25.

    score    = Σ (share × evidence × area score) / Σ (share × evidence)
    judged % = Σ (share × evidence) / Σ share

`evidence` is the part of an area that could be judged, from 0 to 1. Something that was not checked therefore lowers
the judged share and never the score. No score is given when less than 50% could be judged.

Free space, momentary load, memory speed settings, TPM and Secure Boot are listed as findings where useful, but they do
not change the score because they are not signs of wear.

## Verdict

1. **Serious concerns**: any critical finding, or a keyboard, touchpad, USB port, charging port or hinge that does not
   work, whatever the score is.
2. **Not enough information**: less than 50% judged.
3. **Check these points**: at least one warning.
4. **No concerns found**: nothing found in the part that was judged.

No verdict says that a purchase is safe.

## What each use needs (minimum / recommended)

| Use | Cores | Memory GB | SSD GB | Graphics memory GB |
|---|---|---|---|---|
| Everyday, education | 2 / 4 | 8 / 8 | 120 / 240 | |
| Office | 2 / 4 | 8 / 16 | 120 / 240 | |
| Web development | 4 / 6 | 8 / 16 | 240 / 480 | |
| Programming | 4 / 8 | 16 / 32 | 240 / 480 | |
| Gaming | 4 / 6 | 16 / 32 | 480 / 960 | 6 / 8 |
| Video editing | 6 / 8 | 16 / 32 | 480 / 960 | 4 / 8 |
| AI and machine learning | 6 / 8 | 32 / 64 | 480 / 960 | 8 / 16 |

These values are conventions of this project. They do not consider the generation of a processor or a graphics card.

## Price

PC Inspect has no price list. It compares the asking price with the local price that the user enters: within 5% is
about the same, and 40% or more below is unusual and a reason to ask questions.

## Sold as new

More than 50 power-on hours of a drive or more than 20 battery cycles contradict "new" and are listed as a finding.

## Compatibility data

`src-tauri/core/data/platforms.json` lists processor sockets with the manufacturer page and the date on which it was
checked. A socket that is not listed gives the answer "not known".
