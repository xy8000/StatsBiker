# Market analysis — indoor cycling software, December 2026

**Status:** draft for review · **Scope:** products a self-hosted, graph-first home-trainer
application would compete with or depend on · **Prices checked:** 4 December 2026

This document exists to justify the requirements in
[`requirements.md`](requirements.md). It is deliberately about fitness for *this*
product's priorities — ride graphs, device robustness, synchronisation and
self-hosting — not about which app has the nicest scenery. A product can be
excellent and still be the wrong model for StatsBiker.

## Method and limits

- Prices are public list prices for one rider, in USD unless stated, checked on
  the vendor's own page on 4 December 2026. Promotions, regional pricing and
  app-store pricing are ignored.
- "What it is good at" is taken from the vendor's own documentation or from
  features that are directly observable. "Where it fails us" means a structural
  mismatch with the four priorities above — not a claim that the product is bad.
- Where a fact could not be confirmed on a primary source it is marked
  **unverified** and kept out of any requirement.
- Competitor device-connection reliability is not rated. None of these products
  publishes connection-loss statistics, so any ranking would be invented. This
  is itself a finding (see §6).

## Summary

| Product | Group | Price (4 Dec 2026) | Real strength | Structural mismatch |
|---|---|---|---|---|
| Zwift | Virtual world | $19.99/mo · $199.99/yr | Largest riding/racing ecosystem | World-first, closed, cloud account required |
| Rouvy | Virtual world | $19.99/mo · $179.99/yr; free 20 km/mo | Real-road video routes | Route-video product, cloud-only |
| MyWhoosh | Virtual world | Free core; paid plans AED 2.99–29.99/mo | Free-to-play world and esports | World-first, monetisation in flux |
| TrainingPeaks Virtual | Virtual world | Included in TP Premium ($134.99/yr) | Credible physics and racing | Racing/world product inside a closed suite |
| TrainerRoad | Structured training | $21.99/mo · $209.99/yr | Adaptive plans, AI FTP, huge library | Closed ecosystem; workout-centric, not data-centric |
| Wahoo SYSTM | Structured training | Pro $17.99/mo · $179.99/yr | Video workouts and structured plans | Content subscription; no analysis workspace |
| TrainerDay | Structured training | Free 4 rides/mo; Pro $4.99/mo or $3.33/mo annual | Cheap, simple ERG workouts | Thin analysis; no self-hosting |
| Intervals.icu | Analysis | Free; Supporter $4/mo | Deep analysis, calendar, open API | No live device connection or trainer control |
| GoldenCheetah | Analysis / OSS | Free (GPL) | Deepest desktop analysis; ANT+ FE-C train view | Desktop-local, dated UX, no server |
| Strava | Analysis / social | €10.99/mo · €74.99/yr | Network, segments, ubiquity | Social-first, shallow analysis, closed |
| WKO5 | Analysis | $169 one-time | Power modelling (CP, W′, PMC) | Analysis only; no capture, no sync automation |
| Auuki | OSS / self-hosted | Free (AGPL-3.0) | Browser FTMS/FE-C trainer control | Browser storage, no server, no iOS |
| icTrainer | OSS-adjacent / cheap | ~€2.49/mo ($29.99/yr) | Offline desktop training, broad sync | Closed source; no self-hosted server |

---

## 1. Virtual worlds

### Zwift

**What it is:** a multiplayer virtual world with group rides, races, structured
workouts and a companion app. It is the reference point for the category.

**What it is good at:** the largest social and racing ecosystem, which is a
genuine network effect; broad smart-trainer support over BLE and ANT+; a very
large workout and event library. The new Zwift Plus tier (launched 29 October
2026) adds adaptive coaching and video routes [S2].

**What it costs:** $19.99/month or $199.99/year [S1]. Zwift Plus pricing is not
shown on the public pricing FAQ at the time of writing; secondary reporting puts
it at $299.99/year — **unverified**, so it is not used anywhere in the
requirements [S2][S3].

