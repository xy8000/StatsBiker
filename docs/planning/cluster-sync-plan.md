# Cluster-Sync Replikation — Daten zwischen gepaarten Geräten (CLU-20 · CLU-21 · CLU-22 · CLU-23, PLT-06)

**Status:** Plan v1, 2026-12-27 — Quelle für die Karten 2–4 (Kern headless, UI Replikationsstatus, Release). **Nachtrag 2 (2026-12-29, §10.12):** die restlichen Operator-Entscheidungen vom 2026-12-29 — Q58 = a, Q60 = retention-based pruning, **keine Ersetzungsmeldung** (`lastReplaced`, `cluster_replication_replaced` und der Ersetzungssatz im `reconverged`-Kopf entfallen; Aufräumen ist eine eigene Implementierungskarte), `settings.retention_policy` repliziert. DSN-10 ist seit 2026-12-29 freigegeben (Q59 = a, Operator-Direktive „DSN-10 freigeben“) — die DSN-10-Sperre für Karte 3 ist gefallen.
**Abhängigkeiten:** `main` at `1f86d26` (Cluster-Sync-MVP / **v0.1.22** ist draußen; letzte Migration `0035_cluster_devices.sql`; `gh pr list --state open` am 2026-12-27: **keine offenen PRs**, `0036` ist frei).
**Designquelle:** `docs/penpot/dsn-10-cluster.md` (REPLICATION-Tabelle, `reconverged`-Frame mit der Zeile `Rides append-only, never merged · deletions are tombstones · HLC 10:42:07.318, tie-break 8f3c`, `proposal`-/`claim conflict`-Frames) und `docs/penpot/dsn-13-pairing.md` — geschriebene, read-only Quelle (Penpot ist seit 2026-12-20 aus). **DSN-10 ist seit 2026-12-29 freigegeben** (Q59 = a, Operator-Direktive „DSN-10 freigeben“; §4 DSN-10 Status `New` → `Specified`) — der UI-Teil (Karte 3) ist damit frei; die Session-Frames bleiben bis CLU-03…CLU-19 ungebaut.
**Offene Fragen:** [`cluster-sync-questions.md`](cluster-sync-questions.md) — Nummerierung nach Q57; **alle vier Fragen sind beantwortet** (2026-12-29): Q59 = a (DSN-10), Q58 = a (§10.12), Q60 = retention-based pruning (§10.12), Q61 = a (§10.10).
**Nicht in diesem Plan:** Code, Kanban-Karten, Penpot-Aufrufe, Änderungen an `docs/requirements.md`, `docs/style-guide.md` oder der Roadmap. Wo Plan und Requirement abweichen, gilt das Requirement; die Abweichung steht hier als Plan-Cut (§6) und nicht als Requirement-Änderung.

Operator-Wortlaut 2026-12-27 (verbatim, maßgeblich): „Bitte bereite weitere Karten für den Cluster-Sync vor. Was wären deine Nächste Features?“

---

## 1. Ausgangslage auf `main`

| Bereich | Stand auf `main` (`1f86d26`) | Lücke, die dieser Schnitt schließt |
|---|---|---|
| `crates/sb-cluster` | Identität (`identity.rs`: 128-bit-Geräte-ID, Kurz-ID, Zertifikat + Schlüssel im OS-Keystore), Discovery (`mdns-sd` Desktop / Android-NSD), TCP+mutual TLS (`rustls` 0.23, `rcgen`), SPAKE2-Pairing, Trust-Handshake, Keepalive alle 1 s, Auto-Rejoin alle 2 s (`service.rs`, `trust.rs`, `transport.rs`, `protocol.rs`) | **kein einziges Anwendungsdatum bewegt sich über den Kanal** — der Trust-Kanal trägt `Hello/Accepted/Refuse/PairOffer/PairMsg/PairConfirm/WrongCode/Ping` und sonst nichts (`protocol.rs`, Wire-Protokoll `1`). Kein Replikationsmodul, keine HLC, kein Tombstone, kein Cursor. |
| Frame-Limit | `CLUSTER_MAX_FRAME_BYTES = 4096` (`sb-ports/src/cluster.rs:54`); ein Frame = 2-Byte-Big-Endian-Länge + JSON, `{"frame":"hello",…}` (`protocol.rs::write_frame/read_frame`, `#[serde(tag="frame", rename_all="snake_case")]`) | Fahrten mit 1-Hz-Samples passen nie in einen Frame → Chunking über demselben Kanal |
| Ports / Use-Case | `sb-ports/src/cluster.rs` (5 Traits: Discovery, Trust-Store, Link, Identity, Service), `sb-app/src/cluster.rs` (`cluster_state`, `start/cancel_pairing`, `pair_with_code`, `connect`, `disconnect`, `unpair`, `build_view`) | kein Replikations-Port, kein Replikations-Use-Case, keine Speicher-Metadaten |
| Store | Migration **0035** = `cluster_self`, `cluster_peers` (`sb-adapter-store/src/cluster.rs`); `CURRENT_SCHEMA_VERSION = 35`; Fahrten + Samples insert-only (ADR-0004, `ride_headers`/`ride_samples` Trigger), Löschung über `ride_deletions` (Migration 0018, `reason IN ('athlete','retention')`); Einstellungen = **eine Zeile** `settings` (FTP, `ftp_is_default`, `start_scale_n`, `control_mode`, 3 Audio-Schalter, `max_hr_bpm`/`max_hr_source`, `athlete_name`); `planned_entries (id AUTOINCREMENT, workout_id, planned_on)`; Templates sind **Dateien** `<data-dir>/workouts/<id>.json` (Stem = Template-ID) | keine Replikations-Metadaten (HLC + Geräte-ID je Datensatz), keine Tombstone-Tabelle, kein Peer-Cursor, keine Pending-Menge, keine „ersetzter Wert“-Ablage |
| DTO / Shell / UI | `ClusterStateDto { thisDevice, nearby, paired, refused, pairing, protocolVersion: 1, dataVersion: 35 }`; **7 Commands** (`cluster_state`, `cluster_start_pairing`, `cluster_cancel_pairing`, `cluster_pair_with_code`, `cluster_connect`, `cluster_disconnect`, `cluster_unpair`); Screen `ui/src/screens/Cluster.ts` mit `THIS DEVICE` / `NEARBY` / `PAIRED DEVICES` / `REFUSED` / `WHAT TRUST MEANS`, Fixtures `cluster*.json`, e2e `ui/e2e/cluster.spec.ts` (Sechs-Breiten-Gate) | **keine REPLICATION-Zeile** im Screen (MVP-Cut §4.6 Punkt 2 des MVP-Plans), keine Replikationsfelder im DTO, `WHAT TRUST MEANS` sagt „Rides and settings do not move yet" |
| Backup | `docs/architecture/full-store-export.md`: `format_version` 2, §9.2 exkludiert drei Arten (operationale Zeilen `schema_history`/`setup_state`/Backup-Metadaten, **`cluster_self`/`cluster_peers`**, OS-Keystore) | Replikations-Metadaten sind **keine** geräte-lokale Identität — Entscheidung in §4.7 (Format 3) |
| Architektur-Gates | `scripts/arch-rules.py`: `sb-cluster` = L3, externals `mdns-sd, rcgen, rustls, serde, serde_json, spake2, sha2, hkdf, getrandom`, **`std::net`/`TcpStream` erlaubt** (D-V4-15, neben `sb-adapter-sync` und `sb-testkit`); `sb-ports` bannt `serde`/`tokio`/`std::net`; `sb-app` externals = `{thiserror}`; `sb-adapter-store` externals = `{rusqlite, serde, serde_json}` (kein `sha2`); `check-licences.py` druckt die §13-Kandidaten und pinnt nichts Neues | Karte 2 hält diese Tabellen **unverändert** — kein neues Crate, keine neue Dependency (Begründung §4.2) |

**Kurzform:** Der MVP hat den Trust-Kanal gebaut und die Daten bewusst draußen gelassen. Dieser Schnitt legt die erste Schicht darüber: **jede Gerätekopie vollständig, Abgleich nur zwischen gepaarten Geräten, Fahrten append-only, skalare Werte LWW auf einer hybrid logischen Uhr, Löschungen als Tombstones, kein Konfliktdialog.**

### 1.1 Abgrenzung: Cluster-Replikation ↔ Intervals.icu-Sync (zwei Ziele, zwei Zustandsspalten)

| | **Cluster-Replikation** (dieser Schnitt) | **Intervals.icu-/Strava-/Garmin-Sync** (v0.4, bleibt unberührt) |
|---|---|---|
| Ziel | ein anderes **StatsBiker-Gerät** desselben Athleten | ein **externer Dienst** im Internet |
| Transport | bestehender LAN-Trust-Kanal (`sb-cluster`, TLS + Pin) | HTTPS (`sb-adapter-sync`, `ureq`), Token im OS-Keystore |
| Identität | `ride_id`, Settings-**Spalte**, Template-ID (Dateistem), `(workout_id, planned_on)` | `external_id` (stabil aus der Fahrt), `content_hash` |
| Löschung | `cluster_replication_tombstones` (der Peer löscht seine Kopie) | `ride_deletions` + Trigger aus Migration 0024 (eine gelöschte Fahrt wird nie hochgeladen) |
| Zustandstabellen | `cluster_replication_meta/_tombstones/_cursors/_replaced` (Migration 0036) | `sync_queue`, `ride_sync_state`, `ride_sync_conflicts`, `sync_audit_log`, `sync_credentials`, `sync_athlete_values`, … (Migrationen 0020–0034) |
| Wortwelt | `pending` je Peer im Cluster-Screen (CLU-23) | `local only` / `pending` / `synced` / `not synced` je Fahrt in der History (PLT-05) |
| Berührung | **keine**: die Sync-Tabellen werden weder repliziert noch gelesen noch geschrieben; Replikation ändert kein Upload-Verhalten | unverändert |

Beide Zustandswelten tragen das Wort `pending`, meinen aber Verschiedenes (Peer noch nicht auf Stand vs. Upload noch nicht durch). Die History-Wortwelt bleibt in diesem Schnitt unverändert; die Wortfrage für eine per Cluster angekommene Fahrt steht als **Q61** — beantwortet am 2026-12-29 in §10.10 (der Upload-Zustand konvergiert, die History liest einen clusterweiten Zustand).

---

## 2. Umfang des Schnitts (Replikation, headless zuerst)

**Im Schnitt:**

1. **Vollständige Kopie auf jedem Gerät (PLT-06, CLU-20)** — repliziert werden: **Fahrten + alle Fahrtsätze** (Header, Geräte, Rollen, Interventionen, Samples, Lücken, Connection-Log, Plan/Blöcke, Finalisierung, HR-Zonen-Zeiten, Merges), **Einstellungen/Athletenwerte** (die zehn Spalten der `settings`-Zeile: `ftp_w`, `ftp_is_default`, `start_scale_n`, `control_mode`, `audio_countdown`, `audio_workout_end`, `audio_notice`, `max_hr_bpm`, `max_hr_source`, `athlete_name`), **Templates** (`workouts/<id>.json`), **geplante Workouts** (`planned_entries`).
2. **Abgleich nur zwischen gepaarten Geräten (CLU-22, PLT-08)** über den vorhandenen Trust-Kanal; vor bestandenem Trust (`Accepted`) bewegt sich kein Datensatz; Unpair stoppt die Replikation sofort; die Gegenseite behält ihre Kopie.
3. **Konvergenz bei Rückkehr (CLU-21)**: Fahrten **append-only** (gleiche `ride_id` = dieselbe Fahrt, nie gemergt); skalare Werte **Last-Writer-Wins auf hybrid logischer Uhr (HLC)** mit deterministischem Geräte-ID-Tie-Break; **Löschungen als Tombstones** (eine gelöschte Fahrt kommt nicht zurück, solange der Tombstone existiert; Q60 = retention-based pruning, §10.12); **kein Konfliktdialog**; **keine Ersetzungsmeldung** — ein neuerer Skalar wird still angewendet (§10.12; die ursprüngliche Anforderung, den ersetzten Wert zu benennen und zu persistieren, ist damit überholt).
4. **Pending (PLT-05, CLU-23)**: eine Änderung bleibt `pending`, solange ein gepaarter Peer sie nicht bestätigt hat; eine Fahrt/ein Wert ohne Peer-Kopie ist vollständig, kein Fehlerzustand.
5. **Status im DTO** (`ClusterStateDto` je gepaartem Peer: letzte Konvergenz, Anzahl ausstehender Änderungen, Zustandswort, HLC — **ohne** `lastReplaced`, §10.12) — die **UI** dazu ist Karte 3 und **DSN-10-gated**.

**Explizit nicht in diesem Schnitt:**

- Session-Rollen, Membership, Quorum, Leases, Fencing, Election, Link-Scores, Peripherie-Sharing, Read-only-Spiegel, Take-over, Failover — **CLU-03…CLU-19** (und die dazu offene Fragen-Serie **Q15–Q23** in §11 der Requirements bleibt offen und wird hier nicht beantwortet).
- Live-Session-Replikation des laufenden Plans/Metrikenstroms (**CLU-08/09/10**, §8.7.4) — das ist CRDT-Session-State des MVP-Nachfolgers, nicht die Speicher-Replikation.
- TV-Client (CAP-09), Windows/TV-Ziele.
- QR-Kamera-Pairing (die PLT-07-Abweichung des MVP bleibt).
- Jede Änderung am Intervals.icu-/Strava-/Garmin-Sync-Verhalten und an den `sync_*`-Tabellen.
- Konfliktlösungs-Oberflächen, manuelles „Sync now", Tombstone-GC, Peer-Cursor-Reset-Werkzeug (Risiken §7.2). **Q60 ist am 2026-12-29 beantwortet (§10.12):** die Tombstone-Prüfung folgt der Retention-Richtlinie aus Settings — kein eigenes GC-Werkzeug.
- Die übrigen DSN-10-Frames (MEMBERS/QUORUM/LEASES, Read-only, Take-over, Failover, Proposal, Claim conflict) — sie gehören zu CLU-03…CLU-19 und werden hier nicht gebaut.

