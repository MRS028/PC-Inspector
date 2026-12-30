# Benchmark methodology

Suite version **1**. The version changes whenever a workload changes. PC Inspect compares two results only when the
suite version, the settings and the processor name are the same. The numbers are not related to those of other
benchmark programs.

| Test | Work | Result |
|---|---|---|
| Processor, one thread | repeated fixed units of FNV-1a hashing (8 KiB), sorting (1,024 numbers) and 24×24 matrix multiplication, all in the first-level cache | units per second |
| Processor, all threads | the same units on every logical processor, or on the number entered | units per second |
| Speed held | tests of 10 seconds or more: rate of the second half divided by the first half | percent; a drop points to heat or power limits |
| Memory read, write, copy | linear access to half of the memory limit on up to 8 threads | MB/s (10⁶ bytes); a copy counts once |
| Memory latency | one thread follows a random cycle through all 64-byte lines | nanoseconds per access, including address translation |
| Storage, large files | one write of the whole file, then repeated reads, 1 MiB blocks, queue depth 1 | MB/s |
| Storage, small accesses | 4 KiB at random positions of the file, queue depth 1 | operations per second |

## Storage safety

- The test creates one new file with a random name. An existing file cannot be opened or overwritten.
- The file is opened with `FILE_FLAG_NO_BUFFERING` and `FILE_FLAG_WRITE_THROUGH`, so results show the drive and not
  the Windows cache.
- `FILE_FLAG_DELETE_ON_CLOSE` makes Windows delete the file when it is closed, also after a crash.
- The test refuses to start when less than 2 GiB would stay free.
- Raw disk access is never used.

## Limits

- Queue depth 1 shows everyday use. It is far below the peak values that manufacturers advertise for NVMe drives.
- Background programs, power plans, battery operation and temperature change the results. Differences under 3% are
  shown without colour because they are normal.
- On computers with more than 64 logical processors, Windows places the threads of one program in processor groups;
  the all-thread result can then be too low.
- The temperature shown is the hottest thermal zone of the firmware. It is not necessarily the processor.
- There is no graphics benchmark.