**Where it fails the operator's priorities:**

- *Graphs:* the graph is a means to an in-world end. Post-ride analysis is
  summary-level; custom multi-ride analysis means exporting the activity to
  another tool.
- *Device robustness:* pairing and reconnection live inside a closed client.
  There is no user-facing connection log, no gap provenance, and no way to audit
  what happened when a sensor dropped.
- *Sync:* rides leave through partner integrations or FIT export; there is no
  public, documented API for a self-hosted system to pull from.
- *Self-hosting:* not offered. The product requires a Zwift account and
  connectivity to Zwift's service.
- *Fit:* the world *is* the product. Building toward it would be the exact drift
  this project forbids.

### Rouvy

**What it is:** augmented-reality video of real roads, with races and structured
workouts.

**What it is good at:** real-route video and a lighter-weight alternative to a
full 3D world; a genuine free tier of 20 km per month after the 7-day trial
[S4][S5]. Single plan is $19.99/month or $179.99/year; Duo and Group plans exist
[S4].

**Where it fails:** the product is route video. Its value proposition depends on
a licensed route library, which StatsBiker explicitly does not want. Cloud
account, closed client, no self-hosting, and analysis is secondary to the ride
experience.

### MyWhoosh

**What it is:** a free-to-play virtual world with workouts, events and esports
(including UCI Cycling Esports World Championships involvement) [S6].

**What it is good at:** zero-cost access to a full virtual world; broad platform
support; an events calendar that would be expensive to replicate.

**What it costs:** the core experience is marketed as free, but the current terms
(listed as updated 12 November 2026) define paid monthly plans: Basic AED 2.99,
Basic Plus AED 10.99, Coach AED 29.99 [S7]. Which features each plan gates is not
clearly documented in public — **unverified**. "Free" is therefore a moving
target, not a stable property.

**Where it fails:** world-first, Abu Dhabi-based, closed, no self-hosting, no data
export path aimed at self-hosted analysis, and no device diagnostics.

### TrainingPeaks Virtual (formerly indieVelo)

**What it is:** the racing-oriented virtual platform acquired by TrainingPeaks
in October 2024 and renamed TrainingPeaks Virtual [S8].

**What it is good at:** credible physics and racing dynamics; included with
TrainingPeaks Premium, which is $19.95/month or $134.99/year [S9].

**Where it fails:** it is a racing/world product inside a closed training suite.
The acquisition-era free access was time-limited; whether a standalone free tier
still exists in December 2026 is **unverified** [S8][S10]. No self-hosting, no
open device layer, no graph-first analysis.

---

## 2. Structured training

### TrainerRoad

**What it is:** adaptive structured training — plans, workout library, AI FTP
detection and daily workout recommendations; it can also push its workouts into
Zwift [S11].

**What it is good at:** the strongest "tell me what to do today" engine in the
market, backed by a very large ride dataset and a mature workout library.

**What it costs:** $21.99/month or $209.99/year, with a 30-day money-back
guarantee [S11].

**Where it fails:**

- *Graphs:* the graph is organised around the prescribed workout and compliance,
  not around free exploration of the athlete's full time series.
- *Device robustness:* closed client, no diagnostic surface; the athlete cannot
  see why a trainer command failed.
- *Sync:* one-way into the TrainerRoad ecosystem; export exists but the product's
  value is inside its own calendar.
- *Self-hosting:* none.

### Wahoo SYSTM

**What it is:** structured plans and video-guided workouts (sufferfest-style),
now sold inside Wahoo's three-tier subscription: Base (free), Core ($4.99/month)
and Pro ($17.99/month or $179.99/year), where Pro includes SYSTM [S12].

**What it is good at:** high-production video workouts, strength/yoga/mobility
content, and tight integration with Wahoo hardware.

**Where it fails:** it is a content subscription. There is no analysis
workspace, no self-hosting, no open sync model, and device handling is whatever
the Wahoo app does. The tier restructuring in 2026 also shows how quickly
"what you bought" can change underneath a user.