---

## 3. Requirement-Mapping mit Akzeptanzen

Das Requirement bleibt Autorität. Jede Abweichung steht unter „Plan-Cut" und in §6.

### CLU-20 / PLT-06 — vollständige Kopie, kein Master (must)

- Nach dem ersten vollständigen Abgleich zweier gepaarter Geräte liefert **jede** der fünf Entitäten auf beiden Geräten dieselbe Menge: Fahrten (gleiche `ride_id`s, gleiche Samples), die zehn `settings`-Spalten, jede Template-Datei (gleicher Inhalt), die geplanten Einträge.
- **Kein Master:** jede Seite sendet ihre Änderungen und wendet die der Gegenseite an; kein Gerät wird gefragt, keines ist Quelle der Wahrheit. Ein Gerät mit ausgeschaltetem Peer ist voll bedienbar (PLT-17, NFR-32 bleiben unberührt: keine Replikationsoperation blockiert Start, Fahrt, History, Export).
- Der Abgleich läuft auf einer **eigenen Lane** des Cluster-Dienstes, nie auf der Ride-/Session-Lane (PLT-05: `pending` blockiert keinen Start).
- Geräte-lokale Zeilen bleiben lokal und werden **nie** gesendet: `cluster_self`, `cluster_peers`, `cluster_replication_cursors`, `cluster_replication_replaced`, alle `sync_*`/`ride_sync_*`/`import_*`-Zeilen, `schema_history`, `setup_state`, `library_seed`, `remembered_devices`, `source_priority`, `trainer_gear_watts`, `last_ridden`, `ride_deletions` (die Löschung wandert als Cluster-Tombstone, die lokale Zeile bleibt).
- **Plan-Cut:** `remembered_devices`, `source_priority`, `trainer_gear_watts`, `last_ridden` sind Settings über die Radios/Geräte **dieses** Geräts und bleiben lokal (§6 Punkt 4).

### CLU-21 — Konvergenz bei Rückkehr (must)

- **Fahrten append-only, nie gemergt:** `ride_id` ist die Identität. Kennt die Gegenseite die `ride_id` schon, wird **nichts geschrieben und nichts gemergt**; fehlt sie, werden alle Fahrtsätze in einer Transaktion geschrieben. Weicht der Inhalt bei gleicher `ride_id` ab, bleibt die lokale Kopie stehen und der Fall wird im Diagnose-Log benannt (kein Merge, kein Teilerfolg; §6 Punkt 2).
- **Skalarer Wert = LWW auf HLC:** jede der zehn `settings`-Spalten ist ein eigener Schlüssel (`entity_kind = setting`, `entity_id = Spaltenname`). Die höhere HLC gewinnt; bei gleicher `(phys_ms, logical)` gewinnt die **kleinere Geräte-ID** (dieselbe Determinismus-Regel wie §8.7.1 Regel 3). Angewendete Fremdwerte werden **roh** in die Spalte geschrieben und **nicht** neu gestempelt.
- **Löschung als Tombstone:** eine gelöschte Fahrt schreibt `cluster_replication_tombstones` (+ lokale `ride_deletions` über den bestehenden Löschpfad) und wird als `delete` gesendet. Die Gegenseite löscht ihre Kopie über denselben Pfad (`RetentionPort::delete_ride`, Grund des Ursprungs). Ein später eintreffendes `upsert` für eine Tombstone-`ride_id` wird **abgelehnt** — die Fahrt kehrt nicht zurück.
- **Tombstone-Aufräumen nach Retention (Q60 = retention-based pruning, §10.12):** die Timer-Pass des Replikationsmoduls löscht Tombstones, deren `deleted_at_ms` älter als das Fenster aus `settings.retention_policy` ist (`keepForever` löscht nie; `months12`/`months6` löschen tombstone older than the window). `settings.retention_policy` repliziert als LWW-Setting (§10.3), damit alle Geräte auf demselben Fenster aufräumen. Folge, akzeptiert: ein Peer, der länger als das Fenster offline war, kann eine ältere gelöschte Fahrt wieder mitbringen; `keepForever` (Default) hält die strenge Garantie. Früherer Stand: „Kein Tombstone-GC in diesem Schnitt“ (§6 Punkt 5) — überholt.
- **Kein Konfliktdialog:** es gibt keinen Dialog und keinen Bestätigungsschritt; der Abgleich läuft im Hintergrund und wiederholt sich bei jedem erneuten `Accepted`.
- **Keine Ersetzungsmeldung (2026-12-29, §10.12):** ersetzt ein Fremdwert einen lokalen Wert, wird er **roh** geschrieben und angewendet — kein Eintrag, keine Zeile, keine Meldung. Die frühere Regel („ersetzter lokaler Wert wird benannt“, `cluster_replication_replaced`, `lastReplaced`) ist überholt; die vorhandenen Teile werden von einer eigenen Aufräum-Karte entfernt (§10.12).

### CLU-22 / PLT-08 — nur gepaarte Geräte (must)

