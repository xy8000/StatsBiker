# Cluster-Sync Replikation — offene Fragen (Q58–Q61)

**Status:** **alle vier Fragen beantwortet (2026-12-29)** — Q58 = a (§10.12), Q59 = a (DSN-10 freigegeben), Q60 = retention-based pruning (§10.12), Q61 = a (der konvergierte Upload-Zustand, §10.10); **nichts in dieser Datei ist offen**. Die Antworten gibt der Operator by number in chat (`Q58 = a`, …).
**Antworten:** answer by number in chat — z. B. `Q58 = a, Q59 = a, Q60 = a, Q61 = a`. Die Antwort wird unter der Frage als `Answer (Datum): …` festgehalten; die Empfehlung bleibt als Beleg stehen.
**Companion:** [`cluster-sync-plan.md`](cluster-sync-plan.md) (Spec + Vertrag, Karten 2–4).
**Numbering:** beginnt bei **Q58** — Q57 ist die letzte Nummer im Repo (`docs/planning/android-apk-questions.md`, beantwortet 2026-12-25). Q15–Q23 in `docs/requirements.md` §11 (Session-Rollen, Quorum, Pairing) sind am 2026-12-29 beantwortet und in [`cluster-session-questions.md`](cluster-session-questions.md) festgehalten; sie werden hier **nicht** neu entschieden.
**What this file is not:** a plan, a card list or code; no kanban card is filed by this file. Jede Frage nennt in `Blocks:` was sie blockiert; keine Karte entscheidet eine dieser Fragen selbst.

**Nicht noch einmal gefragt (eine Zeile je Punkt):**

- **Wie eine HLC aussieht und verglichen wird** — im Plan festgelegt (§4.5: Millisekunden, `phys`/`logical`/Geräte-ID, kleinere Geräte-ID gewinnt bei Gleichstand, Uhr läuft nie rückwärts). Keine Frage.
- **Ob ein neuer Tauri-Command nötig ist** — nein: Status über `cluster_state`, Abgleich automatisch nach `Accepted` (Plan §4.6).
- **Migrationsnummer** — `0036` ist frei (`main` endet bei 0035, keine offenen PRs am 2026-12-27); keine Frage.
- **Ob das Backup Replikations-Metadaten trägt** — entschieden im Plan (§4.7: ja, `format_version` 3; Cursor/Trust/Replaced nicht). Keine Frage.
- **Ob `automerge`/`loro`/`yrs` Version und Lizenz haben** — geprüft (§13.2, 2026-12-04: MIT) und im Plan begründet verworfen; die Lesart selbst ist Q58.
- **Wer mit Intervals.icu spricht und wo der Schlüssel bleibt** — entschieden im Plan (§10.2–§10.7): nur das Gerät mit dem Link-Record lädt hoch; der Schlüssel ist nie Teil eines Records, kein Gegenstand einer Frage.
- **Welches History-Wort eine per Cluster angekommene Fahrt trägt** — Q61, beantwortet 2026-12-29 (ein clusterweiter Upload-Zustand; `local only`, wo kein Ziel die Fahrt hält).

---

### Q58. Trifft die CRDT-/State-Sync-Klausel (§13.2, PLT-20) die Speicher-Replikation (CLU-20…CLU-22) oder nur den Session-State (CLU-08/CLU-09)?

**Status: answered.**

**Answer (2026-12-29, later answer):** **(a)** — store replication stays the CLU-21 delta exchange with
HLC/LWW; no CRDT library for the store (`loro` stays session-only, Q62 = a). The operator confirmed the
plan's reading after the first pass; nothing in Karte 2 changes.