### TrainerDay

**What it is:** a low-cost workout app with a large library and simple ERG
execution; free tier allows four rides per month, Pro is $4.99/month or
$3.33/month billed annually [S13].

**What it is good at:** price and simplicity. It is the closest thing to "just
ride the workout" in the paid market.

**Where it fails:** thin analysis, no self-hosting, no device diagnostics, and a
feature surface that stops at the workout. It is a useful benchmark for how
little UI a workout screen actually needs.

---

## 3. Analysis and replay

### Intervals.icu

**What it is:** a web-based training analysis and calendar platform with a
documented REST API. Core use is free; the optional Supporter tier is $4/month
[S14].

**What it is good at:** power/HR analysis, interval detection, fitness trends,
planning, and — importantly — a real API. Its upload endpoint accepts FIT, TCX,
GPX or zipped variants, de-duplicates by a hash of the file, and accepts an
`external_id` for the source system [S15]. It is the most plausible first sync
target for StatsBiker, not a competitor to replace.

**Where it fails the operator's priorities:** it has no live device connection
and no trainer control. It is a cloud service (self-hosting is not offered), its
data model is its own, and its graphs are web pages rather than a local,
queryable store. Depending on it as the *system of record* would recreate the
lock-in this project is trying to avoid.

### GoldenCheetah

**What it is:** a GPL desktop application for ride analysis, with a Train View
that can control ANT+ FE-C trainers, embedded Python and R, and a very broad
import format list. Current release is 3.8 (20 September 2026); 3.9 development
builds are published [S16].

**What it is good at:** depth. Critical power modelling, stress plots, custom
charts, scripted analysis, and device control without a cloud account.

**Where it fails:** it is desktop-local and single-user, with local files rather
than a server; there is no multi-device support and no sync queue. Its published
live-device support is ANT+ FE-C — BLE FTMS is not listed among its live
features [S16], which matters for phone-only setups. The UI is functional rather
than glanceable, and there is no API for another system to build on.

### Strava

**What it is:** the social network and segment database for endurance sport,
with activity recording and an upload API.

**What it costs:** €10.99/month or €74.99/year in the euro zone [S17].

**Where it fails:** social-first, shallow analysis, closed platform. Its API is
rate-limited per application — 100 requests per 15 minutes and 1,000 per day for
non-upload endpoints, 200 per 15 minutes and 2,000 per day for uploads [S18] —
which makes it a distribution endpoint, never a system of record. No trainer
control.

### WKO5

**What it is:** desktop power-analysis software from TrainingPeaks, a one-time
$169 purchase for Windows and macOS [S19].

**What it is good at:** physiological modelling — CP/W′, PMC, custom charts —
with no subscription.

**Where it fails:** it does not record rides and does not control trainers. It
ingests files and produces analysis. It is a benchmark for analysis depth, not a
model for the product.

---

## 4. Open source and self-hosted

### Auuki

**What it is:** an AGPL-3.0 progressive web app for structured workouts, built on
Web Bluetooth; it supports FTMS, FE-C over BLE and WahooCPS trainers, imports
ZWO workouts, records FIT with RR intervals, and uploads to Strava and
Intervals.icu [S20].

**What it is good at:** it proves the core device path can be open source and
browser-based, with no install and no account. It is the closest existing
product to StatsBiker's device layer.

**Where it fails:**

- *Persistence:* rides live in browser storage; there is no server, no history
  workspace, no multi-device continuity.
- *Platforms:* Web Bluetooth is unavailable on Safari and iOS; Auuki's own
  support table marks iOS as not supported [S20]. That is a hard limit for an
  app target.
- *Graphs:* workout execution only; no cross-ride analysis workspace.
- *Protocols:* BLE only; no ANT+ dongle path.
- *Self-hosting:* "local" is a browser profile, not an operator-owned server.

### icTrainer