- Ein `Rep*-Frame` wird **nur** auf einem Kanal gesendet, auf dem `Accepted` geflossen ist (Rejoin mit gepinntem Zertifikat oder frisches Pairing nach `PairConfirm` mit gespeicherten Pins). Vorher fließen ausschließlich `Hello`/`Refuse`/`Pair*`/`WrongCode` — getestet über den Frame-Mitschnitt (`two_nodes.rs`, Fall „nichts nach `Refuse`").
- Ein ungepaarter Peer wird auf `Hello` mit `Refuse { reason: "not in the trust list" }` abgelehnt, bevor irgendein Datensatz gelesen oder geschrieben wird.
- `cluster_unpair` löscht die Peer-Zeile **und** den Cursor (`ON DELETE CASCADE`), sendet `Refuse` und schließt die Verbindung: der Abgleich endet sofort, es gibt keine weitere Übertragung.
- Die Gegenseite behält ihre Daten (kein Remote-Wipe): ihre Fahrten, Einstellungen, Templates, geplanten Einträge und ihr Cursor bleiben unangetastet; nur die Trust-Zeile wechselt auf `refused`.

### PLT-05 — `pending`, kein Fehlerzustand (must)

- Eine Fahrt/ein Wert ohne Peer-Kopie ist vollständig nutzbar; `pendingCount > 0` ist ein Zustandswort (`pending`), **kein** Fehler, kein Dialog, keine Sperre.
- Der Abgleich läuft ausschließlich in der Cluster-Lane; kein Replikationsschritt wartet in Start, Fahrt, History, Analyse oder Export.
- Wortlaut im DTO: `pendingCount` (Zahl) und `state ∈ { current, pending, stale, blocked }` — genau die Wörter, die DSN-10 in der REPLICATION-Tabelle zeigt (`current`, `stale`, `blocked`; `pending` als Zahl). Die History-Wortwelt bleibt unverändert (Q61).

### PLT-13 — inkompatible Version (should)

- `CLUSTER_PROTOCOL_VERSION` wird **1 → 2**; `Hello` trägt weiterhin `proto` und `data` (nach 0036: **36**). Mismatch → `Refuse { reason: "protocol version" }` bzw. `"data version"`, **kein** Schreibzugriff, Store bleibt nutzbar.
- Zusätzlich trägt `RepHello` die Replikations-Unteilversion `rep: 1`; ein Mismatch beantwortet die Gegenseite mit `Refuse { reason: "protocol version" }` und schließt, ohne etwas zu schreiben. Kein neues Wort im `RefusalReason`-Katalog.
- Eine v0.1.22-Gegenstelle (proto 1) wird mit `protocol version` abgelehnt — genau das Verhalten, das PLT-13 verlangt (§6 Punkt 3).

### PLT-20 / §13 — bibliotheksgestützte Lösung (must) — **Entscheidung im Plan**

**Entscheidung (am Requirement-Text und §13.2):** Die CRDT-/State-Sync-Klausel trifft den **Session-State (CLU-08/CLU-09, §8.7.4)** und **nicht** die Speicher-Replikation (CLU-20…CLU-22):

1. Der Wortlaut von PLT-20 nennt „replicated session state from a maintained CRDT/state-synchronisation library" — nicht die Speicher-Replikation.
2. §13.2 ist überschrieben „Local state synchronisation (CLU-08, CLU-09, §8.7.4)"; §13 führt als die zwei verteilten Teile ausdrücklich Quorum/Wahl/Fencing und **replizierten Session-State (CLU-08)** auf.
3. CLU-08 trägt die Bibliotheksklausel in ihrem eigenen Text („The replicated state is carried by the maintained CRDT/state-synchronisation implementation named in §13 (PLT-20), not by a hand-written operation log or snapshot protocol"); CLU-21 dagegen **schreibt die Regel selbst** (append-only, LWW auf einer hybrid logischen Uhr, deterministischer Geräte-ID-Tie-Break, Tombstones) und nennt keine Bibliothek.

**Folge für diesen Schnitt:** kein `automerge`/`loro`/`yrs`. Ein CRDT-Dokument würde (a) die von CLU-21 wörtlich geforderte Semantik (LWW + HLC + Tie-Break + benannter Ersatz) durch Loro-/Automerge-Uhren ersetzen, (b) einen zweiten Speicher neben SQLite verlangen (Doc-Store, das Backup-Format müsste erneut wachsen) und (c) `§13.2`'s Beispielsatz („settings, athlete values … is a CRDT problem") gegen den Klausel-Kopf stellen. Die Kandidaten sind **geprüft und begründet verworfen**, nicht übersehen:

| Kandidat | Version/Lizenz (2026-12-04, §13.2) | Warum nicht in diesem Schnitt |
|---|---|---|
| `automerge` | 0.12.0, MIT | eigener Doc-Store + Lamport-Uhren; LWW-Ersatzmeldung aus CLU-21 müsste aus CRDT-Metadaten rekonstruiert werden |
| `loro` | 1.20.0, MIT | dito; sehr aktiv, aber dieselbe Semantik-Abweichung und ein Backup-Format-Bruch |
| `yrs` / Yjs | 0.28.2 / 13.6.33, MIT | dito |

**Kein handgeschriebenes Log-Protokoll:** der Abgleich ist ein **Delta-Austausch über die vorhandene, bereits spezifizierte Trust-Verbindung** mit den von CLU-21 vorgegebenen Regeln und einer dokumentierten Uhr (Kulkarni et al., HLC); es wird keine Krypto und kein Konsens erfunden, und `sha2` (schon `sb-cluster`-Dependency) liefert die Digests. NFR-60 bleibt grün: kein Raft, kein CRDT, kein mDNS im Baum. **Q58** stellt die Lesart zur Bestätigung, weil der §13.2-Beispielsatz mehrdeutig ist; der Plan ist gegen (a) geschrieben. **Q58 ist am 2026-12-29 mit (a) beantwortet** (§10.12) — dieser Abschnitt gilt wie geschrieben.

### CLU-23 — Replikationsstatus (should) — **DSN-10-gated**

- Das **DTO** (Karte 2) trägt je gepaartem Peer die Replikationsfelder (§4.6); die **UI** (Karte 3) zeigt die REPLICATION-Zeile, den `reconverged`-Kopf **ohne Ersetzungssatz** (§10.12; ob ein nackter `reconverged … ago`-Kopf bleibt, ist UI-Detail der Aufräum-Karte) und die HLC-Zeile **nur nach DSN-10-Freigabe** (Q59). Ohne Freigabe bleibt der Screen wie heute; die Daten sind schon da. `lastReplaced` entfällt (§10.12).
- Plan-Cut §6 Punkt 6: die UI zeigt in diesem Schnitt **nur** den REPLICATION-Teil der DSN-10-Frames, nicht MEMBERS/QUORUM/LEASES (keine Session).

---

## 4. Technischer Vertrag (fix — Karten 2–4 übernehmen diese Namen unverändert)

### 4.1 Wo die Replikation lebt

| Name | Pfad | Inhalt / Verantwortung |
|---|---|---|
| Replikations-Engine | `crates/sb-cluster/src/replication.rs` (Modul in `sb-cluster`, **keine neue Crate**) | HLC-Uhr, Vergleichsregel, Delta-Austausch, Chunking, Digest, Ack; nutzt `sha2` (schon Dependency) |
| Wire-Frames | `crates/sb-cluster/src/protocol.rs` (erweitert) | die fünf `Rep*`-Frames, `CLUSTER_PROTOCOL_VERSION = 2` (`sb-ports/src/cluster.rs`) |
| Ports | **`crates/sb-ports/src/cluster_replication.rs`** (neue Datei, `pub mod cluster_replication;` in `lib.rs`) | Typen + Traits; synchron, kein `serde`, kein `tokio`, kein `std::net` |
| Bestehender Port | `crates/sb-ports/src/cluster.rs` | `ClusterSnapshot` bekommt `replication: Vec<PeerReplicationState>`; `ClusterServicePort` bleibt sonst unverändert |
| Use-Case | `crates/sb-app/src/cluster_replication.rs` (neue Datei) | Abbildung `PeerReplicationState` → View, `lastReplaced`-Wortlogik, `hlc`-Felder; keine Technologie, nur `thiserror` |
| DTO | `crates/sb-ipc/src/cluster.rs` (erweitert) | `ClusterReplicationDto`, `ClusterHlcDto`, `ClusterReplacedValueDto`; ts-rs → `ui/src/ipc.generated.ts` |
| Store | **`crates/sb-adapter-store/migrations/0036_cluster_replication.sql`** + `crates/sb-adapter-store/src/cluster_replication.rs` | die vier Tabellen (§4.3), Nutzlast-JSON je Entität, Implementierung von `ClusterReplicationStorePort` |
| Kanäle | `crates/sb-cluster/src/service.rs` | Replikations-Lane im bestehenden Dienst-Thread/Verbindungsleser, **nie** Ride-Lane; `wire.rs` in `sb-shell-core` unverändert (kein neuer Command) |
| Tests | `crates/sb-cluster/tests/two_nodes.rs` (erweitert), `crates/sb-cluster/src/replication.rs` (`#[cfg(test)]`), `crates/sb-adapter-store/tests/cluster_replication.rs`, `crates/sb-ipc/tests/cluster_json.rs`, `sb-testkit` | §5 |

**Gates, die unverändert bleiben:** `scripts/arch-rules.py` (`sb-cluster` externals wie heute — kein neues Crate, keine neue Dependency; `sb-ports`/`sb-app`/`sb-adapter-store` externe Listen bleiben gleich: der SHA-256-Digest wird in `sb-cluster` gerechnet, `sb-adapter-store` hat kein `sha2` und braucht keins), `check-licences.py`, `check-command-registry.py`, `check-component-coverage.py`, `check-tokens.py`. `docs/architecture/README.md` bekommt die zwei Zeilen für Modul/Tabelle in derselben PR (Karte 2).

### 4.2 Ports und Typen (Namen fix, `crates/sb-ports/src/cluster_replication.rs`)

```rust
pub const REP_VERSION: u16 = 1;                 // Unterversion, getragen in RepHello
pub const REP_CHUNK_RAW_BYTES: usize = 1900;    // roh je Chunk; hex = 3800 Zeichen, Rest Kopf < 4096

pub enum EntityKind { Ride, Setting, Template, Planned }      // Wörter: ride | setting | template | planned
pub enum ChangeOp  { Upsert, Delete }                          // Wörter: upsert | delete

pub struct Hlc { pub phys_ms: u64, pub logical: u32, pub device_id: String }   // device_id = 32 Hex

pub struct RepChange {        // ein Log-Eintrag, wie er über die Leitung geht
    pub local_seq: u64, pub kind: EntityKind, pub entity_id: String,
    pub hlc: Hlc, pub op: ChangeOp,
}
pub struct ReplicatedRecord { // die Nutzlast eines upsert
    pub kind: EntityKind, pub entity_id: String, pub hlc: Hlc, pub payload: Vec<u8>,
}
pub struct ReplacedValue {    // "ersetzter lokaler Wert", für die UI-Meldung
    pub kind: EntityKind, pub entity_id: String, pub key: String,
    pub old_value: String, pub new_value: String,
    pub from_device_id: String, pub at_ms: i64,
}
pub struct PeerReplicationState {
    pub device_id: String, pub state: ReplicationState,     // Current | Pending | Stale | Blocked
    pub pending_count: u32, pub last_converged_at_ms: Option<i64>,
    pub last_hlc: Option<Hlc>, pub last_replaced: Option<ReplacedValue>,
}
pub struct ReplicationLimits { pub max_records_per_sync: u32 }  // nur für Tests/Diagnose, Default 0 = unbegrenzt

pub trait ClusterReplicationStorePort {          // sb-adapter-store/src/cluster_replication.rs
    fn seed_missing_meta(&mut self, device_id: &str) -> Result<u32, PortError>;
    fn changes_after(&self, seq: u64) -> Result<Vec<RepChange>, PortError>;
    fn record_for(&self, kind: EntityKind, entity_id: &str) -> Result<Option<ReplicatedRecord>, PortError>;
    fn local_value_of(&self, kind: EntityKind, entity_id: &str) -> Result<Option<String>, PortError>; // alter Wert als Text
    fn apply_remote(&mut self, record: &ReplicatedRecord, own_device_id: &str, now_ms: i64) -> Result<ApplyOutcome, PortError>;
    fn apply_remote_delete(&mut self, change: &RepChange, own_device_id: &str, now_ms: i64) -> Result<ApplyOutcome, PortError>;
    fn record_local_change(&mut self, kind: EntityKind, entity_id: &str, hlc: &Hlc, op: ChangeOp) -> Result<u64, PortError>;
    fn cursors(&self) -> Result<Vec<PeerCursor>, PortError>;
    fn save_cursor(&mut self, cursor: &PeerCursor) -> Result<(), PortError>;
    fn pending_count(&self, peer_acked_local_seq: u64) -> Result<u32, PortError>;
    fn digest(&self, kind: EntityKind) -> Result<KindDigest, PortError>;   // count + newest_hlc
    fn last_replaced(&self, kind: EntityKind, entity_id: &str) -> Result<Option<ReplacedValue>, PortError>;
}

pub enum ApplyOutcome { Applied, RejectedStale, RejectedTombstoned, KeptLocalConflict }
```

`record_local_change` wird von den **bestehenden Schreibpfaden** des Stores gerufen (Fahrt-Insert, Settings-Update, Template-Schreiben, Planned-Update, jeder Löschpfad) — in derselben Transaktion wie die Datenzeile. `apply_remote` schreibt die Datenzeile **roh** (ohne neuen HLC-Stempel) und aktualisiert `cluster_replication_meta`; bei einem ersetzten eigenen Wert schreibt es `cluster_replication_replaced`.

### 4.3 Store-Vertrag — Migration `0036_cluster_replication.sql` (`PRAGMA user_version` → 36, `CURRENT_SCHEMA_VERSION = 36`)

```sql
CREATE TABLE cluster_replication_meta (
    entity_kind      TEXT    NOT NULL CHECK (entity_kind IN ('ride','setting','template','planned')),
    entity_id        TEXT    NOT NULL CHECK (length(trim(entity_id)) > 0),
    hlc_phys_ms      INTEGER NOT NULL CHECK (hlc_phys_ms >= 0),
    hlc_logical      INTEGER NOT NULL CHECK (hlc_logical >= 0),
    origin_device_id TEXT    NOT NULL,
    local_seq        INTEGER NOT NULL CHECK (local_seq >= 1),
    PRIMARY KEY (entity_kind, entity_id)
) STRICT;
CREATE UNIQUE INDEX cluster_replication_meta_by_seq ON cluster_replication_meta (local_seq);

CREATE TABLE cluster_replication_tombstones (
    entity_kind      TEXT    NOT NULL CHECK (entity_kind IN ('ride','setting','template','planned')),
    entity_id        TEXT    NOT NULL CHECK (length(trim(entity_id)) > 0),
    hlc_phys_ms      INTEGER NOT NULL CHECK (hlc_phys_ms >= 0),
    hlc_logical      INTEGER NOT NULL CHECK (hlc_logical >= 0),
    origin_device_id TEXT    NOT NULL,
    local_seq        INTEGER NOT NULL CHECK (local_seq >= 1),
    deleted_at_ms    INTEGER NOT NULL CHECK (deleted_at_ms >= 0),
    reason           TEXT    NOT NULL CHECK (reason IN ('athlete','retention')),
    PRIMARY KEY (entity_kind, entity_id)
) STRICT;
CREATE UNIQUE INDEX cluster_replication_tombstones_by_seq ON cluster_replication_tombstones (local_seq);

CREATE TABLE cluster_replication_cursors (
    device_id            TEXT    PRIMARY KEY REFERENCES cluster_peers (device_id) ON DELETE CASCADE,
    peer_applied_seq     INTEGER NOT NULL DEFAULT 0 CHECK (peer_applied_seq >= 0),
    peer_acked_local_seq INTEGER NOT NULL DEFAULT 0 CHECK (peer_acked_local_seq >= 0),
    last_converged_at_ms INTEGER,
    state                TEXT    NOT NULL DEFAULT 'pending'
                                 CHECK (state IN ('current','pending','stale','blocked'))
) STRICT;

CREATE TABLE cluster_replication_replaced (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_kind    TEXT    NOT NULL CHECK (entity_kind IN ('setting','template','planned')),
    entity_id      TEXT    NOT NULL,
    value_key      TEXT    NOT NULL,
    old_value      TEXT    NOT NULL,
    new_value      TEXT    NOT NULL,
    from_device_id TEXT    NOT NULL,
    at_ms          INTEGER NOT NULL
) STRICT;
```

- **`local_seq`**: eine fortlaufende Zahl über **beide** Tabellen (`MAX(local_seq)+1` in derselben Transaktion) — die lokale Änderungskette. `pendingCount(peer)` = Zeilen mit `local_seq > peer_acked_local_seq`.
- **`peer_applied_seq`** = höchste `local_seq` der **Gegenstelle**, die dieses Gerät angewendet hat (geht als `appliedSeq` in `RepHello`). **`peer_acked_local_seq`** = höchste eigene `local_seq`, die die Gegenseite bestätigt hat.
- **Kein Outbox-Neubau nötig:** die Pending-Menge **ist** die Meta-/Tombstone-Tafel oberhalb des Cursors. Nach einem Restore (§4.7) liegt der Cursor bei 0 und alle wiederhergestellten Meta-Zeilen werden erneut gesendet.
- **`seed_missing_meta(device_id)`** (in `sb-cluster` nach `ensure_device_identity` aufgerufen, nicht in SQL): schreibt für jeden replizierten Datensatz ohne Meta-Zeile eine Zeile mit `hlc = (0, 0, device_id)` und nächster `local_seq` — so bekommen Fahrten/Einstellungen/Templates/geplante Einträge, die **vor** 0036 entstanden, beim Erstkontakt eine HLC und wandern mit.
- **Entitäts-IDs:** `ride` → `ride_id`; `setting` → Spaltenname (`ftp_w`, `max_hr_bpm`, `start_scale_n`, `control_mode`, `audio_countdown`, `audio_workout_end`, `audio_notice`, `athlete_name`, `ftp_is_default`, `max_hr_source`); `template` → Dateistem in `workouts/`; `planned` → `<workout_id>@<YYYY-MM-DD>` (§6 Punkt 1).
- **Nutzlast (JSON, kanonisch, deterministisch):** `ride` = die Fahrt in der Form von `full-store-export.md` §5 (ein Abschnitt `rides[]`, alle Fahrtsätze); `setting` = der Spaltenwert als JSON-Wert; `template` = die Dateibytes unverändert; `planned` = `{"workoutId":"…","plannedOn":"YYYY-MM-DD"}`. Der Adapter (`serde_json`) baut die Bytes, `sb-cluster` bildet `SHA-256` als Digest — kein neues `sha2` in `sb-adapter-store`.
- **Löschpfade:** Fahrten über den bestehenden `RetentionPort::delete_ride` (schreibt `ride_deletions` + räumt die Arbeits-Sync-Zeilen); Settings nie gelöscht (nur LWW); Template-Löschung = Datei entfernen + Tombstone; geplanter Eintrag entfernt = Tombstone.
- **Fremdschlüssel/Cascade:** `cluster_peers`-Zeile weg (Unpair) ⇒ Cursor weg ⇒ keine Übertragung mehr (CLU-22).

### 4.4 Wire-Protokoll (`CLUSTER_PROTOCOL_VERSION = 2`)

`Hello` bleibt `Hello { proto: 2, data: 36, … }` (keine neuen Felder). Der `Frame`-Enum bekommt fünf Varianten (Tag wie bisher: `{"frame":"rep_hello",…}`, snake_case):

| Frame | Felder | Bedeutung |
|---|---|---|
| `RepHello` | `rep: u16`, `applied_seq: u64` | erste Replikationsnachricht je Kanal, **nur nach `Accepted`**; `applied_seq` = höchste `local_seq` der Gegenseite, die der Sender angewendet hat |
| `RepRecord` | `seq: u64`, `kind`, `entity_id`, `hlc {phys_ms, logical, device_id}`, `op`, `byte_len: u32`, optional `reason` (issue 784) | Kopf eines Log-Eintrags; `byte_len = 0` bei `delete`, `reason` nur bei `delete` (`athlete`/`retention`, fehlt = `athlete`) |
| `RepChunk` | `seq: u64`, `index: u32`, `total: u32`, `hex: String` | Nutzlast in Chunks; **`REP_CHUNK_RAW_BYTES = 1900`** roh = 3800 Hex-Zeichen, Sicherheitsabstand unter `CLUSTER_MAX_FRAME_BYTES = 4096`; `seq` ist die Transfer-ID |
| `RepAck` | `applied_seq: u64` | „alle Einträge bis `applied_seq` sind **committet** angewendet" — erst nach dem Store-Commit, nie davor |
| `RepDigest` | `kind`, `count: u64`, `newest_hlc: Option<Hlc>` | Abschluss je Entitätsart: Anzahl + jüngste HLC (Metas **und** Tombstones); beide Seiten senden ihn |

**Ablauf eines Abgleichs:**

1. Verbindung besteht, `Accepted` liegt vor (Rejoin mit Pin oder frisches Pairing nach `PairConfirm` — die Aufnehmerseite sendet dann `Accepted` auf demselben Kanal; sonst greift der Auto-Rejoin ≤ 2 s). Beide senden `RepHello { rep: 1, applied_seq: <peer_applied_seq aus dem Cursor> }`.
2. `rep != 1` → `Refuse { reason: "protocol version" }`, Verbindung zu, **nichts geschrieben**.
3. Jede Seite sendet ihre Meta-/Tombstone-Zeilen mit `local_seq > applied_seq` aufsteigend: `RepRecord`, bei `upsert` gefolgt von `RepChunk` 0…`total-1`. Zwischen zwei Einträgen darf ein `Ping` stehen (Keepalive).
4. Der Empfänger wendet jeden `upsert` nach der Konvergenzregel an (§4.5) bzw. jeden `delete` als Tombstone, committet, setzt `peer_applied_seq = seq` und antwortet `RepAck { applied_seq: seq }`. Ein abgelehnter Eintrag (`RejectedStale`, `RejectedTombstoned`, `KeptLocalConflict`) wird **auch** bestätigt — die Gegenseite soll nicht ewig wiederholen.
5. Nach der letzten Zeile sendet jede Seite je Entitätsart `RepDigest`. Stimmen beide Digesten überein, setzt jede Seite `last_converged_at_ms = now` und `state = current`; sonst bleibt `state = pending` und der nächste Kanal wiederholt ab dem bestätigten Cursor. Ein **Fahrten-Konflikt** (`KeptLocalConflict`) hat die Digest-Summe vorher schon angeglichen: die lokale Kopie bleibt, die Meta-Zeile rückt in einer Transaktion auf die eingehende HLC + neue `local_seq` (§4.5), sodass der Konflikt den Abgleich abschließt statt die Digesten dauerhaft ungleich zu halten (issue 801).
6. **Verbindungsabriss:** alles bis zum letzten `RepAck` ist dauerhaft; der Rest wird beim nächsten `Accepted` ab `peer_applied_seq` wiederholt. Kein Teilzustand, kein halber Datensatz (ein `upsert` ist erst nach dem letzten Chunk gültig).
7. **Kein Frame vor `Accepted`.** Der Frame-Mitschnitt in `two_nodes.rs` prüft das.

### 4.5 HLC und Konvergenzregel (exakt)

**HLC** = `(phys_ms: u64, logical: u32, device_id: [u8; 16])` in Millisekunden. Wortlaut der UI (DSN-10, §4.6): `HLC 10:42:07.318, tie-break 8f3c` — Uhrzeit lokal `HH:MM:SS.mmm` aus `phys_ms`, `tie-break` = Kurz-ID (`short_id`, letzte 4 Hex) der Geräte-ID der HLC.

- **Lokaler Tick (jede lokale Änderung):** `phys = max(now_ms, last.phys)`; ist `phys == last.phys`, `logical = last.logical + 1`, sonst `logical = 0`; `device_id = eigene`.
- **Empfang einer Fremd-HLC `R`** (mit lokalem `L`, Uhr `N`):
  `phys = max(N, L.phys, R.phys)`; `phys == L.phys == R.phys` → `logical = max(L.logical, R.logical) + 1`; sonst `phys == L.phys` → `L.logical + 1`; sonst `phys == R.phys` → `R.logical + 1`; sonst `logical = 0`. `device_id = eigene`.
- **Uhr rückwärts:** `phys = max(now, last.phys)` — die HLC läuft nie rückwärts; ein Wall-Clock-Rücksprung (Sommerzeit, NTP) ändert die Ordnung nicht (NFR-61: 60 s Schräglauf).
- **Vergleich:** größere `phys_ms` gewinnt; bei Gleichstand größerer `logical`; bei Gleichstand **kleinere Geräte-ID** gewinnt (byteweise, wie §8.7.1 Regel 3). Diese Ordnung ist total und auf beiden Seiten identisch.
- **Anwenden:** eine Fremd-Änderung mit höherer HLC ersetzt den Wert (und stempelt den lokalen Zähler per Empfangsregel, **ohne** die Datenzeile neu zu stempeln); eine niedrigere oder gleiche wird verworfen (`RejectedStale`). Eine Fahrten-`ride_id`, für die lokal eine Tombstone existiert, wird nie wieder geschrieben (`RejectedTombstoned`).
- **Fahrten-Konflikt (gleiche `ride_id`, abweichende Bytes, höhere Fremd-HLC):** die lokale Fahrtenzeile bleibt unangetastet (DATA-02, §6.2); die Meta-Zeile der Fahrt rückt in **einer** Transaktion auf die **eingehende** HLC mit neuer `local_seq` — die Empfangsregel dieses Abschnitts, ohne die Datenzeile neu zu stempeln. Ergebnis `KeptLocalConflict` (wird wie jede abgelehnte Zeile bestätigt, §4.4 Schritt 4), aber `digest(ride)` (Anzahl + jüngste HLC) ist auf beiden Seiten gleich → `settle()` setzt `current` + `last_converged_at_ms` (issue 801). Ein nächster lokaler Schreibvorgang auf diese `ride_id` tickt über die empfangene HLC.
- **Ersetzter lokaler Wert (entfällt — §10.12, 2026-12-29):** die frühere Regel, einen ersetzten eigenen Wert in `cluster_replication_replaced` zu schreiben und als `lastReplaced` im DTO zu führen, ist gestrichen; die ausgelieferten Teile werden von einer eigenen Aufräum-Karte entfernt.

### 4.6 DTO und Commands (`crates/sb-ipc/src/cluster.rs`, serde camelCase, ts-rs)

`ClusterStateDto` bleibt die eine Antwort aller Commands (**kein neuer Command**, die 7 bleiben 7 — Status über `cluster_state`). `ClusterPairedPeerDto` bekommt **ein** Feld:

```jsonc
"paired": [{
  "deviceId": "9c1f…", "name": "Pixel 8", "platform": "phone", "pairedAtMs": 1798342697000,
  "keyPinned": true, "connected": true, "lastSeenAgeMs": 400,
  "replication": {
    "state": "current",                                  // current | pending | stale | blocked
    "pendingCount": 0,                                   // Änderungen, die dieser Peer noch nicht bestätigt hat
    "lastConvergedAtMs": 1798342697318,                  // null, wenn nie abgeglichen
    "lastHlc": { "physMs": 1798342697318, "logical": 0, "deviceShortId": "8f3c" },  // null, wenn nie
    "lastReplaced": { "key": "ftp", "oldValue": "285", "newValue": "292",
                      "fromDeviceId": "9c1f…", "fromDeviceName": "Pixel 8", "atMs": 1798342697000 }
  }
}]
```

- Neue Typen: `ClusterReplicationDto`, `ClusterHlcDto`, `ClusterReplacedValueDto`; `replication` ist **immer** vorhanden (kein `null`), seine optionalen Felder sind `null`.
- `replication.state`: `current` = verbunden, `pendingCount == 0`, Digesten gleich; `pending` = verbunden mit ausstehenden Änderungen oder laufendem Abgleich; `stale` = nicht verbunden; `blocked` = letzter Abgleich mit Fehler beendet (Cursor hält den Zustand).
- `key` ist ein Maschinenwort (`ftp`, `ftpIsDefault`, `startScaleN`, `controlMode`, `audioCountdown`, `audioWorkoutEnd`, `audioNotice`, `maxHrBpm`, `maxHrSource`, `athleteName`); Einheit (`W`, `%`, `bpm`) und Satz (`FTP 292 W replaced 285 W from Pixel 8`) gehören in `ui/src/copy/strings.ts` (PLT-19).
- ts-rs-Export `cargo run -p sb-ipc --example export_ts` → `ui/src/ipc.generated.ts`; Golden-JSON in `crates/sb-ipc/tests/cluster_json.rs` für beide Formen (`replication` gefüllt, `lastHlc`/`lastReplaced` = `null`); die fünf Fixture-Sätze `ui/tests/fixtures/cluster-state*.json` und `ui/src/fixtures/transport.ts` bekommen das `replication`-Objekt (**Datenpflege, keine Screen-Änderung**) — die bestehenden `Cluster.test.ts`/`app*.test.ts` bleiben grün. `Cluster.ts` bleibt in Karte 2 unberührt.

### 4.7 Backup-Regel (`docs/architecture/full-store-export.md` §9.2/§9.1)

**Entscheidung:** Replikations-Metadaten **wandern mit der Gerätekopie** (Format **3**), weil ein als Kopie restauriertes Gerät sonst seine HLC-Ordnung und seine Tombstones verliert und ältere Werte bzw. gelöschte Fahrten wieder annähme:

- **in das Dokument (neue Sektion `cluster_replication` mit `meta` und `tombstones`, `format_version = 3`):** `cluster_replication_meta`, `cluster_replication_tombstones` — je eine Zeile pro Datensatz mit HLC, Geräte-ID, `local_seq`.
- **weiter §9.2-exkludiert (geräte-lokal):** `cluster_self`, `cluster_peers` (wie heute: ein Restore klont keine Identität und keine Pins), `cluster_replication_cursors` (Cursor gehören zu Peers, die das restaurierte Gerät nicht hat), `cluster_replication_replaced` (Meldungshistorie **dieser** Installation), OS-Keystore, operationale Zeilen.
- `format_version` **2 → 3** ist ein echter Formatwechsel (zwei neue Sektionen) — der Writer schreibt 3, der Reader nimmt 1/2/3 und verweigert 4 laut `§9.1`; die Versionstabelle in §9.1 bekommt eine Zeile, `store_export.rs` einen Test mit Meta-/Tombstone-Zeilen (byte-identisch, runde Klammern, keine `cursors`/`replaced` im Dump) und `format_version` = 3. Karte 2 trägt das in **demselben Commit** wie die Migration (`§9.2`: „A new table is added to the document (or to this exclusion rule) in the same commit that creates it").

---

## 5. Test- und Beweisstrategie

**Grundsatz:** keine echten Netzaufrufe in CI, keine echten Geräte; der Abgleich im Test läuft über `127.0.0.1:0` (wie `two_nodes.rs`) oder über Fake-Ports; UI-Tests/Playwright erst im UI-Schnitt (Karte 3, gated).

**Karte 2 (Kern):**

- **`sb-cluster` Unit-Tests (`replication.rs`)**: HLC-Tick/Empfang (inkl. Rücksprung der Wall-Clock), Vergleich (gleiche `(phys, logical)` → kleinere Geräte-ID gewinnt, beidseitig gleich), Chunk-Grenzen (`REP_CHUNK_RAW_BYTES = 1900` → jeder `RepChunk` ≤ 4096 Byte), Reassembly, `rep`-Mismatch → `Refuse`.
- **`sb-adapter-store/tests/cluster_replication.rs`**: Migration 0036 auf einer 0035-DB; `CURRENT_SCHEMA_VERSION == 36`; `seed_missing_meta` stempelt Fahrten, zehn Settings, geplante Einträge, Templates mit `(0,0,device_id)` und fortlaufender `local_seq`; Meta/Tombstone/Cursor/Replaced-CRUD; `ON DELETE CASCADE` beim Unpair; `pending_count` gegen `peer_acked_local_seq`; Digest-Zählung; Backup-Format-3-Roundtrip (inkl. `cluster_replication`-Sektion, ohne `cursors`/`replaced`/`cluster_peers`) und Reader-Verweigerung für `format_version` 4.
- **`sb-cluster/tests/two_nodes.rs` — acht neue Fälle** (zwei `ClusterService`, je eigener Temp-Store, injizierte Discovery, `StepClock`, Loopback):
  1. **Erstkontakt kopiert alles:** Paar ohne Vorgeschichte; danach beide Stores dieselben Fahrten, Settings-Werte, Template-Dateien, geplanten Einträge, `pendingCount == 0`.
  2. **Online-Änderung kommt an:** Einstellung auf A ändern → B sieht den Wert und `current`.
  3. **Gleichzeitige Änderung desselben Skalars** (A und B offline auf denselben Schlüssel) → Konvergenz auf den Tie-Break-Gewinner, identisch auf beiden Seiten, **keine** Meldung auf der Seite, deren Wert gewonnen hat, genau eine `lastReplaced`-Zeile auf der Seite, deren **eigener** Wert ersetzt wurde.
  4. **Gelöschte Fahrt kehrt nicht zurück:** A löscht, B erhält den Tombstone und löscht; ein erneutes `upsert` derselben `ride_id` bleibt abgelehnt.
  5. **Offline geänderte Werte konvergieren bei Rückkehr:** Kanal zu, beide ändern, Kanal auf → beide Stores gleich, beide `current`.
  6. **Neustart behält die Pending-Menge:** Dienst neu öffnen (neuer `ClusterService` auf demselben Store) → `pendingCount`, `peer_acked_local_seq`/`peer_applied_seq` unverändert, Abgleich nimmt ab dem Cursor wieder auf.
  7. **Unpair trennt sofort:** `cluster_unpair` → keine weiteren `Rep*`-Frames, Cursor-Zeile weg, Gegenseite `refused`, ihre Daten vollständig (Fahrten, Settings, Templates, Plan, Cursor).
  8. **Versions-Mismatch schreibt nichts:** `proto` 1 vs. 2 und `data` 35 vs. 36 und `rep` 1 vs. 2 → `Refuse` mit Grund, Zeilenzahlen vor/nach gleich, lokaler Store weiter lesbar.
- **`sb-app` Use-Case-Tests** (`cluster_replication.rs`): `PeerReplicationState` → View/DTO-nahe Felder (`state`, `pendingCount`, `lastConvergedAtMs`, `lastHlc`, `lastReplaced`), Ersetzungslogik (nur eigene Werte melden), `hlc`-Kurz-ID.
- **`sb-ipc`**: Golden-JSON der drei neuen DTOs + `ClusterStateDto` mit/ohne `lastReplaced`; `export_ts` reproduziert `ui/src/ipc.generated.ts` byte-gleich.
- **Gates**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p sb-cluster -p sb-ports -p sb-app -p sb-adapter-store -p sb-ipc`, `cargo llvm-cov`-Floor ≥ 80 % Linien (`sb-domain`, `sb-ports`, `sb-app`), `scripts/check-architecture.sh` (+ `--self-test`), `scripts/check-licences.py`, `scripts/check-command-registry.py`, UI: `npm test`, `check-tokens.py`, `check-component-coverage.py` (alle unveränderten Tests grün — Fixtures tragen das neue Feld).

**Karte 3 (UI, gated):** DOM-Tests je Zustand (`current`, `pending` mit Zahl, `stale`, `blocked`, `lastReplaced` gesetzt), Wortlaute aus DSN-10 (`reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8`, `Rides append-only, never merged · deletions are tombstones · HLC 10:42:07.318, tie-break 8f3c`, `0 pending`), Sechs-Breiten-Gate `ui/e2e/cluster.spec.ts` über neue Fixture-Sätze. Kein Netzwerk.

**Manuelle Operator-Abnahme** (am Ende von Karte 4, Checkliste im Release-Body): Laptop + Android im selben WLAN, paaren, je eine Fahrt aufnehmen und eine Einstellung ändern → beide Geräte zeigen dieselbe Fahrt, denselben FTP; Flugmodus auf einem Gerät, dort eine Fahrt aufnehmen und einen Wert ändern, zurück → beide gleich; eine Fahrt auf einem Gerät löschen → auf dem anderen weg; Unpair → Gegenseite behält alles.

---

## 6. Plan-Cuts und Deviations (bewusst, kein Requirement-Eingriff)

1. **Geplante Workouts als Menge, Schlüssel `(workout_id, planned_on)`** — `planned_entries.id` ist ein lokaler AUTOINCREMENT und keine geräteübergreifende Identität. Ein doppelter Eintrag desselben Workouts am selben Tag konvergiert zu **einem** Eintrag (§8.10 beschreibt eine Liste, keine Dubletten).
2. **Fahrten-Konflikt = keep local + Log:** gleiche `ride_id`, abweichender Digest → lokale Kopie bleibt, der Fall steht im Log; es gibt keinen Merge und keinen Teilschreibvorgang (DATA-02: Fahrten sind unveränderlich, es gibt nichts zu mergen). Der Konflikt **setzt die Meta-Zeile der Fahrt auf die eingehende HLC + neue `local_seq`** (§4.5), sodass die Digesten konvergieren und der Status `current` liest, während der Verlierer seine lokalen Bytes behält (issue 801); mit der Regel „eine Fahrt reist erst bei Finalisierung" kann das nur passieren, wenn zwei Geräte je eine Fahrt unter derselben `ride_id` abgeschlossen haben.
3. **`CLUSTER_PROTOCOL_VERSION` 1 → 2:** v0.1.22-Geräte werden mit `protocol version` abgelehnt (PLT-13 verlangt genau das). Heißt: nach dem Update ist ein gemischter Betrieb nicht möglich — beide Geräte brauchen die neue Version.
4. **Geräte-lokale Settings bleiben lokal:** `remembered_devices`, `source_priority`, `trainer_gear_watts`, `last_ridden`, `library_seed` beschreiben die Radios/Geräte **dieses** Geräts und werden nicht repliziert; CLU-20's „settings" sind die zehn Spalten der `settings`-Zeile (FTP/Zonen-Grundlage, Max HR, Start-Skala, Modus, Audio, Athletenname). **Überholt am 2026-12-29 für `source_priority` und `trainer_gear_watts`:** beide replizieren als gewöhnliche LWW-Settings (§10.3); `remembered_devices`, `last_ridden` und `library_seed` bleiben lokal.
5. **Kein Tombstone-GC in diesem Schnitt** (Q60): **überholt am 2026-12-29** — Q60 ist **retention-based pruning** (§10.12): Tombstones werden nach `settings.retention_policy` aufgeräumt (`keepForever` nie; `months12`/`months6` älter als das Fenster), und `settings.retention_policy` repliziert als LWW-Setting. Der Tombstone, der unter `keepForever` bleibt, wächst weiterhin langsam (eine Zeile je gelöschtem Datensatz, ~100 Byte).
6. **CLU-23-UI hinter DSN-10-Freigabe** (Q59): Freigabe am 2026-12-29 erteilt (Q59 = a) — Karte 3 ist frei; die UI zeigt nur den REPLICATION-Teil der DSN-10-Frames, nicht MEMBERS/QUORUM/LEASES (es gibt keine Session).
7. **Kein neuer Command:** Replikationsstatus reist in `cluster_state`; der Abgleich startet automatisch mit dem `Accepted`-Kanal. Kein „Sync now", kein manueller Cursor-Reset.
8. **Kein neues Crate, keine neue Dependency:** Wiederverwendung von `serde_json` (sb-cluster), `sha2` (sb-cluster), `rusqlite`/`serde_json` (Store). Hex statt base64 für die Chunks, weil `base64` keine Dependency von `sb-cluster` ist und `REP_CHUNK_RAW_BYTES = 1900` auch hexkodiert unter 4096 Byte bleibt.
9. **`format_version` 2 → 3:** die zwei neuen Backup-Sektionen sind ein echter Formatwechsel (§4.7); der Reader nimmt 1/2/3.
10. **History-Wortwelt unberührt:** `local only`/`pending`/`synced`/`not synced` bleiben, wie sie sind; die Frage, welches Wort eine per Cluster angekommene Fahrt trägt, ist **Q61** — beantwortet am 2026-12-29 (§10.10): die History liest den konvergierten Upload-Zustand, ein neues Wort kommt nicht dazu.

---

## 7. Karten 2–4, Abhängigkeiten, Risiken

### 7.1 Die Kartenreihenfolge (jede Karte liest nur ihren Body + diesen Plan auf `main`)

| # | Karte | Hängt ab von | Liefert |
|---|---|---|---|
| 1 | **Plan: Cluster-Sync Replikation — Spec + Vertrag** (diese Karte) | — | `docs/planning/cluster-sync-plan.md`, `docs/planning/cluster-sync-questions.md` |
| 2 | **Impl: Cluster-Sync Replikation Kern (headless)** — `crates/sb-cluster/src/{replication.rs,protocol.rs,service.rs}`, `crates/sb-ports/src/cluster_replication.rs` (+ `cluster.rs` Snapshot), `crates/sb-app/src/cluster_replication.rs`, `crates/sb-ipc/src/cluster.rs` (DTO + ts-rs), Migration `0036_cluster_replication.sql`, `crates/sb-adapter-store/src/{cluster_replication.rs, …}` (Aufrufe in den Schreib-/Löschpfaden), `full-store-export.md` §9.1/§9.2 (`format_version` 3), `docs/architecture/README.md`, Tests §5 | 1 | §4.1–§4.7, §5 Karte 2 |
| 3 | **Impl: Cluster-Sync Replikationsstatus UI (CLU-23)** — `ui/src/screens/Cluster.ts/.css` REPLICATION-Abschnitt (eine Zeile je gepaartem Peer: Zustandswort, `<n> pending`, `letzte Konvergenz`), `reconverged`-Kopfzeile bei `lastReplaced`, HLC-Zeile, `WHAT TRUST MEANS` ohne „Rides and settings do not move yet", Strings, Fixtures, DOM-Tests, Playwright-Sechs-Breiten-Gate | 2 **und DSN-10-Freigabe (Q59)** | §3 CLU-23, §5 Karte 3 |
| 4 | **Release** — nächste Version **v0.1.23**: Linux-Assets (tar.gz + AppImage je `.sha256`) + signiertes APK (**StatsBiker-Release-Key, nie wechseln**), Changelog, Operator-Checkliste §5 | 3 | Release-PR/Tag, Assets, Abnahme |

Die Kanten sind echte Abhängigkeiten: Karte 3 braucht das DTO/`ipc.generated.ts` aus 2 **und** die DSN-10-Freigabe; Karte 4 braucht den grünen UI-Schnitt. Fällt Q59 negativ aus, bleibt der Kern headless auf `main` (Feature trägt die Daten, der Screen bleibt beim MVP-Stand) und Karte 4 kann als **headless Release** gezogen werden — die Replikation selbst ist nicht DSN-10-gated, nur der Screen.

### 7.2 Risiken und offene Punkte

| Risiko | Auswirkung | Umgang |
|---|---|---|
| **Frame-Größe 4 KiB vs. Fahrtsamples** | eine Stunde mit 1-Hz-Samples ≈ 100–400 KB → ~60–200 Chunks; ein `RepRecord`-Kopf + Chunk muss sicher unter 4096 Byte bleiben | `REP_CHUNK_RAW_BYTES = 1900` (hex 3800 + Kopf), Test misst jeden `RepChunk` ≤ `CLUSTER_MAX_FRAME_BYTES`; Abgleich läuft in der Cluster-Lane, Fortschritt ist der Cursor (kein Riesenpuffer im Speicher — chunkweise aus dem Store lesen) |
| **HLC-Uhr / Wall-Clock-Rücksprung** | eine rückwärts springende Systemuhr könnte sonst ältere Änderungen gewinnen lassen | `phys = max(now, last.phys)`; HLC läuft nie rückwärts; Einheitstest mit negativem Zeitsprung; NFR-61 (60 s Schräglauf) bleibt erfüllt |
| **Tombstone-Wachstum** | die Tafel wächst monoton; ein GC birgt das Risiko der Wiederauferstehung | **Q60 = retention-based pruning (2026-12-29, §10.12):** Aufräumen nach `settings.retention_policy`; `keepForever` (Default) löscht nie und hält die strenge Garantie; ein Peer, der länger als das Fenster offline war, kann eine ältere gelöschte Fahrt wieder mitbringen — akzeptiert. Zeile ≈ 100 Byte |
| **Wechselwirkung mit dem Intervals.icu-Sync-Status** | eine per Cluster angekommene Fahrt hat auf dem Empfänger keinen Upload-Zustand; History-Wort `local only` ist dort streng genommen nicht mehr richtig (PLT-05) | Replikation liest/schreibt **keine** `sync_*`-Tabelle, kein Upload wird ausgelöst; Wortfrage als **Q61** gestellt, nicht still geändert — Q61 ist am 2026-12-29 beantwortet (§10.10): nur der Besitzer lädt hoch, der Upload-Zustand konvergiert |
| **Migration 0036 vs. offene PRs** | Kollision der Migrationsnummer | Stand 2026-12-27: `main` endet bei 0035, `gh pr list --state open` = leer → 0036 frei; Karte 2 prüft vor dem Push erneut `git log origin/main -- crates/sb-adapter-store/migrations/` |
| **Erstkontakt großer Stores** | ein voller Store (viele Fahrten) sendet alles auf einmal; langer Lauf über mehrere Minuten | Cursor statt Sitzung: Abriss setzt ab dem letzten `RepAck` fort; `pendingCount` zeigt den Fortschritt; kein Timeout, der den Abgleich abbricht |
| **Template-Dateien sind keine DB-Zeilen** | Restore/Backup und Replikation müssen Datei + Meta zusammen halten | Nutzlast = Dateibytes, Digest = SHA-256, Atomik über „Datei schreiben, dann Meta/Tombstone in einer Transaktion"; Test mit zwei Templates und einer Löschung |
| **Restore einer Gerätekopie** | ein restauriertes Gerät hat neue Identität und leere Trust-Liste, aber Meta/Tombstones aus dem Backup | §4.7: Meta/Tombstones reisen mit (Format 3), Cursor/Trust nicht; Test: nach Restore + neuem Pairing wird der ganze Store gesendet und keine gelöschte Fahrt kehrt zurück |
| **Zwei Geräte, gemischte Versionen** | v0.1.22 lehnt proto 2 ab (`protocol version`) | gewollt (PLT-13), im Changelog und in der Release-Checkliste genannt |
| **`sb-cluster` bekommt mehr Verantwortung** | Engine + Store-Port + Protokoll in einem Slot — Größe der Karte 2 | Zuschnitt ist „ein Schnitt, headless, mit Tests"; die UI ist eine eigene Karte; die Karte 2 ändert keine bestehende Sync-/Ride-Logik außer den Aufrufen von `record_local_change` in den Schreibpfaden |

---

## 8. Quellen der Mechanismus-Prüfung (Stand 2026-12-27, alles aus `origin/main` `1f86d26`)

| Frage | Quelle | Ergebnis |
|---|---|---|
| Frame-Limit und Kodierung | `crates/sb-ports/src/cluster.rs:54` (`CLUSTER_MAX_FRAME_BYTES = 4096`), `crates/sb-cluster/src/protocol.rs` (`write_frame`/`read_frame`: 2-Byte-Länge + JSON, `#[serde(tag="frame", rename_all="snake_case")]`) | Chunking nötig; `RepChunk` mit 1900 Rohbytes = 3800 Hex-Zeichen passt |
| Protokollversion | `CLUSTER_PROTOCOL_VERSION = 1` (`sb-ports/src/cluster.rs:29`), `Hello { proto, data, device_id, name, platform, port, intent }` | `proto = 2`, `data = 36`; Refusal-Wörter bleiben die fünf |
| Trust-Kanal | `crates/sb-cluster/src/service.rs` (Keepalive 1 s, Auto-Rejoin 2 s, `Accepted` nach Rejoin), `tests/two_nodes.rs` (13 Fälle, u. a. „nichts nach `Refuse`") | `Rep*` nur nach `Accepted`; Erweiterung der bestehenden Suite |
| Store-Schema | Migrationen 0001–0035; `settings` eine Zeile zehn Spalten (0001/0016/0019); `planned_entries (id AUTOINCREMENT, workout_id, planned_on)` (0011); Fahrten insert-only (0002-Trigger, ADR-0004), `ride_deletions` (0018, `reason IN ('athlete','retention')`), Trigger-Bedingung (0024); Templates = `<data-dir>/workouts/<id>.json` (WKT-01, `sb-adapter-store/src/templates.rs`) | Entitäts-IDs und Löschpfade wie in §4.3; keine neue Tabelle für Templates nötig |
| Backup | `docs/architecture/full-store-export.md` §9.1/§9.2 (`format_version` 2, drei Exclusion-Arten, „A new table is added … in the same commit") | §4.7: Format 3 mit `cluster_replication.meta`/`tombstones` |
| Architektur-Regeln | `scripts/arch-rules.py` (`sb-cluster` L3, externals inkl. `sha2`, `std::net`/`TcpStream` erlaubt; `sb-ports` ohne serde; `sb-app` = `thiserror`; `sb-adapter-store` = `rusqlite, serde, serde_json`) | keine neue Crate/Dependency; Digest in `sb-cluster` |
| Lizenzen/§13 | `docs/requirements.md` §13.2 (Automerge 0.12.0 MIT, Loro 1.20.0 MIT, yrs 0.28.2 MIT, Yjs 13.6.33 MIT — Stand 2026-12-04); `scripts/check-licences.py` (Candidates werden gemeldet, nicht erzwungen) | geprüft und begründet verworfen (§3 PLT-20) |
| Requirements | CAP-08 CLU-20…CLU-23, CAP-07 PLT-05/06/08/13/17/20, §8.7 (§8.7.1 Regel 3 Tie-Break), §13.1–§13.3, §4 DSN-10, §11 Q15–Q23 (offen, unberührt), §6 NFR-32/56/57/60/63/61 | in §3 abgebildet |
| Design | `docs/penpot/dsn-10-cluster.md` (REPLICATION-Tabelle, `reconverged`-Frame: `reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8`, `0.2 s ago · 0 changes · current`, `Rides append-only, never merged · deletions are tombstones · HLC 10:42:07.318, tie-break 8f3c`; `proposal`-/`claim conflict`-Frames sind Session-Themen), `docs/penpot/dsn-13-pairing.md` | Wortlaute in §4.6/§5; DSN-10 hat keine Freigabe → Q59 |
| Offene PRs / Migration | `gh pr list --state open` am 2026-12-27: leer; `gh pr view` nicht nötig | 0036 frei |

---

## 9. PR-Body der Plan-Karte (docs-only)

- **Was:** zwei neue Dokumente — `docs/planning/cluster-sync-plan.md` (dieser Plan) und `docs/planning/cluster-sync-questions.md` (Q58–Q61). Kein Code, keine Kanban-Karten, keine Penpot-/Requirement-/Style-Guide-/Roadmap-Änderung.
- **Entscheidungen im Plan:** Replikation in `sb-cluster` (Modul, keine neue Crate/Dependency), Port `sb-ports/src/cluster_replication.rs`, Store-Migration `0036_cluster_replication.sql` (vier Tabellen), Wire-Protokoll `proto 2` mit fünf `Rep*`-Frames und Chunking (`REP_CHUNK_RAW_BYTES = 1900`), HLC-Definition + Vergleichsregel, LWW je `settings`-Spalte, Fahrten append-only, Tombstones, `ClusterStateDto` um `replication` je Peer erweitert, **kein neuer Command**, Backup `format_version` 3 mit `cluster_replication.meta`/`tombstones`.
- **Plan-Cuts:** §6 (u. a. geplante Einträge als Menge, Fahrten-Konflikt = keep local, `proto` 1 → 2, geräte-lokale Settings, kein Tombstone-GC, CLU-23-UI hinter DSN-10, History-Wortwelt unberührt).
- **Offene Fragen (Q58–Q61):** PLT-20-Lesart (§13.2 nur Session-State?), DSN-10-Freigabe für die CLU-23-UI, Tombstone-GC, History-Wort für eine per Cluster angekommene Fahrt.
- **Quellen-URLs:** crates.io/crates/loro, crates.io/crates/automerge, github.com/y-crdt/y-crdt, github.com/loro-dev/loro, github.com/automerge/automerge (nur als geprüfte §13.2-Kandidaten genannt).
- **Gates:** docs-only; GitHub Actions ist das Gate (keine lokale Voll-CI), alle Checks grün einschließlich `coverage (80 % line gate)` und `coverage/coveralls`.
- **follow-up:** keiner in diesem PR (die Kartenschöpfung 2–4 macht der Orchestrator nach der Freigabe; Q58–Q61 stehen in `cluster-sync-questions.md`).

---

## 10. Cluster-Link-Zustand — Link-Owner, replizierte Konfiguration, konvergenter Upload-Zustand (CLU-20 · CLU-21, SYNC-15/16, PLT-05)

**Status:** Plan-Nachtrag v1, 2026-12-29 — die bindenden Operator-Entscheidungen vom 2026-12-29 (§10.1). Gilt ab `origin/main` `00f6ce36` (höchste Migration `0037_ride_discard.sql`, `CURRENT_SCHEMA_VERSION = 37`; **`0038` ist frei**).
**Bezug:** ergänzt den Vertrag aus §4 und **überholt** die Plan-Cuts §6 Punkt 4 (zwei Settings) und Punkt 10 (History-Wortwelt) sowie die Abgrenzung in §1.1/§2 („keine Änderung am Sync-Verhalten") für den Link-Zustand. **Q61 ist mit diesen Entscheidungen beantwortet (§10.10)**; **Q58 = a und Q60 sind am 2026-12-29 ebenfalls beantwortet (§10.12)** — nichts mehr offen.
**Designquelle:** `docs/requirements.md` (SYNC-07 · SYNC-09 · SYNC-15 · SYNC-16 · PLT-05 · CLU-20 · CLU-21) und `docs/style-guide.md`. Penpot ist aus; `docs/penpot/*` bleibt unberührt.

### 10.1 Operator-Entscheidungen (2026-12-29, bindend, Wortlaut)

1. A device that does not hold the Intervals.icu key shows the link as `Connected through cluster` and offers `Connect on this device`, which asks for the key on this device and takes ownership (drops the other connection). The key never travels between devices.
2. Takeover must work while the previous owner device is offline/unreachable. Once that device is reachable again it receives the newer ownership record and drops its key immediately (OS keystore and store), before any further request.
3. The four SYNC-16 switches, the SYNC-15 direction and the field mapping are ordinary replicated last-writer-wins settings, editable on any paired device; only the credential stays with the owner device's keystore.
4. Per-ride upload state and remote ID converge across the cluster — one upload story on every device.
5. Only the key holder talks to Intervals.icu: rides recorded on other devices replicate to the owner and it uploads them; if the owner is offline, a non-owner's ride waits and shows `pending` until the owner is reachable.
6. The read-only destination row names the owner device: `Connected through cluster · <Device name>`, with `Connect on this device` underneath.
7. `trainer_gear_watts` (in the card written `tracker_gear_watts`; the table on `main` is `trainer_gear_watts`, Migration 26) and `source_priority` replicate as ordinary LWW settings too; `remembered_devices` stays device-local (it describes this device's radios). `last_ridden` and `library_seed` stay device-local operational values.
8. SYNC-15 athlete-value proposals are visible on every paired device and can be accepted or declined on any of them; accepting writes the replicated FTP scalar, and the proposal/declined state converges so a declined proposal does not reappear on another device.
9. **Q58 = a (2026-12-29):** store replication stays the CLU-21 delta exchange with HLC/LWW; no CRDT library for the store (`loro` stays session-only).
10. **Q60 = retention-based pruning:** cluster tombstones follow `settings.retention_policy` (`keepForever` never prunes; `months12` / `months6` prune tombstones older than the window); `settings.retention_policy` replicates as an LWW setting. Consequence accepted: a peer offline beyond the window could reintroduce an older deleted ride; `keepForever` default keeps the strict guarantee.
11. **No replaced-value message:** the operator does not want the `FTP 292 W replaced 285 W from Pixel 8` statement; scalar updates just apply. `lastReplaced`, `cluster_replication_replaced` and the reconverged line's replacement sentence become unneeded — their cleanup is a separate implementation card (§10.12).

### 10.2 Was `main` heute hat — und was dieser Schnitt ändert

| Bereich | Stand auf `main` (`00f6ce36`) | Änderung dieses Schnitts |
|---|---|---|
| Entitätsarten | `EntityKind { Ride, Setting, Template, Planned }` (`sb-ports/src/cluster_replication.rs:40`), Wörter `ride\|setting\|template\|planned`; CHECKs in `cluster_replication_meta`/`_tombstones` (0036); `REP_VERSION = 1`; `CURRENT_SCHEMA_VERSION = 37` | zwei Arten mehr: **`Link`** und **`Upload`** (Wörter `link`, `upload`); `REP_VERSION = 2`; Migration `0038_cluster_link_state.sql`, `CURRENT_SCHEMA_VERSION = 38` |
| Setting-Schlüssel | `SETTING_COLUMNS: [&str; 10]` (`sb-adapter-store/src/cluster_replication.rs:55`), `validate_setting_column`, `setting_select`/`read_setting_value`/`write_setting_value` — nur die zehn Spalten der `settings`-Zeile | geschlossene Schlüsselmenge `REPLICATED_SETTING_KEYS` mit den Sync-Konfigurations-Schlüsseln und zwei Tabellen-Arrays (§10.3); dieselbe LWW-Regel wie §4.5 |
| Sync-Konfiguration | `sync_switches` (4 Schalter je Ziel), `sync_athlete_values` (Richtung **und** Proposal), `sync_field_mapping` (8 Felder je Ziel), `source_priority`, `trainer_gear_watts` liegen nur im Store **dieses** Geräts; `sync_credentials` hält `secret_ref`/`last_four`, der Schlüssel liegt im OS-Keystore (`SecretPort`, `statsbiker.sync.<destination>`) | alles davon repliziert als gewöhnliche LWW-Settings (§10.3, §10.5); nur die **Referenz** und der Schlüssel bleiben lokal — die Referenzzeile ist geräte-lokal und wird nie von einem Peer geschrieben |
| Link-Besitz | kein Begriff „Owner": jedes Gerät mit `sync_credentials`-Zeile und Schlüssel lädt hoch; `set_credential` speichert, `disconnect { destination }` löscht Schlüssel + Zeile und stellt die vier Schalter auf off (Q42 = a) | `cluster_link_state` + Art `link`; `set_credential` ist der Connect **und** die Übernahme, `disconnect` schreibt „unowned" (§10.4, §10.6); **kein neuer Command** |
| Upload-Zustand | `sync_queue` + `ride_sync_state` je Gerät; der Runner **jedes** konfigurierten Geräts lädt hoch | nur der Besitzer lädt hoch (§10.7); `ride_sync_state` konvergiert über Art `upload` (§10.4, §10.5); ein Nicht-Besitzer stellt nie eine `sync_queue`-Zeile an |
| Backup | `format_version` 3; §9.2 schließt `cluster_self`/`cluster_peers` und die geräte-lokalen `cluster_replication_cursors`/`_replaced` aus | `cluster_link_state` tritt neben die Cursor-Zeile in §9.2 (§10.8); **kein Formatwechsel**, `format_version` bleibt 3; die konvergierten Werte liegen in Tabellen, die das Dokument schon trägt |

§6 Punkt 4 bleibt für `remembered_devices`, `last_ridden`, `library_seed` in Kraft; `source_priority` und `trainer_gear_watts` replizieren ab diesem Schnitt (Entscheidung 7).

### 10.3 Fixe Vertragsnamen — Entitätsarten, Schlüssel, Nutzlasten

Ports `crates/sb-ports/src/cluster_replication.rs`:

```rust
pub const REP_VERSION: u16 = 2;   // war 1: das Digest-Set wächst um link und upload
pub enum EntityKind { Ride, Setting, Template, Planned, Link, Upload }
// Wörter: ride | setting | template | planned | link | upload
// EntityKind::ALL in dieser Reihenfolge — die RepDigest-Reihenfolge je Abgleich.
```

**Setting-Schlüssel** — eine geschlossene Menge `REPLICATED_SETTING_KEYS` (Konstante in `sb-adapter-store/src/cluster_replication.rs`, neben `SETTING_COLUMNS`); `validate_setting_column` wird zum Resolver `setting_cell(key) -> Option<SettingCell>` und bleibt die einzige Whitelist: ein unbekannter Schlüssel ist ein lauter `PortError::Store` wie heute. `entity_id` (Art `setting`) und Wert:

| `entity_id` | Nutzlast (JSON-Wert) | Spalte / Zeile |
|---|---|---|
| die zehn Spalten aus `SETTING_COLUMNS` (`ftp_w` … `athlete_name`) | wie heute (§4.3) | `settings`, eine Zeile `id = 1` |
| `retention_policy` (**2026-12-29, Q60**) | der Spaltenwert: `"keepForever"` \| `"months12"` \| `"months6"` | `settings.retention_policy`; steuert das Tombstone-Aufräumen auf jedem Gerät (§10.12) |
| `source_priority` | die **ganze** Tabelle als kanonisches JSON-Array, sortiert `metric ASC, rank ASC`: `[{"metric":"power","deviceId":"…","rank":0},…]`; `[]` wenn leer | `source_priority` (alle Zeilen) |
| `trainer_gear_watts` | die **ganze** Tabelle als kanonisches JSON-Array, sortiert `device_id ASC, gear ASC`: `[{"deviceId":"…","gear":0,"watts":…,"updatedAtMs":…},…]`; `[]` wenn leer | `trainer_gear_watts` (alle Zeilen) |
| `sync_switches.<destination>.<switch>` mit `<switch>` ∈ `metadata`, `planned_workouts`, `template_library`, `ride_upload` | `0` oder `1` | `sync_switches.<switch>` der Zielzeile (fehlende Zeile wird angelegt, wie der Schreibpfad heute `INSERT OR IGNORE` nutzt) |
| `sync_athlete_values.<destination>.direction` | `"off"` \| `"download"` \| `"twoWay"` | `sync_athlete_values.direction` |
| `sync_athlete_values.<destination>.proposal` | die Proposal-Zeile als kanonisches JSON-Objekt `{"ftpW":…,"source":"intervals","fetchedAtMs":…,"currentLocalW":…,"remoteUpdatedAtMs":…\|null,"declined":0\|1}` oder `null`, wenn kein Proposal ansteht | `sync_athlete_value_proposals` (eine Zeile je Ziel) |
| `sync_field_mapping.<destination>.<field>` mit `<field>` ∈ `name_source`, `name_enabled`, `description_source`, `description_enabled`, `privacy_source`, `privacy_enabled`, `sport_type_source`, `sport_type_enabled` | Text oder `0`/`1` | `sync_field_mapping.<field>` der Zielzeile |

`<destination>` ist das Literal, das die jeweilige Tabelle selbst in ihrem CHECK führt (Migrationen 30/31/33/34): `intervals`, `strava`, `garmin` für `sync_switches` und `sync_athlete_values`, nur `intervals` und `strava` für `sync_field_mapping`. Garmin ist pull-only — ein Link dort wird geführt und angezeigt, aber nie hochgeladen.

**Link-Record (Art `link`, `entity_id` = Zielliteral, nur `upsert`):**

```json
{"ownerDeviceId":"9c1f0a…","ownerDeviceName":"Laptop","takenAtMs":1798581344000}
```

`ownerDeviceId`/`ownerDeviceName` beide `null` heißt **unowned** (geschrieben von `disconnect`); die HLC steht wie bei jedem Datensatz in `cluster_replication_meta`. `link` kennt **kein `delete`**: „unowned" ist eine Nutzlast, kein Tombstone — ein Tombstone würde jede spätere Übernahme mit `RejectedTombstoned` abweisen. Geschrieben wird der Record von `set_credential` (Übernahme, neue HLC) und von `disconnect` (unowned, neue HLC); der Besitzer frischt ihn mit neuer HLC auf, wenn sich sein Gerätename ändert (`cluster_self.name`).

**Upload-Record (Art `upload`, `entity_id` = `<ride_id>@<destination>`, nur `upsert`):**

```json
{"state":"synced","remoteId":"i123456","uploadedAtEpochMs":1798581344000,"contentHash":"fnv1a64:…"}
```

`state` ∈ den fünf Wörtern von `ride_sync_state` (Migration 21): `queued`, `uploading`, `synced`, `conflict`, `failed`; `remoteId`/`uploadedAtEpochMs` sind beide `null` bis zum ersten erfolgreichen Upload; `contentHash` ist `null`, wenn unbekannt. `<destination>` ist hier `intervals` oder `strava` (die Tabellen 21/23/25/30 führen kein `garmin`). Auch `upload` kennt kein `delete` — eine gelöschte Fahrt trägt ihren `ride`-Tombstone, der jeden Upload-Record derselben `ride_id` mit `RejectedTombstoned` abweist.

**DTO** (`crates/sb-ipc/src/sync_core.rs`, serde camelCase, ts-rs): `SyncDestinationRowDto` bekommt `link: SyncLinkDto` (immer vorhanden):

```jsonc
"link": { "ownerDeviceId": "9c1f…", "ownerDeviceName": "Laptop",
          "connectedThroughCluster": true, "ownedHere": false, "canConnectHere": true }
```

`ownerDeviceId`/`ownerDeviceName` sind `null`, solange kein Link-Record existiert oder er unowned ist. `connectedThroughCluster` = der Record nennt einen **gepaarten** Peer (`cluster_peers.state = 'paired'`), der nicht dieses Gerät ist; `ownedHere` = er nennt dieses Gerät; `canConnectHere` = `!ownedHere`. Die Wortlaute `Connected through cluster · <Device name>` und `Connect on this device` gehören nach `ui/src/copy/strings.ts` (PLT-19), nicht ins DTO. **Kein neuer Command:** `set_credential { destination, key }` ist Connect und Übernahme, `disconnect { destination }` die Freigabe; `sync_status` trägt das neue Feld.

### 10.4 Store — Migration `0038_cluster_link_state.sql` (`PRAGMA user_version` → 38, `CURRENT_SCHEMA_VERSION = 38`)

```sql
-- SQLite kann ein CHECK nicht ändern: beide Tabellen wie in Migration 3 neu
-- aufbauen, Zeilen kopieren, Indexnamen aus 0036 wiederverwenden.
CREATE TABLE cluster_replication_meta_new (
    entity_kind      TEXT    NOT NULL CHECK (entity_kind IN ('ride','setting','template','planned','link','upload')),
    entity_id        TEXT    NOT NULL CHECK (length(trim(entity_id)) > 0),
    hlc_phys_ms      INTEGER NOT NULL CHECK (hlc_phys_ms >= 0),
    hlc_logical      INTEGER NOT NULL CHECK (hlc_logical >= 0),
    origin_device_id TEXT    NOT NULL,
    local_seq        INTEGER NOT NULL CHECK (local_seq >= 1),
    PRIMARY KEY (entity_kind, entity_id)
) STRICT;
INSERT INTO cluster_replication_meta_new SELECT * FROM cluster_replication_meta;
DROP TABLE cluster_replication_meta;
ALTER TABLE cluster_replication_meta_new RENAME TO cluster_replication_meta;
CREATE UNIQUE INDEX cluster_replication_meta_by_seq ON cluster_replication_meta (local_seq);
-- cluster_replication_tombstones: gleicher Neubau mit derselben erweiterten Liste,
-- Indexname cluster_replication_tombstones_by_seq bleibt.

CREATE TABLE cluster_link_state (
    destination       TEXT    PRIMARY KEY CHECK (destination IN ('intervals', 'strava', 'garmin')),
    owner_device_id   TEXT    CHECK (owner_device_id IS NULL OR length(owner_device_id) = 32),
    owner_device_name TEXT    CHECK (owner_device_name IS NULL OR length(trim(owner_device_name)) > 0),
    taken_at_ms       INTEGER NOT NULL CHECK (taken_at_ms >= 0),
    CHECK ((owner_device_id IS NULL) = (owner_device_name IS NULL))
) STRICT;
```

- **Keine neue Tabelle für den Upload-Zustand:** die lokale Heimat der konvergierten Werte ist `ride_sync_state` (Migration 21); `record_for(Upload, …)` baut die Nutzlast aus dieser Zeile, `apply_remote` schreibt in sie. **Konvergieren:** `state`, `remote_id`, `uploaded_at_epoch_ms`, `content_hash`. **Nur lokal** (nie Nutzlast, nie von einem Peer geschrieben): `http_status`, `error_text`, `remote_missing`, `updated_at_ms` (der Apply setzt `updated_at_ms = now_ms`).
- **`seed_missing_meta(device_id)`** bleibt für `ride`/`setting`/`template`/`planned` wie in §4.3 und stempelt zusätzlich die neuen Setting-Schlüssel aus den vorhandenen Zeilen (HLC `(0,0,device_id)`, fortlaufende `local_seq`; fehlende Zeilen erzeugen keinen Record, die Abwesenheit bleibt „Default"). **`link` und `upload` werden nicht generisch gestempelt.** Eine `link`-Zeile entsteht beim Seed nur dort, wo dieses Gerät eine `sync_credentials`-Zeile mit `state = 'saved'` hält: sie nennt **dieses** Gerät als Besitzer (HLC `(0,0,device_id)`) — der vor-clusterzeitliche Uploader ist der erste Besitzer. Halten beide Geräte vor dem Update einen Schlüssel, entscheidet der HLC-Vergleich (kleinere Geräte-ID gewinnt); der Verlierer läuft durch die Verdrängungsreihenfolge (§10.6). Ein Gerät ohne Credential schreibt keine `link`-Zeile.
- `Hello { proto: 2, data: 38, … }`; `REP_VERSION = 2`. Ein Peer mit `rep: 1` wird mit `Refuse { reason: "protocol version" }` abgewiesen (PLT-13, §6 Punkt 3) — beide Geräte brauchen die neue Version.
- `docs/architecture/README.md` (Entitätsarten-Liste, Format-3-Absatz) und `docs/architecture/migrations.md` (Zeile für Migration 38) bekommen ihren Eintrag in derselben PR wie die Migration.
- Löschpfade: eine Fahrt-Löschung entfernt die `ride_sync_state`-Zeile über den bestehenden Pfad; der `ride`-Tombstone macht jeden später eintreffenden `upload`-Record ungültig. `cluster_link_state` wird nie gelöscht. Settings werden weiter nie gelöscht (nur LWW); ein Proposal ohne Wert ist Nutzlast `null`, kein `delete`.

### 10.5 Konvergenzregeln (fix)

- **Link (Art `link`):** LWW auf HLC nach §4.5 (höhere `phys_ms`, dann höherer `logical`, dann **kleinere** Geräte-ID). Ein höherer Record ersetzt `cluster_link_state` roh; ein niedrigerer oder gleicher ist `RejectedStale`. Ein Record, der **dieses** Gerät nennt, ist auf dem Besitzer selbst ein No-op (`RejectedStale`), wenn der lokale Record derselbe ist. Ein Record, der ein **anderes** Gerät nennt, löst die Verdrängungsreihenfolge (§10.6) in derselben Transaktion aus. `link` erzeugt **keine** `cluster_replication_replaced`-Zeile (es gibt keinen „ersetzten lokalen Wert", den der Athlet gemeint hat — der Link ist ein Zustand, keine Eingabe).
- **Konfigurations-Schlüssel (Art `setting`):** dieselbe Regel wie die zehn Spalten in §4.5: höhere HLC gewinnt, der Fremdwert wird **roh** geschrieben und nicht neu gestempelt, ein niedrigerer ist `RejectedStale`. Eine Ersetzungsmeldung entsteht **nicht** (§10.12, 2026-12-29). `local_value_of` liefert den Wert als kanonischen Text (`1`, `0`, `"twoWay"`, JSON-Array). Für `source_priority` und `trainer_gear_watts` ist der Schlüssel die **ganze Tabelle** — ein Bearbeiten auf einem Gerät und ein anderes Bearbeiten auf einem zweiten Gerät konvergieren auf die Tabelle des höheren HLC (eine Änderung verliert, kein Dialog); das ist der bewusste Zuschnitt „gewöhnliche LWW-Settings" und kein Zeilen-Merge.
- **Upload (Art `upload`):** LWW auf HLC je `(ride_id, destination)` mit derselben Vergleichsregel; der Apply schreibt die vier konvergierenden Spalten von `ride_sync_state` (§10.4) und lässt die lokalen Versuchs-Spalten stehen. **Nur der Besitzer schreibt Upload-Records** (§10.7); ein Nicht-Besitzer stempelt nie eine lokale `upload`-Meta-Zeile, also konkurriert keine lokale Zeile, und ein ankommender Record ersetzt die konvergierenden Spalten ohne Rücksicht auf eine Altzeile. Ein Record zu einer Fahrt mit `ride`-Tombstone ist `RejectedTombstoned`. Ein verteilter Record (`origin_device_id` = fremd) wird an Dritte weitergereicht wie jeder andere Record.
- **Kein neuer Konfliktpfad:** `decide_apply`/`decide_delete` in `sb-ports/src/cluster_replication.rs` bleiben die eine Entscheidung; die neuen Arten kennen nur `upsert` (kein `delete`), also bleibt `decide_delete` unberührt.

### 10.6 Anwendungsreihenfolge auf dem verdrängten Gerät (fix)

Ein Gerät wurde übernommen, während es offline war; es erfährt es beim Rejoin nur über den `link`-Record. Die Reihenfolge ist Teil des Vertrags, nicht der Implementierung überlassen:

1. **Ein Commit:** `apply_remote` des `link`-Records, der ein anderes Gerät nennt, schreibt in **einer** Transaktion: `cluster_link_state` (den neuen Record), `DELETE FROM sync_credentials WHERE destination = ?`, `DELETE FROM sync_queue WHERE destination = ?`. Jede Fahrt, jede `ride_sync_state`-Zeile, jeder `sync_audit_log`-Eintrag und jede Einstellung bleibt.
2. **Schlüssel sofort löschen:** die Engine ruft unmittelbar nach diesem Commit `SecretPort::delete(secret_ref)` für das Ziel (`statsbiker.sync.<destination>`), **bevor** sie irgendeinen weiteren Record oder irgendeine Anfrage bearbeitet. Ein Fehler beim Löschen ist laut und bricht den Abgleich ab (der Cursor bleibt stehen; der nächste Lauf wiederholt es) — nie ein „weiter machen".
3. **Ein Tor vor jeder Anfrage:** `link_owner_or_refuse(destination)` läuft vor jedem Request an das Ziel (Upload-Versuch, Download von Plan/Template, Athletenwert-Abgleich, Remote-Check): es liest `cluster_link_state` und prüft `owner_device_id == eigene Geräte-ID` **und** die Existenz der `sync_credentials`-Zeile. Schlägt es fehl, wird **keine** Anfrage gesendet und der Runner dieses Ziels beendet.
4. **Start-Abgleich `reconcile_link_ownership()`** läuft einmal je Start nach `ensure_device_identity`, vor dem ersten Tick des Sync-Runners, und nach jedem angewendeten `link`-Record: für jedes Ziel, dessen Record ein anderes Gerät nennt **oder** unowned ist, gilt — liegt eine `sync_credentials`-Zeile oder ein Keystore-Eintrag vor, wird zuerst der Schlüssel gelöscht (`SecretPort::delete`), dann die Zeile, dann die `sync_queue`-Zeilen. Idempotent. Das ist der Pfad für die Offline-Übernahme **und** für eine restaurierte Gerätekopie (§10.8).
5. **Absturzfenster:** das Löschen des Schlüssels ist idempotent; ein Absturz zwischen Commit und Keystore-Löschen wird von (4) beim nächsten Start geheilt — weiterhin vor der ersten Anfrage. Ein Absturz vor dem Commit lässt den alten Zustand vollständig stehen; der Record wird beim nächsten `Accepted` ab dem Cursor erneut angewendet.

### 10.7 Nur der Schlüsselhalter spricht mit dem Ziel (fix)

- **Owner-only-Uploader:** der Upload-Runner eines Ziels läuft nur, wenn `cluster_link_state.owner_device_id == eigene Geräte-ID`. Ein Nicht-Besitzer stellt keine `sync_queue`-Zeile an, sendet keine Anfrage und schreibt keinen Upload-Record.
- **Peer-Fahrten in die Queue des Besitzers:** der Besitzer stellt eine `sync_queue`-Zeile an, sobald eine Fahrt in seinem Store vorliegt (lokal beendet oder von einem Peer angewendet), ein Link-Record besteht, der **ihn** als Besitzer nennt, und der konvergierte `sync_switches.<destination>.ride_upload`-Schalter `1` ist — und kein konvergierter Upload-Record `synced` für `(ride, destination)` existiert. Zusätzlich beim Besitzerwechsel (`link` nennt dieses Gerät) und beim Einschalten von `ride_upload`: dieselbe Schleife über alle gespeicherten Fahrten, idempotent je `(ride, destination)` (ein vorhandener Queue-Eintrag wird nicht doppelt angelegt). Ist `ride_upload` aus, wird nichts eingestellt — kein Versuch, keine Queue-Zeile (SYNC-16).
- **Durchsetzung auf dem Besitzer:** jede Entscheidung liest die konvergierten Werte aus dem eigenen Store (der Besitzer hat sie durch LWW angewendet): `ride_upload` aus → null Upload-Versuche; `metadata` aus → kein Metadaten-Push; `planned_workouts` aus → kein Download; `template_library` aus → kein Download; `direction = off` → keine Athletenwert-Anfrage; `sync_field_mapping.<destination>.*` → die Feldzuordnung des Uploads. Ein auf einem Nicht-Besitzer geänderter Schalter wirkt also, sobald der Besitzer ihn angewendet hat.
- **Idempotenz (SYNC-03):** eine Übernahme lädt nicht doppelt. Upload-Records des alten Besitzers replizieren mit den Fahrten; fehlt einem Record, lädt der neue Besitzer unter demselben stabilen `external_id` (SYNC-01/SYNC-03) — eine bereits am Ziel bekannte Fahrt antwortet „already synced" mit derselben Remote-ID, es entsteht keine zweite Aktivität.
- **Besitzer offline:** ein Record eines Nicht-Besitzers liegt beim Besitzer nicht vor (er ist nicht erreichbar) → der Nicht-Besitzer zeigt `pending`; nichts lädt lokal hoch. Sobald der Besitzer erreichbar ist, wendet er die Fahrt an, lädt einmal hoch und der Upload-Record repliziert auf alle Geräte.
- **Beide Richtungen der Anzeige:** der Nicht-Besitzer liest den konvergierten Upload-Record (`ride_sync_state` nach Apply) und den Link-Record; die Zielzeile zeigt `Connected through cluster · <Device name>` und `Connect on this device` (Entscheidung 6), die History-Wortwelt folgt dem konvergierten Zustand (§10.10).

### 10.8 Backup-Regel (`docs/architecture/full-store-export.md` §9.2, Format bleibt 3)

- **`cluster_link_state` tritt in die §9.2-Ausschlussregel ein**, neben `cluster_replication_cursors`, mit demselben Grund: der Record nennt eine **Geräte-ID**; eine restaurierte Kopie ist ein neues Gerät mit leerer Trust-Liste und darf keinen Besitz erben (der Cursor-Satz gilt wörtlich — „its cursors would name peers it does not have"). Der Satz in §9.2 bekommt die Tabelle in **demselben Commit wie Migration 0038** (§9.2-Regel: „A new table is added to the document (or to this exclusion rule) in the same commit that creates it").
- **Kein Formatwechsel:** die konvergierten Upload-Werte liegen in `ride_sync_state` (§7.3, Format 2), die Konfigurations-Schlüssel in `settings`, `sync_switches`, `sync_field_mapping`, `sync_athlete_values`, `sync_athlete_value_proposals`, `source_priority`, `trainer_gear_watts` (alle im Dokument, §4 / §7.1 / §7.9 / §7.12 / §7.13), die HLCs in `cluster_replication_meta` (§7.14, Format 3). `format_version` bleibt **3**; Writer und Reader bleiben unverändert; ein Format-3-Dokument trägt keine `cluster_link_state`-Sektion.
- **Was ein Restore bedeutet:** die Kopie startet **unowned** (kein `cluster_link_state`). Die restaurierte `sync_credentials`-Referenz und ein auf derselben Maschine noch vorhandener Keystore-Schlüssel werden beim Start von `reconcile_link_ownership()` (§10.6 Punkt 4) gelöscht, **bevor** eine Anfrage fällt: §9.3 gilt für eine restaurierte Kopie verschärft — die Referenz wird entfernt, nicht nur verweigert, weil der Record, der dieses Gerät als Besitzer nennt, nicht existiert. Der Athlet gibt den Schlüssel mit `Connect on this device` neu ein; `set_credential` schreibt die Zeile und einen Link-Record, der dieses Gerät nennt (Übernahme).
- **Der Schlüssel selbst** ist und bleibt nie im Dokument (§9.2/§9.3).

### 10.9 Testplan

**Store (`crates/sb-adapter-store/tests/cluster_replication.rs`):** Migration 0038 auf einer 0037-DB (beide CHECK-Tabellen nehmen die sechs Wörter, Zeilen und `local_seq` erhalten, `CURRENT_SCHEMA_VERSION == 38`, `PRAGMA user_version == 38`); `cluster_link_state`-CRUD und CHECKs; ein Konfigurations-Schlüssel mit LWW (höhere HLC gewinnt, roher Wert, `RejectedStale`); ein `link`-Record, der ein anderes Gerät nennt, löscht `sync_credentials`-Zeile **und** `sync_queue`-Zeilen in derselben Transaktion und lässt Fahrten, `ride_sync_state` und Audit-Log unberührt; `seed_missing_meta` stempelt die Konfigurations-Schlüssel und genau eine `link`-Zeile für ein Gerät mit `saved`-Credential (und keine für ein Gerät ohne); `reconcile_link_ownership` löscht Schlüssel, Zeile und Queue; ein `upload`-Record zu einer gelöschten Fahrt ist `RejectedTombstoned`; eine Format-3-Dump-Runde ohne `cluster_link_state` und ohne Schlüssel, Restore → Start unowned.

**Zwei Knoten (`crates/sb-cluster/tests/two_nodes.rs`, Loopback, `FakeSecrets` mit Aufzeichnung, Fake-Ziel mit Zähler):**

1. **Übernahme während der alte Besitzer offline ist, dann Rejoin → Schlüssel vor jeder Anfrage gelöscht:** A besitzt (`set_credential`), A+B paaren und gleichen ab; Kanal zu B; B macht `set_credential` (Übernahme, `link` nennt B); Kanal auf → A wendet den Record an: `FakeSecrets.delete("statsbiker.sync.intervals")` ist aufgezeichnet **vor** jedem weiteren `read`/jeder Anfrage nach dem Apply, die `sync_credentials`-Zeile ist weg, die `sync_queue`-Zeile weg; der Anfragenzähler des Ziels bleibt für A bei null, die Fahrten auf A sind vollständig.
2. **Konfigurations-Änderung auf dem Nicht-Besitzer konvergiert zum Besitzer und wird durchgesetzt:** B (Nicht-Besitzer) stellt `sync_switches.intervals.ride_upload` auf `0` (und in einem zweiten Fall die `direction` auf `twoWay`) → A wendet den Wert an; A macht null Upload-Versuche (bzw. den Push); ein späterer Wert mit höherer HLC gewinnt wieder.
3. **Eine Fahrt lädt einmal, beide zeigen denselben Zustand:** B nimmt eine Fahrt auf, A ist Besitzer und online → die Fahrt repliziert zu A, A stellt **eine** Queue-Zeile an, lädt **einmal** (Zähler = 1, `external_id` der Fahrt), der Upload-Record repliziert zurück → beide Stores haben `ride_sync_state.state = synced` mit derselben `remote_id`; B hat keine `sync_queue`-Zeile.
4. **Besitzer offline:** B nimmt eine Fahrt auf, A ist offline → beide zeigen `pending`, kein Upload-Versuch irgendwo; A kommt zurück → einmal hochgeladen, beide `synced`.
5. **`local only`, wo kein Ziel die Fahrt hält:** Ziel ohne Link-Record (oder `ride_upload` aus) → die Fahrt liest auf beiden Knoten `local only`.
6. **Übernahme lädt nicht doppelt:** A lud die Fahrt hoch; B übernimmt, während A offline ist; A rejoint, löscht den Schlüssel; B stellt die Queue-Zeile an und lädt unter demselben `external_id` — das Fake-Ziel antwortet „already synced" mit derselben Remote-ID, eine Fern-Aktivität.
7. **Zwei vor-clusterzeitliche Schlüssel:** beide Geräte haben vor dem Update einen Schlüssel → beide Seed-`link`-Records mit HLC `(0,0,eigene ID)`; die kleinere Geräte-ID gewinnt, der Verlierer löscht Schlüssel und Zeile und lädt nichts hoch.
8. **SYNC-15 über zwei Knoten:** Proposal auf A geladen, repliziert zu B; auf B abgelehnt → konvergiert, A zeigt `declined` und bietet es nicht erneut an; ein neues Proposal auf B angenommen schreibt `ftp_w` auf beiden.

**Gates:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p sb-cluster -p sb-ports -p sb-app -p sb-adapter-store -p sb-ipc`, `cargo llvm-cov`-Floor ≥ 80 % Linien, `scripts/check-architecture.sh` (+ `--self-test`), `scripts/check-licences.py`, `scripts/check-command-registry.py` (kein neuer Command), `scripts/export-openproject.py --check`, `cargo run -p sb-ipc --example export_ts` byte-gleich; Golden-JSON für `SyncLinkDto` in `crates/sb-ipc/tests/sync_core_json.rs` und die bestehenden Fixture-Sätze der UI um `link` ergänzt (Datenpflege, keine Screen-Änderung).

### 10.10 Q61 — beantwortet (2026-12-29)

Die Entscheidungen 4 und 5 beantworten **Q61** (in [`cluster-sync-questions.md`](cluster-sync-questions.md) als `Answer (2026-12-29)` festgehalten): der Upload-Zustand ist **ein clusterweiter Zustand**. Die History liest die konvergierte Zeile aus `ride_sync_state` (vom Besitzer geschrieben, auf jedes Gerät angewendet) — Zustandswort und Remote-ID sind auf allen gepaarten Geräten gleich; **eine Fahrt, die kein Ziel hält, liest `local only`**; besteht ein Link-Record mit `ride_upload` an und ist der Upload noch nicht geschehen, liest sie `pending` — auch auf einem Gerät ohne Schlüssel. Die Wortwelt der History bleibt damit die aus PLT-05 (`local only`, `pending`, `synced`, `not synced`); es kommt kein neues Wort dazu und §6 Punkt 10 ist für die Link-Fälle überholt. Q58 und Q60 sind am 2026-12-29 ebenfalls beantwortet (§10.12).

### 10.11 Plan-Cuts dieses Schnitts und Karten

1. **Kein neues Crate, keine neue Dependency, kein neuer Command** — `sb-ports`/`sb-app`/`sb-adapter-store`/`sb-cluster` behalten ihre externen Listen (`SecretPort` und `SyncDestination` sind vorhanden), `set_credential` und `disconnect` werden erweitert.
2. **`source_priority` und `trainer_gear_watts` als ganze Tabelle je Schlüssel** (ein LWW-Record pro Tabelle): eine gleichzeitige Änderung auf zwei Geräten konvergiert auf die Tabelle des höheren HLC; kein Zeilen-Merge, kein Dialog, **keine Ersetzungsmeldung** (§10.12).
3. **`link` und `upload` kennen kein `delete`** — „unowned" und „gelöschte Fahrt" sind Nutzlast bzw. `ride`-Tombstone.
4. **Format bleibt 3**; `cluster_link_state` ist eine §9.2-Ausschlusszeile, keine neue Export-Sektion (§10.8).
5. **Garmin (pull-only) wird nicht Uploader** — der Link-Record wird geführt und angezeigt, aber nur `intervals`/`strava` haben `sync_queue`/`ride_sync_state`.
6. **Diese Karte ist docs-only.** Die Umsetzung ist die BE-Karte (`crates/sb-cluster/src/{replication.rs,service.rs}`, `crates/sb-ports/src/cluster_replication.rs`, `crates/sb-adapter-store/src/cluster_replication.rs` + Migration 0038, `crates/sb-app/src/{sync_credential,sync_settings,sync_run,sync_upload,cluster_replication}.rs`, `crates/sb-ipc/src/sync_core.rs` + `ui/src/ipc.generated.ts`, `docs/architecture/{README.md,migrations.md}`, `docs/architecture/full-store-export.md` §9.2); die **UI** (Zielzeile `Connected through cluster · <Device name>` mit `Connect on this device`, `SyncLinkDto`, Strings, Fixtures, DOM-Tests) ist eine eigene Karte und liest §10.3 und §10.10. `docs/penpot/*` bleibt unberührt.

## 10.12 Operator-Entscheidungen 2026-12-29, zweiter Teil — Q58, Q60, keine Ersetzungsmeldung

Die Antworten des Operators vom 2026-12-29 nach dem ersten Nachtrag (§10.1), bindend:

1. **Q58 = a** — die Speicher-Replikation bleibt der CLU-21-Delta-Austausch mit HLC/LWW; keine CRDT-Bibliothek für den Store (`loro` bleibt Session-only, Q62 = a).
2. **Q60 = retention-based pruning** — Cluster-Tombstones folgen `settings.retention_policy`: `keepForever` löscht nie; `months12` / `months6` löschen Tombstones, die älter als das Fenster sind. `settings.retention_policy` repliziert dafür als gewöhnliches LWW-Setting (§10.3, Schlüssel `retention_policy`), damit jedes gepaarte Gerät auf demselben Fenster aufräumt. Das Aufräumen läuft als periodischer Lauf im Replikationsmodul über `cluster_replication_tombstones` (`deleted_at_ms`). Akzeptierte Folge: ein Peer, der länger als das Fenster offline war, kann eine ältere gelöschte Fahrt wieder mitbringen; der Default `keepForever` hält die strenge Garantie „eine gelöschte Fahrt kehrt nicht zurück“. §6 Punkt 5 und die Risikozeile §7.2 sind überholt.
3. **Keine Ersetzungsmeldung** — der Operator will den Satz `FTP 292 W replaced 285 W from Pixel 8` nicht; ein Skalar-Update wird still angewendet. Damit werden die ausgelieferten Teile **unnötig**: das DTO-Feld `lastReplaced` (`ClusterReplacedValueDto` in `crates/sb-ipc/src/cluster.rs` / `ui/src/ipc.generated.ts`), die Tabelle `cluster_replication_replaced` (Migration 0036), die Use-Case-Wortlogik `lastReplaced` und der Ersetzungssatz im `reconverged`-Kopf (`reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8`). **Ihre Entfernung ist eine eigene Implementierungskarte** (DTO neu generieren, Golden-JSON, Tabelle per Migration entfernen oder stilllegen laut `docs/architecture/full-store-export.md` §9.2, Strings und Fixtures der UI); bis dahin bleiben die Teile ungenutzt stehen. Ob ein nackter `reconverged … ago`-Kopf bleibt oder verschwindet, ist ein UI-Detail dieser Aufräum-Karte. §2 Punkt 3/5, §3 CLU-21, §4.1/§4.2/§4.3/§4.6, §5, §6 Punkt 5, §7.2 und §10.5 sind überholt; die bestehenden DTO-/Store-Namen in §4 bleiben als Vertrag stehen, wo sie nicht `lastReplaced`/`replaced` betreffen.
4. **Replizierte Settings unverändert zu §10.1 Punkt 7 und 8:** `trainer_gear_watts`, `source_priority` und jetzt `retention_policy` replizieren als gewöhnliche LWW-Settings; `remembered_devices`, `last_ridden` und `library_seed` bleiben geräte-lokal. SYNC-15-Proposals (und ihr `declined`-Zustand) konvergieren über die Cluster-Geräte; Annehmen schreibt den replizierten FTP-Skalar.
5. **Frozen record (siehe Session-Plan §9):** `docs/penpot/dsn-10-cluster.md` bleibt unberührt; die Superseded-Liste führt der Session-Plan (`cluster-session-plan.md` §9) für die Session-Frames und §10.12 für die Ersetzungszeile im `reconverged`-Frame.
