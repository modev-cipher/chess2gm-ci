# UX validation

Baseline checkout `f113947`. Review date 19 November 2026. The evidence below covers the isolated studies and selected comparisons with the earlier prototype.

## Acceptance criteria and results

| Check | Acceptance criterion | Observed result and method |
| --- | --- | --- |
| A1 · First glance | Default desktop overview presents real games, benchmark tests and training in that order. At 1440×900, see rating change, the benchmark verdict and both training counts without scrolling. On mobile, reach each section or next step with an on-page link. | **Passed structural and visual checks.** Browser asserts heading order and the default training count position. Visual review of desktop and mobile captures. First-time learner interpretation remains a user-test question. |
| A2 · Statistical interpretation | Every visible comparison has a measure, source context, period, sample and range. Numeric delta appears only with an eligible fixture verdict, in rating points, percentage points or score units as applicable. No rate for thin samples. | **Passed sample checks.** Fixture arithmetic, ranges and cohorts reconcile. The seven scripted histories cover positive change, no reliable change, decline, zero history, sparse inputs, mismatched conditions and interruptions. No calculation or calibration of a reliability criterion was exercised. |
| A3 · Practice integrity | Source and mode controls affect the intended cohorts. Decision and justification have separate denominators. Pending and abandoned states, blind and later repair, and review kinds are explicit. A fluctuating practice cohort produces descriptive counts. | **Passed scripted checks and expert review.** Mode changes preserve the rated-game card. Game source changes leave training disclosures open. Training counts and repair categories reconcile. Recovery of a sample import preserves training data. No API projection, immutable evidence or publication guarantee is inferred. |
| A4 · Discoverability and completion | Keyboard can reach the overview and disclosures. One next-practice entry and one queue entry open readable dialogs. Escape returns to the originating control. A new learner can find calibration or Games. | **Passed scoped interaction checks.** Skip link focuses the main region. Native selects, disclosure, anchor, retry and dialog focus behavior exercised. Benchmark, history and practice actions are walkthroughs. |
| A5 · Responsive comfort | Zero horizontal overflow with details open at 320, 390, 834, 1440 and 1920 CSS px. At 320 px each state remains scrollable with 200% root text. Selected controls have at least 44 CSS px height. Selected essential text pairs reach 4.5:1. Reduced-motion rendering retains full information. | **Passed Chromium checks.** Tested both themes, all seven histories, large text, selected contrast and controls. Visual review used desktop dark and mobile light captures. A separate existing palette check passed. These checks do not certify WCAG conformance, physical device ergonomics or eye comfort. |
| A6 · Disclosure and replay | After an initial deep commit, sound and flawed examples show the same neutral actions. Confirmation adds no attempt. A revision preserves Attempt 1. Reload restores the scripted stage. An operational failure is recoverable without incrementing attempts. | **Passed as a UI simulation.** Browser exercised sound, flawed, flawed-to-sound, sound-to-flawed, Strict and interrupted paths, including an independent repair after the flaw notice. The fixed start board was unchanged in the walkthrough. The flaw notice and pinpoint do not display the receipt. Source access, endpoint behavior, timing side channels and durable idempotency require application-level acceptance. |
| A7 · Local interaction quality | No page exceptions on checked responsive views. On a local browser, sample data appears in under 1 s and history selection completes synchronous DOM work in under 100 ms for the checked fixture. | **Passed local smoke check.** Five fresh desktop and mobile contexts took 35–62 ms to the load event (median 42 ms) and 0.9–1.5 ms of synchronous history-switch work. The check excludes paint, device variation and network latency. In the sampled initial loads, the browser made only loopback requests. |

## Earlier-prototype evidence

Opened the earlier Progress, Today, onboarding, Drills, Games, Settings, Summary and workbench in Chromium at 1440×900, 390×844 and 320×650. No route emitted a page exception during opening. The old shell overflowed at 320 px on six routes, by 19–27 px. On Saavedra, tapped `c6–c7`, confirmed the incomplete analysis and saw the flaw notice in both Standard and Strict. Standard showed the single-candidate reminder. Strict went to confirmation without that reminder. In a separate Standard run, entered the existing verified Saavedra line with a White-winning declaration and observed immediate receipt on the first submission. These are browser observations of the old study.

The wider audit includes source inspection of the earlier exercise, settings, game and summary handoffs. Source observations are identified separately. The earlier reviews provide additional historical interaction evidence. [UX audit](UX_AUDIT.md) · [Earlier UX validation](../../UX_VALIDATION.md)

## Iteration and review

1. The initially rendered desktop Training section began at about y=947 at 1440×900. Reduced vertical spacing and embedded filter scope in its label. The first-attempt counts are now visible in the same viewport.
2. A first 200% text probe produced 67 px of horizontal overflow inside the Justification cell. Constrained the internal grid track and allowed labels to wrap. The repeated test passed across all seven histories in both themes.
3. Game-source changes now leave open training evidence alone. The guided-mode review queue remains reachable when there is insufficient evidence for a recurring recommendation. Added a mobile jump target for the next step.
4. Paired rating marks share one scale per comparison. Text supplies exact values and ranges. The study uses a chalk-blue focus outline in both themes.
5. In response to owner feedback, removed the explanatory page intro, put the current rating and an aligned interval plot on the first surface, restored the original typography, and moved metric caveats behind the disclosures. Both summary cards remain in the desktop first viewport. The existing keyboard, evidence and responsive checks were rerun.

Expert inspection was a self-review against the approved decisions and linked references. Automated evidence is fixture-based. Pending validation includes independent review, real-user sessions, assistive technology, Safari/Firefox, native WebViews and sustained calculation on physical devices. The studies do not measure learning effects or UX preference.

## Next acceptance session

Use desktop and phone with serious improvers who have different history sizes. Ask each participant to state the source, area, magnitude and baseline after a 10-second exposure. Ask them whether a lower training count in a harder mix proves decline, distinguish same-position retention from unfamiliar transfer, and name their next action and its evidence. Then ask them to complete a blind confirmation or revision and explain which attempt was retained. For a formative round, record each participant’s answers, time to locate key evidence, wrong interpretations and missed actions. Treat any transfer/strength mix-up or early verdict inference as a defect to retest. For sustained comfort, observe an ordinary workbench session with the learner’s preferred theme and input method. Collect qualitative fatigue and interruptions without inferring a cognitive effect.

## Reproduce the automated checks

With the local prototype server running at port 5199 and installed root dependencies, use Node 24.22.0 and Playwright 1.64.1. The observed browser was Chromium 156.0.8078.4.

```sh
node prototype/studies/progress-alignment/verify.mjs
node prototype/scripts/validate-fixtures.mjs
node prototype/scripts/contrast.mjs
```

Set `CHESS2GM_STUDY_SCREENSHOTS` to a local directory to save browser captures. Set `CHESS2GM_STUDY_URL` when using another local origin. Production, database and native suites are separate from this design study.