**What it is:** a low-cost, offline-first desktop trainer application with
workout execution, video routes and broad sync (TrainingPeaks, Final Surge,
Garmin Connect, Intervals.icu, Strava and others). Annual licence is $29.99,
marketed as about €2.49/month [S21].

**What it is good at:** price, offline operation, and a surprisingly broad sync
list for a small product.

**Where it fails:** closed source, no self-hosted server, no API, and its
positioning includes real-route video — the opposite of the graph-first scope.
Device behaviour is opaque, so robustness cannot be audited or extended.

### GoldenCheetah (open-source summary)

Covered in §3. It is the only mature open-source analysis tool with trainer
control, and its architecture — desktop, local files, no service — is precisely
what a self-hosted server of record has to improve on.

---

## 5. Cross-cutting observations

1. **Device robustness is nobody's headline.** Every product claims "works with
   your trainer"; none publishes reconnect times, dropout handling or a
   connection-quality record. Robustness is hidden inside closed clients and
   discovered only when it fails. This is the clearest opening.
2. **Sync is mostly one-way.** Products are happy to receive your ride; few model
   the harder cases — duplicate uploads after a retry, a ride edited on the
   remote side, a remote deletion, a queue that survives a crash. Intervals.icu's
   file-hash de-duplication and `external_id` show what a good target looks like
   [S15]; the client side is still the hard part.
3. **Live graphs and analysis graphs are different products.** Trainer apps show
   a workout; analysis tools show history. The same time-series model rarely
   powers both. StatsBiker's premise is that it should.
4. **Self-hosting is effectively absent.** GoldenCheetah is local-desktop; Auuki
   is local-browser; everything else is SaaS. Nobody offers "my server, my data,
   my app and laptop client".
5. **Prices are stable at roughly $15–22/month** for the full-featured products,
   with free tiers that are either limited (Rouvy, 20 km/month) or in flux
   (MyWhoosh, TrainingPeaks Virtual). A self-hosted product does not need to
   undercut this on price; it needs to be better at the four priorities.

---

## 6. The gap

No current product combines all four of:

1. a **self-hosted system of record** that the operator controls;
2. **device connectivity treated as a first-class, observable subsystem** —
   explicit state machine, reconnect policy, gap provenance, calibration record,
   multiple protocols behind one interface;
3. a **graph-first data model** shared by the live workout view and post-ride
   analysis, so the same ride can be inspected at 1 Hz during the effort and
   across months afterwards;
4. **sync that behaves like a distributed system** — durable queue, idempotent
   uploads, conflict policy, audit trail — rather than a "share" button.

The adjacent products each solve one slice: Auuki the open device path,
Intervals.icu the analysis and API, GoldenCheetah the depth, icTrainer the price
and offline operation. None combines them, and none is designed to be run by the
athlete on their own hardware.

## 7. Three things StatsBiker must not try to win

1. **Virtual worlds, 3D and racing.** Content-heavy, capital-intensive and
   orthogonal to the graph. Competing here would consume the entire roadmap and
   produce a worse Zwift.
2. **Route and video libraries.** Licensing, storage and curation with no
   relationship to the data model. Maps and routes are explicitly out of scope.
3. **Social features, clubs and leaderboards.** Network effects favour the
   incumbents, and social data is the hardest thing to host honestly for a
   single-user system. A ride can be shared by exporting a file; it does not
   need a feed.

---

## Sources

All URLs checked 4 December 2026 unless a publication date is given.

