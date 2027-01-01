# Speed

Budget for a full world on one laptop core, in ticks (weeks) a second. 1,000 is about 19 years a second.

| After stage | Budget |
| --- | --- |
| 1 | 20,000 |
| 2 | 6,000 |
| 3 | 2,000 |
| 6 | 1,500 |
| 8 | 1,000 |

The iPad may be slower, because LinuxRunner translates programs. Compare the iPad only with itself.

## Results

| Date | Stage | Device | Ticks a second |
| --- | --- | --- | --- |
| 2027-01-01 | 1 (reference version) | 2.1 GHz cloud core | 60,000 |
| 2027-01-01 | 1 | iPad (aarch64, LinuxRunner) | 12,572 |
| 2027-01-01 | 2 (S2.2 + speed fixes) | iPad (aarch64, LinuxRunner) | 5,260 |

After the S2.2 speed fixes the stage 2 world runs 5,260 ticks a second on the iPad (was 829 right before the fixes, about 929 with the committed S2.2 code; the stage 1 reference is 12,572). The remaining gap is structural: stage 2 keeps up to 594 active groups doing full weekly arithmetic plus feelings, work switching, migration and merging, where stage 1 had about 350 bands and fewer mechanisms. The device is also thermally throttled under repeated benchmarking (4,500-5,300 measured across runs).