PLT-20 verlangt „replicated session state from a maintained CRDT/state-synchronisation library"; §13.2 ist mit „Local state synchronisation (CLU-08, CLU-09, §8.7.4)" überschrieben; die Bibliotheksklausel steht im Text von **CLU-08**. CLU-21 beschreibt die Speicher-Replikation dagegen selbst (append-only, LWW auf hybrid logischer Uhr, deterministischer Geräte-ID-Tie-Break, Tombstones) und nennt keine Bibliothek. Der §13.2-Einleitungssatz nennt als Beispiele aber genau „settings, athlete values, the adjusted plan" — daher die Rückfrage.

**Optionen**

- **(a) Klausel = Session-State only (die Lesart des Plans).** Die Speicher-Replikation ist der in CLU-21 vorgegebene Delta-Austausch mit HLC-LWW, append-only Fahrten und Tombstones in `sb-cluster::replication`; kein CRDT-Crate, keine zweite Ablage neben SQLite, Backup bleibt bei einem Formatwechsel (3) statt eines Doc-Stores. Karte 2 bleibt wie geschrieben.
- **(b) Klausel = auch Speicher-Replikation → `loro`.** `loro = "=1.20.0"` (MIT, 2026-12-04, §13.2) als gepinnte Dependency, ein CRDT-Dokument je Gerät als Replikationsschicht neben/über SQLite. Kosten: CLU-21's wörtliche Semantik (LWW + HLC + Tie-Break + benannter Ersatz) muss aus Loro-Uhren abgebildet werden (DSN-10 zeigt `HLC 10:42:07.318, tie-break 8f3c`), ein Doc-Store mit eigener Persistenz kommt dazu, das Backup-Format wächst erneut; Karte 2 wird neu geschrieben und deutlich größer. Alternative Pins derselben Klasse: `automerge = "=0.12.0"` (MIT), `yrs = "=0.28.2"` (MIT).
- **(c) Karte 2 pausiert bis zur §13-Klärung.** Der Plan bleibt als Spec stehen; keine Replikation, bis §13 um eine Zeile „store replication" ergänzt ist (Requirement-Änderung durch den Operator, nicht durch eine Karte).

**Trade-offs.** (a) liefert genau, was CLU-21 wörtlich verlangt, mit den vorhandenen Abhängigkeiten und ohne zweiten Speicher; das Risiko ist, dass der §13.2-Beispielsatz als „auch Settings sind ein CRDT-Problem" gelesen wird. (b) erfüllt die strengste Lesart, kostet aber einen zweiten Speicher, eine Semantik-Abweichung zur HLC-Zeile in DSN-10 und einen Umbau des Backups. (c) ist ehrlich, blockiert aber das erste Feature, das Daten über den Trust-Kanal bringt, ohne Not.

**Empfehlung:** **(a)** — am Wortlaut von PLT-20, der §13.2-Überschrift und CLU-08/CLU-21 entschieden; NFR-60 bleibt grün (kein Raft/CRDT/mDNS geschrieben).

**Blocks:** Karte 2 (Kern) nur bei Antwort (b) oder (c) — bei (a) startet Karte 2 wie geplant; Karte 4 (Release).

---

### Q59. Gibt der Operator DSN-10 jetzt frei, damit die CLU-23-UI (Karte 3) starten kann?

**Status: answered.**

**Answer (2026-12-29):** (a) — the operator approved DSN-10 ("DSN-10 freigeben"). Full approval of the design record as delivered; the recommendation (c) is superseded. Q58, Q60 and Q61 were still open at that point and are all answered 2026-12-29 as well (their entries below and `cluster-sync-plan.md` §10.10).

`docs/penpot/dsn-10-cluster.md` zeichnet die REPLICATION-Tabelle, den `reconverged`-Frame (`reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8`, Zeile `Rides append-only, never merged · deletions are tombstones · HLC 10:42:07.318, tie-break 8f3c`) und den leeren Zustand. DSN-10 steht in §4 der Requirements aber noch auf `New`; „Approval: operator sign-off required before implementation. Status moves New to Specified only after approval." Der geschriebene Record ist da, die Freigabe fehlt.

**Optionen**

