# Assessment methodology

Methodology version **3**. The rules live in `src-tauri/core/src/assessment.rs`; the number changes when they change.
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

The easy check judges all eight uses at once. The weakest part decides the result of a use.

## Test results

`results.rs` puts each value next to the value it should have. The limits of recorded values are those of
[DIAGNOSTIC_RULES.md](DIAGNOSTIC_RULES.md). The limits of the speed tests are:

| Test | Should be |
|---|---|
| Processor speed kept under 10 seconds of load | 85% or more |
| Memory reading speed | 40% of the peak of one module (configured MT/s × 8 bytes) or more |
| Drive, large files | NVMe SSD 1000 MB/s, SATA SSD 250 MB/s, hard disk 60 MB/s or more |
| Drive, small files | SSD 2500, hard disk 40 accesses per second or more |

These limits are conventions of this project for the tests in [BENCHMARK_METHODOLOGY.md](BENCHMARK_METHODOLOGY.md), not
promises of a manufacturer. They are low on purpose, so a power saving mode does not look like a fault. The kind of drive
comes from the drive that held the test file; a drive of unknown kind is not judged. A slow drive or memory is listed as a
warning and costs no points. A test that was not run is shown as "Not tested", never as good.

## Price

PC Inspect has no price list. It compares the asking price with the local price that the user enters: within 5% is
about the same, and 40% or more below is unusual and a reason to ask questions.

## Sold as new

More than 50 power-on hours of a drive or more than 20 battery cycles contradict "new" and are listed as a finding.

## What the seller said

The user can enter the processor, memory, SSD size and graphics card that the seller named. `claims.rs` compares them
with the hardware and answers "matches", "different" or "not known":

- Names are compared by brand, series, generation and model number, so "i5 11th gen" matches an i5-1135G7. Only a
  contradiction counts as different; a name that cannot be interpreted is "not known".
- An SSD may show up to 10% less than advertised, because makers and programs count sizes differently.

A difference is listed as a warning and therefore prevents the verdict "No concerns found". It does not change the
score, which describes the condition of the computer and not the honesty of an offer.

## Plain words

Every finding has a fixed meaning, an advice and, where useful, a question for the seller (`explain.rs`). Each area
also gets one sentence and the worst status of its findings. An area without evidence is shown as "Not known", never
as good.

## Compatibility data

`src-tauri/core/data/platforms.json` lists processor sockets with the manufacturer page and the date on which it was
checked. A socket that is not listed gives the answer "not known".
