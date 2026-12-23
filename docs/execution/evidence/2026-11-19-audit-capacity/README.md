# Stockfish objective audit capacity

The capacity mode of the admission script runs the normal submission repository, leased audit supervisor and verified objective evaluator against disposable PostgreSQL 18.6. The six cells combine trees of 10, 40 and 150 legal nodes with 1 and 4 engine processes. Each cell uses the same number of audit workers as engine permits.

Each phase submits four distinct synthetic opening trees simultaneously. The cold phase starts with an empty process pool. The warm phase reuses that pool with different histories, so it still searches fresh positions. The objective cache is cleared between cells. Filesystem caches are left at the host's normal state. No exercise or grading adapter contributes work. A structural-only audit ends partial after its objective units finish.

Queue time begins at the row's database creation and ends at the first observed running state. The observer polls at 30 ms intervals. End-to-end latency spans repository submission through observed audit publication. Engine-reported time is summed from accepted objective unit packets. Work wall time spans plan sealing through audit publication.

Linux process sampling records CPU ticks and RSS for the benchmark process and its Stockfish children. RSS is sampled every 200 ms and can include shared pages in more than one process. PostgreSQL runs in a separate container with a 768 MiB limit. Its CPU and RSS are outside these process measurements. Each p95 represents the highest of four observations in its phase.

The [measurement file](measurement.json) records the exact host, engine identity, options and budgets.

## Observed results

| Legal nodes | Engine processes | Cold end-to-end p95 | Warm end-to-end p95 | Warm queue p95 | Cold peak combined RSS |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 1 | 8.21 s | 7.57 s | 5.77 s | 379 MiB |
| 10 | 4 | 3.39 s | 2.18 s | 0.23 s | 1,470 MiB |
| 40 | 1 | 30.27 s | 28.16 s | 22.04 s | 384 MiB |
| 40 | 4 | 9.51 s | 7.56 s | 0.22 s | 1,473 MiB |
| 150 | 1 | 99.55 s | 99.82 s | 76.62 s | 391 MiB |
| 150 | 4 | 28.99 s | 27.36 s | 0.17 s | 1,480 MiB |

All 48 jobs finished structural evaluation. All 3,200 objective units completed. The four-process, 150-node warm phase used 104.0 CPU seconds across the benchmark and child processes, with a p95 of 25.55 seconds of reported search time per job. The JSON includes per-job values and both phase summaries.

## Search-budget proposal

The four-process, 10-node warm p95 exceeded the provisional 1.5-second mobile small-tree target before network or device work. Test a candidate of 50,000 nodes and 250 ms with the same fixture matrix, then compare objective score agreement, bounds and complete required coverage before selecting a new manifest budget. Production sizing still requires release-build measurements on the deployment host.