- **(a) DSN-10 jetzt freigeben** (Status `New` → `Specified`) — Karte 3 startet nach Karte 2 und zeigt in der Cluster-Route den REPLICATION-Abschnitt mit einer Zeile je gepaartem Peer (Zustandswort `current`/`pending`/`stale`/`blocked`, `<n> pending`, letzte Konvergenz), den `reconverged`-Kopf bei ersetztem Wert und die HLC-Zeile; die Sitzungs-Frames (MEMBERS/QUORUM/LEASES, Read-only, Take-over, Failover, Proposal, Claim conflict) bleiben ungenutzt, weil es keine Session gibt.
- **(b) Freigabe später** — Karte 3 bleibt gated und wird erst nach der Freigabe gestartet; Karte 2 liefert den Kern headless, der Screen bleibt beim MVP-Stand (keine REPLICATION-Zeile, `WHAT TRUST MEANS` noch mit „Rides and settings do not move yet" — dann müsste dieser Satz in Karte 2 angepasst werden, sonst ist er unwahr).
- **(c) Freigabe nur für den REPLICATION-Teil, ausdrücklich ohne die Session-Frames** — wie (a), aber mit dem Vermerk im DSN-Record, dass MEMBERS/QUORUM/LEASES weiter ungezeichnet/ungenehmigt bleiben (CLU-03…CLU-19).

**Trade-offs.** (a) und (c) bringen CLU-23 mit dem Kern zusammen in einem Release und halten die Aussage im Cluster-Screen wahr; (c) macht die Teilfreigabe explizit, was zu CLU-03…CLU-19 als eigenem Schnitt passt. (b) ist der kleinste Schritt, lässt aber einen Screen zurück, dessen Text „Rides and settings do not move yet" nach Karte 2 nicht mehr stimmt, und verschiebt CLU-23 auf unbestimmt.

**Empfehlung:** **(c)** — Freigabe des REPLICATION-Teils jetzt, Session-Frames ausdrücklich weiter offen.

**Blocks:** Karte 3 (UI Replikationsstatus, CLU-23) und damit Karte 4 (Release); bei (b) nur Karte 3.

---

### Q60. Dürfen Tombstones später aufgeräumt werden, oder bleiben sie für immer?

**Status: answered.**

**Answer (2026-12-29):** **retention-based pruning** — cluster tombstones follow
`settings.retention_policy`: `keepForever` never prunes; `months12` and `months6` prune tombstones older
than the window. `settings.retention_policy` therefore replicates as an ordinary LWW setting (CLU-20),
so every paired device prunes on the same window. Consequence, accepted and recorded: a peer offline
beyond the window could reintroduce an older deleted ride (its copy is still there and the tombstone is
gone); the `keepForever` default keeps the strict guarantee that a deleted ride never returns. The GC
is part of the replication engine (a periodic pass over `cluster_replication_tombstones`), not a later
card; §6 Punkt 5 and §7.2 of the plan are amended accordingly (`cluster-sync-plan.md` §10.12).

CLU-21 verlangt, dass eine gelöschte Fahrt nicht zurückkehrt. Die Tombstone-Tafel (`cluster_replication_tombstones`, eine Zeile je gelöschtem Datensatz, ~100 Byte) wächst monoton; ein GC birgt das Risiko, dass ein lange abwesender Peer die Fahrt danach wieder „mitbringt".

**Optionen**

- **(a) Kein GC in diesem Schnitt** — Tombstones bleiben dauerhaft; klein, sicher, wächst langsam (10 000 Löschungen ≈ 1 MB).
- **(b) GC nach bestätigten Cursorn + Horizont** — eine Tombstone-Zeile darf fallen, wenn **alle** gepaarten Peers sie bestätigt haben (`peer_acked_local_seq`) **und** eine Frist (z. B. 90 Tage) verstrichen ist; ein danach zurückkehrender, längst entpaarter Peer könnte die Fahrt wieder mitbringen (akzeptiertes Restrisiko, weil er seither keinen Trust mehr hatte).
- **(c) GC nur für Settings-Tombstones, Fahrten-Tombstones nie** — Einstellungen werden kaum gelöscht, Fahrten schon; spart wenig und teilt die Regel in zwei.

**Trade-offs.** (a) ist die konservativste Wahl und kostet nur Speicher; (b) hält die Tafel klein, braucht aber eine GC-Karte, eine Frist und eine Regel für Peers, die nie bestätigen; (c) bringt eine Sonderregel ohne nennenswerten Gewinn.

**Empfehlung:** **(a)** für diesen Schnitt; (b) als spätere eigene Karte, wenn die Tafel in der Praxis auffällt.

**Blocks:** nichts in Karte 2–4 (der Plan schreibt (a)); eine spätere GC-Karte.

---

### Q61. Welches Sync-Wort trägt in der History eine Fahrt, die per Cluster angekommen ist und hier nie hochgeladen wird?

**Status: answered.**

**Answer (2026-12-29):** the operator's decisions of 2026-12-29 on the Intervals.icu link in the cluster (`cluster-sync-plan.md` §10) settle Q61 as a **converged upload state**: the per-ride upload state and the remote ID replicate across the paired devices and the history reads **one cluster-wide state** — the same word and the same remote ID on every paired device. A ride no destination holds reads `local only`; where a link record exists with `ride upload` on and the upload has not happened yet, the ride reads `pending`, also on a device that does not hold the key (only the key holder uploads). No new word is added to the PLT-05 vocabulary. Q58 (= a) and Q60 are answered 2026-12-29 as well (their entries above).

PLT-05 sagt: „a ride never needs a connection … the history states `local only` for a ride no peer holds, the cluster screens state `pending` for changes that have not converged". Heute trägt eine Fahrt mit leerem Upload-Zustand in der History das Wort `local only` (`ui/src/copy/strings.ts`: `local only`, `pending`, `synced`, `not synced`). Nach diesem Schnitt hält ein Peer die Fahrt — streng genommen ist `local only` dann nicht mehr wahr, und ein Upload-Zustand entsteht auf dem Empfänger nicht (die `sync_*`-Tabellen bleiben geräte-lokal, der Upload ist Sache des aufnehmenden Geräts).

**Optionen**

- **(a) History-Wortwelt bleibt in diesem Schnitt unberührt** — eine Fahrt ohne Upload-Zustand liest weiter `local only` (ihr eigener Zustand ist leer); die Peer-Aussage lebt im Cluster-Screen (`pending`/`current`). Der Satz in PLT-05 wird nicht auf der Zeile nachgebildet; Abweichung im Plan vermerkt (§6 Punkt 10).
- **(b) `local only` nur solange kein Peer die Fahrt hält** — braucht ein Feld „von einem Peer gehalten" im Ride-/History-DTO (Karte 2) und ein Wort für „vom Peer, nicht hochgeladen" (Karte 3), also DTO + Fixtures + History-Zeile.
- **(c) Neues Wort `from peer`** in der History — wäre eine Änderung der PLT-05-Wortwelt und damit eine Requirement-Änderung; nicht in diesem Schnitt.

**Trade-offs.** (a) hält den Schnitt klein und den Intervals.icu-Sync unangetastet; die History sagt für eine empfangene Fahrt dasselbe wie für eine hier aufgenommene ohne Ziel. (b) ist genauer, zieht aber eine DTO- und History-Änderung in den headless-Schnitt. (c) ist die klarste Aussage, verlangt aber eine Requirement-Änderung durch den Operator.

**Empfehlung:** **(a)** in diesem Schnitt; (b) als Teil der CLU-23-UI-Karte (Karte 3) entscheiden, wenn der Screen ohnehin die Peer-Zeile bekommt.

**Blocks:** keine Karte in diesem Schnitt; die History-Zeile der UI-Karte 3, falls dort (b) gewählt wird.