| ID | Source | Used for |
|---|---|---|
| S1 | Zwift, *Pricing FAQ* — https://support.zwift.com/en_us/pricing-faq-HygeG0ybH7 | $19.99/mo, $199.99/yr |
| S2 | Zwift Newsroom, *Zwift launches Zwift Plus*, 29 Oct 2026 — https://news.zwift.com/en-WW/273805-zwift-launches-zwift-plus-subscription-for-zwifters-who-want-more/ | Plus tier launch and contents |
| S3 | Smart Bike Wiki, *Zwift vs MyWhoosh* — https://smartbikewiki.com/guides/zwift-vs-mywhoosh | Secondary claim of $299.99/yr for Plus; **unverified** |
| S4 | Rouvy, *Pricing* — https://www.rouvy.com/pricing | $19.99/mo, $179.99/yr, Duo/Group |
| S5 | Rouvy Support, *Subscription FAQ* — https://support.rouvy.com/hc/en-us/articles/12967187882385-Subscription-FAQ | Free tier limited to 20 km/month |
| S6 | MyWhoosh — https://mywhoosh.com/ | Free-to-play positioning, events |
| S7 | MyWhoosh, *Terms and Conditions*, updated 12 Nov 2026 — https://mywhoosh.com/terms-and-conditions | Paid plan prices in AED |
| S8 | PR Newswire, *TrainingPeaks acquires indieVelo*, 29 Oct 2024 — https://www.prnewswire.com/news-releases/trainingpeaks-acquires-indievelo-launches-trainingpeaks-virtual-302289137.html | Acquisition and rename |
| S9 | TrainingPeaks, *Pricing for athletes* — https://www.trainingpeaks.com/pricing/for-athletes/ | Premium $19.95/mo, $134.99/yr; includes TP Virtual |
| S10 | Slowtwitch, *TrainingPeaks Virtual heads to the real world*, 28 Aug 2025 — https://www.slowtwitch.com/training/trainingpeaks-virtual-heads-to-the-real-world-with-world-routes/ | Free access tied to Premium; standalone status uncertain |
| S11 | TrainerRoad, *Pricing* — https://www.trainerroad.com/pricing | $21.99/mo, $209.99/yr, Zwift integration |
| S12 | Wahoo, *SYSTM* — https://www.wahoofitness.com/systm | Base/Core/Pro tiers, $17.99/mo, $179.99/yr |
| S13 | TrainerDay, *Pricing* — https://trainerday.com/pricing | Free 4 rides/mo; $4.99/mo, $3.33/mo annual |
| S14 | Intervals.icu — https://intervals.icu and https://intervals.icu/pricing | Free core, Supporter $4/mo |
| S15 | Intervals.icu API (OpenAPI v1) — https://intervals.icu/api/v1/docs | Upload endpoint, file-hash de-dupe, `external_id` |
| S16 | GoldenCheetah — https://www.goldencheetah.org/ ; releases via https://github.com/GoldenCheetah/GoldenCheetah/releases | v3.8 (20 Sep 2026), Train View, ANT+ FE-C, formats |
| S17 | Strava, *Pricing* — https://www.strava.com/pricing | €10.99/mo, €74.99/yr |
| S18 | Strava, *Rate Limits* — https://developers.strava.com/docs/rate-limits/ | 100/15 min, 1,000/day; 200/15 min, 2,000/day uploads |
| S19 | TrainingPeaks, *WKO5* — https://www.trainingpeaks.com/wko5/ | $169 one-time, Windows/macOS |
| S20 | Auuki README — https://github.com/dvmarinoff/Auuki and https://auuki.com/ | AGPL-3.0, Web Bluetooth, FTMS/FE-C/WahooCPS, ZWO, FIT, iOS unsupported |
| S21 | icTrainer — https://ictrainer.com/ | $29.99/yr, offline, sync list |
| S22 | Garmin, *Connect Developer Program overview* — https://developer.garmin.com/gc-developer-program/overview/ | Personal tier (free, pull-only, activity JSON/FIT); Starter/Enterprise |
| S23 | DC Rainmaker, *Garmin revamps and opens up Connect developer API*, Oct 2026 — https://www.dcrainmaker.com/2026/10/garmin-connect-api-revamps-connect-developer.html | Three-tier programme, Personal keys, FIT caveats |
| S24 | Bluetooth SIG, *Fitness Machine Service 1.0.1* (public copy) — https://gamifits.fitmonster.club/webres/SDK/FTMS_v101.pdf | Service/characteristic UUIDs, control opcodes, optional spin-down |
