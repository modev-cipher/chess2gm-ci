# Chess2GM UX refinement

Review date: 19 November 2026. Baseline checkout: `f113947`. These studies use the existing Still Board shell, tokens and chess pieces. The histories and assessment outcomes are illustrative fixtures. Progress serves local copies of the previous study’s Hanken Grotesk and DM Mono faces under the included SIL Open Font License notices.

| Deliverable | Open |
| --- | --- |
| Product UX audit and reference research | [UX audit](UX_AUDIT.md) |
| Approved requirements, design states and release gaps | [Traceability matrix](ALIGNMENT.md) |
| Progress information architecture and measurement rules | [Progress proposal](PROGRESS_PROPOSAL.md) |
| Interactive desktop and mobile Progress | [Progress study](http://127.0.0.1:5199/studies/progress-alignment/) |
| Targeted feedback handoff | [Blind self-check study](http://127.0.0.1:5199/studies/progress-alignment/self-check.html) |
| Checks, observed shortcomings and remaining testing | [Validation report](VALIDATION.md) |
| Implementation sequence and dependencies | [Roadmap](ROADMAP.md) |

Run from the repository root.

```sh
python3 prototype/scripts/serve.py 5199
```

Use **Sample history** on Progress to explore all seven histories. Game source applies to rated games. The benchmark and training mode applies to those two sections. Try **Game evidence**, **Review evidence**, **See next practice**, and **View review queue**. The action previews explain the handoff and link to the existing Today or calibration studies where applicable. The interrupted history includes an import retry.

On the blind self-check page, confirm one line or switch to the other. Use the walkthrough links to start with a different line, simulate a failed check, or try Strict OTB. Reload the page during a stage to resume that scripted run. The board is stationary and the walkthrough uses previously captured lines. Full spatial input and sparring remain in the earlier [session study](../../session.html).

The app implementation, learning contracts and prior prototype entry points are outside this design study.
