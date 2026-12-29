# Cluster-Sync-MVP — Gerätemanagement im LAN (Discovery, Pairing, Verbindung)

**Status:** Plan v1, 2026-12-27 — Quelle für die Karten 2–5 (Kern, UI, Shell+Android, Release).
**Abhängigkeiten:** `main` at `341ab88` (Release **v0.1.21** ist draußen, BE-87 gemergt; Store endet bei Migration 0034).
**Zieltermin:** 2026-12-28 — Oberfläche für Gerätemanagement im Cluster auf Linux-Laptop und Android, ein Release mit Linux-Assets und signiertem APK.
**Designquelle:** `docs/penpot/dsn-10-cluster.md`, `docs/penpot/dsn-13-pairing.md` (Penpot ist seit 2026-12-20 aus; `docs/penpot/*.md` ist geschriebene, read-only Quelle) + die vorhandenen Screens.
**Nicht in diesem Plan:** Code, Kanban-Karten, Penpot-Aufrufe, Änderungen an `docs/requirements.md`, `docs/style-guide.md` oder der Roadmap. Wo Plan und Requirement abweichen, gilt das Requirement; die Abweichung steht hier als MVP-Cut (§4.6) und nicht als Requirement-Änderung.

Operator-Wortlaut (2026-12-27, maßgeblich): „Wir sollten uns auf einen MVP-ansatz beschränken. Bringe bis morgen eine Oberfläche für das Gerätemanagement im Cluster raus. Ich installiere das neuste Release auf einem Laptop und einem Android device. Die Gräte müssen sich beide im LAN finden und entsprechend miteinander verbinden lassen. Für das Design orientierst du dich an vorhandenen Screens und den Design-Decisions.“

---

## 1. Ausgangslage auf `main`

| Bereich | Stand auf `main` (`341ab88`) | Lücke, die der MVP schließt |
|---|---|---|
| Crate-Graph | `crates/` = domain, ports, app, testkit, ipc, adapter (store, secret, sync, ble, sim, export, android), `sb-shell-core`. **`sb-cluster` existiert nicht** (project-structure: L3, „planned W6 — openraft + CRDT + mDNS behind ports“; architecture/README: „not in the graph yet“, W6) | neue Crate `crates/sb-cluster` (L3) + Tabellenzeile in `scripts/arch-rules.py` und `docs/architecture/README.md` |
| `sb-ports` | kein Cluster-Port (`crates/sb-ports/src/`: `clock, secret, schema, store_export, store_restore, sync, …`); Ports sind **synchron** (ADR-0005), `serde`/`tokio`/`std::net` in `sb-ports` gebannt | `crates/sb-ports/src/cluster.rs` |
| `sb-app` | kein Cluster-Use-Case; `serde`, `tokio`, `std::net` gebannt | `crates/sb-app/src/cluster.rs` |
| Adapter | `sb-adapter-store` endet bei **Migration 0034** (letzte: `0034_athlete_values.sql`); `sb-adapter-android` hinter `cfg(target_os = "android")` (Probe, Recording, Screen-awake, Radio-Signal); `sb-adapter-secret` = OS-Keystore hinter `SecretPort` (`availability/store/read/delete`) | Migration `0035_cluster_devices.sql` + `crates/sb-adapter-store/src/cluster.rs`; Android-Discovery-Bridge |
| Architecture-Regeln | R5 bannt `std::net`, `TcpStream` in **jeder** Crate außer `sb-adapter-sync` und `sb-testkit` (D-V4-15); R7 verlangt jede Crate in `TABLE`; `--self-test` prüft die Banned-Token-Tafel; `arch-rules.py --check-docs` prüft `docs/architecture/README.md` gegen `TABLE` | Karte 2 erweitert `TABLE` + die D-V4-15-Ausnahme + das `--self-test`-Audit um `sb-cluster` |
| TLS/Krypto im Lockfile | `rustls` 0.23.49 + `aws-lc-rs` 1.20.0 + `ring` 0.17.14 (über `ureq` 3.6, Default-Stack „rustls 0.23 + aws-lc-rs“), `sha2` 0.10.9, `hkdf` 0.13, `hmac` 0.13, `getrandom` 0.2/0.3/0.4, `tokio` 1.54.2, `serde`/`serde_json`. **Kein** mDNS-, Zertifikats-, PAKE-Crate | neue, exakt gepinnte Direkt-Deps: `mdns-sd`, `rcgen`, `spake2` (§5.3) |
| Storage-Backup | `docs/architecture/full-store-export.md` §9.2 kennt zwei Exclusions (`schema_history`/`setup_state`/Backup-Metadaten; OS-Keystore); §9.2: „Every other table of the schema maps onto exactly one place in the document … A new table is added to the document (or to this exclusion rule) in the same commit that creates it“ | Cluster-Tabellen sind **geräte-lokal**: Exclusion in §9.2 in Karte 2, `format_version` bleibt 2 |
| Android | `AndroidManifest.xml`: `INTERNET`, `BLUETOOTH_SCAN/CONNECT/BLUETOOTH/BLUETOOTH_ADMIN`, `ACCESS_FINE_LOCATION`, `POST_NOTIFICATIONS`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_CONNECTED_DEVICE`, `WAKE_LOCK`; **keine** NSD-/Multicast-Freigabe (`CHANGE_WIFI_MULTICAST_STATE` fehlt); Kotlin-Objekte `Probe`, `RideRecordingService`, `Radio`, angehängt in `MainActivity.onCreate` | Manifest-Freigabe + `ClusterDiscovery.kt` in Karte 4 |
| UI | Routen `home … settings, rideStart, freeRideStart, pair, devices, sync, audit, diagnostics, errorReports, setup`; Settings hat Karten für Devices und Sync, **keinen Cluster-Einstieg**; Contract-Komponenten `ClusterBlock`, `ClusterRowWide`, `ClusterRowPhone` stehen in `scripts/component-coverage-baseline.json` als **pending** („UI module lands with its screen card“); `ui/e2e/layout.ts` trägt `SIX_WIDTHS = [390, 600, 768, 1200, 1440, 1920]` und `assertRouteAtSixWidths` | Karte 3 |
| Gates | `scripts/check-command-registry.py` (jeder `#[tauri::command]` in `sb-shell-core/src/commands.rs` muss in `generate_handler!` stehen), `check-licences.py` (Lockfile-Inventar + §13-Kandidaten), `check-component-coverage.py`, `check-tokens.py`, GitHub Actions als Gate | Karten 2–4 halten diese Gates grün |

**Kurzform:** es gibt heute keinen Cluster-Code, keinen Cluster-Port, keinen Cluster-Store, keinen Cluster-Einstieg und keine Android-NSD-Freigabe. DSN-10 und DSN-13 sind die einzige geschriebene Designquelle (sie beschreiben Quorum/Leases/Replikation, die der MVP nicht baut — §4.6).

---

## 2. MVP-Umfang (Lieferung bis 2026-12-28)

**Im MVP:**

1. **Geräteidentität** — beim ersten Start erzeugt jedes Gerät eine langlebige Identität: Geräte-ID (128 bit, hex), Kurz-ID (4 Hex, wie `id 8f3c`), Name (Gerätename, editierbar nicht nötig im MVP), Plattform (`laptop`/`phone`), selbstsigniertes Zertifikat (Ed25519 oder ECDSA P-256, 10 Jahre) + privater Schlüssel im OS-Keystore hinter `SecretPort`.
2. **mDNS/DNS-SD-Discovery im WLAN** — Advertise und Query desselben Dienstes; Linux `mdns-sd`, Android Plattform-NSD (`NsdManager`) über Kotlin-Bridge; Service-Typ `_statsbiker._tcp.local.`.
3. **Pairing/Trust per sechsstelligem Code** — aufnehmendes Gerät zeigt den Code, beitretendes Gerät gibt ihn ein; PAKE (`spake2`) bindet den Code an den TLS-Kanal; beide Seiten pinnen den Zertifikats-Fingerprint des anderen; Code rollt alle 30 s, ist 120 s gültig, 5 Fehlversuche invalidieren ihn.
4. **LAN-Verbindung zwischen gepaarten Geräten** — TCP mit gegenseitigem TLS und Pin-Prüfung; gepaarte Geräte verbinden sich ohne Code (`cluster_connect` / automatisch nach Discovery); Unpaired wird mit Grund abgelehnt.
5. **Cluster-Gerätemanagement-Oberfläche** auf Laptop (Linux, wide) und Android (kompakt): Routenname `cluster`, Abschnitte `THIS DEVICE`, `NEARBY`, `PAIRED DEVICES`, `REFUSED`, `WHAT TRUST MEANS`.
6. **Einstieg aus Settings** als `SettingsCard` in beiden Breiten (Action `openCluster`, Route `cluster`).
7. **Ein Release** (v0.1.22) mit Linux-Assets (tar.gz + AppImage, je `.sha256`) und signiertem Android-APK.

**Explizit außerhalb des MVP (nicht in Karten 2–5):**

- QR-Kamera-Scan (PLT-07 Kamera-Zweig) — als Abweichung notiert (§4.6).
- Ride-/Settings-Replikation (CLU-20, CLU-21, CLU-23), Sync-Kanal mit Datensätzen, Snapshot/Joiner, spezifische Konflikte.
- Session-Rollen, Quorum, Leases, Fencing, Election, Link-Scores, CRDT, Raft (CLU-03…CLU-19, CLU-04).
- Windows/TV-Ziele, Server, `apps/node`, Pairing-Request-Notice-Rail (CLU-12-Pairing-Notice), Ride-seitige Zustände (Read-only-Spiegel, Take-over, Failover).

---

## 3. Requirement-Mapping mit MVP-Akzeptanzen

Das Requirement bleibt Autorität. Wo der MVP einen Teil nicht liefert, steht das unter „MVP-Cut“ und in §4.6 — nicht als Requirement-Änderung.

### CLU-01 — Discovery im WLAN (should)

**Akzeptanz im MVP:**
- Ein Gerät, das im selben WLAN `_statsbiker._tcp.local.` advertised, erscheint **≤ 3 s** nach Beginn des Advertise in `NEARBY` (gemessen mit injizierbarer Uhr/Fake-Timer im Unit-Test, echt auf Gerät in der Operator-Checkliste §6.4).
- Ein Gerät, das aufhört zu advertisen, verlässt die Liste **≤ 3 s** nach dem letzten Advertise (TXT-TTL/expiry: `mdns-sd`-Expiry; Android NSD `onServiceLost` + Eigentimer 3 s).
- Jede Zeile nennt: Geräte-ID als Kurz-ID (`id 8f3c`), Name, Plattform (`laptop`/`phone`), Linkklasse (`wired`/`wifi`/`unknown`).
- Discovery braucht **keinen Server und kein Internet**: kein ausgehender Request, kein DNS-Lookup; der Dienst wird nur lokal über Multicast (5353/udp) und Loopback-freie LAN-Adressen gefunden.
- **MVP-Cut:** `session role`, veröffentlichte Peripherien, Link-Scores und Controller-Felder von CLU-01 sind leer/zurückgestellt (keine Peripherie im MVP, keine Rolle ohne Session). Die Zeile trägt statt dessen Trust-Zustand (`paired`, `connected`).

### CLU-02 — Trust-Schritt (should)

**Akzeptanz im MVP:**
- Sechsstelliger Code (`d d d d d d`, Anzeige gruppiert z. B. `418 907`) nur auf dem **aufnehmenden** Gerät (`cluster_start_pairing()`), **120 s gültig**, **rollt alle 30 s** (Wortlaut DSN-13: `rolls every 30 s · valid 120 s`). Akzeptiert werden der aktuell gezeigte und die drei vorherigen 30-s-Codes (zusammen 120 s Fenster).
- **5 Fehlversuche** gegen die laufende Pairing-Sitzung invalidieren sie (`code cancelled`); danach ist nur ein neuer `cluster_start_pairing()` möglich.
- **Beide Seiten pinnen** den öffentlichen Schlüssel des anderen (SHA-256 des Zertifikats, hex) — gespeichert in `cluster_peers`.
- **Gepaarte Geräte rejoinen ohne Code**: Discovery + Pin-Prüfung genügt, `cluster_connect { deviceId }` oder automatischer Reconnect nach Discovery.
- **Unpaired wird mit Grund abgelehnt**: `not in the trust list` (Zweig ohne aktive Pairing-Sitzung oder falscher Pin), `code expired`, `code cancelled`, `protocol version`, `data version`.
- **Entfernen aus der Trust-Liste wirkt ≤ 2 s**: `cluster_unpair { deviceId }` löscht die Zeile, sendet `Refuse { reason: "not in the trust list" }` auf der offenen Sitzung und schließt sie; die Gegenseite markiert den Peer als `refused` und trennt ≤ 2 s.
- **Entfernen ist kein Remote-Wipe**: die Gegenseite behält ihren Store und ihre Fahrten; nur die Trust-Zeile wechselt auf `refused`.
- **MVP-Cut:** „is never admitted into a running session“ ist im MVP gegenstandslos, weil es keine Session gibt; die Regel greift beim Sync-Kanal (PLT-08/CLU-22, §3 PLT-08).

### PLT-07 — Pairing ohne Account/Server (must)

- Kein Account, kein Login, kein Server: Pairing läuft direkt Gerät-zu-Gerät im LAN.
- **MVP-Cut (Abweichung, notiert):** der MVP nutzt **nur** den sechsstelligen Code. PLT-07 verlangt „a QR code when a camera is available, otherwise a six-digit code that rolls“; der QR-Zweig wird nicht gebaut (keine Kamera-Berechtigung, kein QR-Renderer, kein Scanner) und in §4.6 als Abweichung geführt. Der Code-Zweig erfüllt das Requirement für Geräte ohne Kamera-Pfad; die Kamera-Abweichung bleibt offen für eine Folgekarte.
- „Pairing grants trust; unpairing revokes it and stops replication“: im MVP stoppt Unpair die Verbindung/den Trust (Replikation existiert noch nicht).

### PLT-08 / CLU-22 — nur gepaarte Geräte (must)

- Der TCP-Listener akzeptiert einen Peer **erst** nach bestandenem Trust (Pin-Treffer oder erfolgreichem PAKE); ein ungepaarter Peer erhält `Refuse { reason }` auf der Hello-Nachricht und die Verbindung wird geschlossen, **bevor** irgendeine Anwendungsschicht-Nachricht außer `Hello`/`Refuse` gesendet wird.
- Im MVP bewegt sich **kein Datensatz**: der Kanal ist auf Trust-Handshake und Keepalive beschränkt; die DTOs tragen nur Trust-/Verbindungszustand.
- `cluster_unpair` trennt sofort; die Gegenseite wird abgelehnt, nicht still weiterbedient.
- Die Gegenseite behält ihre Kopie (kein Remote-Wipe).

### PLT-13 — inkompatible Version (should)

- Handshake-`Hello` trägt `proto` (Wire-Protokoll, MVP `1`) und `data` (Store-Schema-Version = `CURRENT_SCHEMA_VERSION`, nach Migration 0035 = `35`).
- Mismatch → `Refuse { reason: "protocol version" | "data version" }`, kein Schreibzugriff, kein Store-Zugriff; der lokale Store bleibt unbenutzt/unverändert nutzbar.
- Oberfläche: `NoticeDialog` mit Titel `Cannot join — data version` (bzw. `— protocol version`), Text `This device runs data version 35; <Gerät> reads 34 and will not merge it. Neither is changed.`, Fußzeile `Nothing was written · your store stays usable`, ein `Close` (DSN-13). Die `REFUSED`-Zeile trägt denselben Grund.

### PLT-20 / §13.3 — gepflegte Discovery (must)

- Kein handgeschriebener mDNS-Parser: Linux nutzt `mdns-sd`, Android die Plattform-NSD (`NsdManager`) hinter demselben Port. Beide sind in §13.3 benannt; Version/Lizenz aus crates.io geprüft und exakt gepinnt (§5.3, §8).
- Ebenso gepflegt statt handgeschrieben: TLS (`rustls`), Zertifikatserzeugung (`rcgen`), PAKE (`spake2`), Hash (`sha2`).

### PLT-05 / PLT-06 — nur Wortwahl (must)

- Keine Replikation im MVP. Die Oberfläche trägt die Wortwahl `no server · no internet` (DSN-10-Header) und `no account · no server` (DSN-13-Header der Pair-Karte), sonst keine Aussage über Replikation. `WHAT TRUST MEANS` sagt ausdrücklich, was der MVP noch nicht tut (keine Fahrten-/Settings-Übertragung).

---

## 4. Designentscheidung

Quelle: DSN-10 (Cluster-Screen, Header-Wortlaut, Zeilen-Geometrie) + DSN-13 (Pairing, Trust-Liste, Ablehnung) + vorhandene Screens (`Settings`, `Devices`, `Pair`, `Sync`) + `docs/style-guide.md`. **Keine neue visuelle Sprache.**

### 4.1 Route und Aufbau

- Routenname **`cluster`** (wide + kompakt, wie `devices`/`sync`), in `ui/src/screens/screen.ts` (`RouteName`), `ui/src/app.ts` (`ROUTE_TABLE`, `SCREENS`, `WIDE_ROUTES`, `WIDE_NAV_BY_ROUTE` = `settings`, `WIDE_TITLE_KEYS` = `Cluster`, `WIDE_BACK_ROUTES` + `cluster`).
- Dateien: `ui/src/screens/Cluster.ts`, `ui/src/screens/Cluster.css`, `ui/src/screens/Cluster.test.ts`.
- Header kompakt (DSN-10-Wortlaut): **`Cluster`** / **`on local network · no server, no internet`**.
- Header wide: Titel `Cluster`, Untertitel `on local network · no server, no internet`.
- Abschnitte in dieser Reihenfolge, als `SectionLabel` mit 1-px-Regel:
  1. **`THIS DEVICE`** — Name, Kurz-ID, Plattform, Transport, `this device`.
  2. **`NEARBY`** — jedes per mDNS gefundene Gerät; Aktion `Pair…` (wenn ungepaart), `Connect`/`Disconnect` (wenn gepaart).
  3. **`PAIRED DEVICES`** — Trust-Liste; Zustand `connected` / `not reachable`, `Unpair` auf der Zeile.
  4. **`REFUSED`** — nur wenn nicht leer; Zeile mit Gerät, Zeit und Grund.
  5. **`WHAT TRUST MEANS`** — die Aussagen aus PLT-08/CLU-22 in der Wortwahl von DSN-13 (englisch, je eine Zeile):
     - `Pairing grants trust · unpair revokes it.`
     - `Only paired devices may connect — everything else is refused with a reason.`
     - `Both devices pin each other's key the first time a code is accepted.`
     - `Unpairing stops the connection; the other device keeps its own data.`
     - `No server, no account, no internet — both devices are on the same local network.`
     - Bei MVP-Cut zusätzlich: `Rides and settings do not move yet — this is the trust and connection surface.`

### 4.2 Komponenten

- **Contract-Komponenten** (Module unter `ui/src/components/`, je `.ts`, `.css`, `.test.ts`): `ClusterBlock.ts` (`cmp / cluster-block`, 1152×774), `ClusterRowWide.ts` (`cmp / cluster-row-wide`, 1152×56), `ClusterRowPhone.ts` (`cmp / cluster-row-phone`, 358×64). Overridable-Textfelder und Tokens aus `docs/design-system/component-contract.md` (Abschnitt „Local cluster“) — die MVP-Belegung ist eine Teilmenge: `ClusterRowWide` trägt `name`, `role` (= Plattform/Kurz-ID-Zusatz), `owns` (= Transport), `controls` (= Kurz-ID), `fence` (= Verbindung/Zustand), `state`; `ClusterRowPhone` trägt `name`, `meta`, `state`. Die **drei Einträge in `scripts/component-coverage-baseline.json` werden im UI-Commit entfernt** (`check-component-coverage.py` muss danach grün sein).
- **Vorhandene Komponenten** wiederverwenden, keine Kopien: `SettingsCard` (Einstieg), `ListTile`/`PrefRow` (Aktionen), `DialogShell` / `DialogForm` / `DialogDanger` (Pairing-Dialoge), `NoticeDialog` (Ablehnung), `EmptyState` (kein Gerät in Reichweite), `ButtonPrimary` / `ButtonSecondary` (`Pair`, `Cancel`, `Close`, `Unpair`), `SectionLabel`, `ScreenHeaderPhone`.
- Farben, Typen, Abstände **nur über Tokens** (`check-tokens.py` grün, keine Literale in `Cluster.css`); Text englisch über `ui/src/copy/strings.ts` (PLT-19/NFR-57).
- `ClusterBlock` rendert `THIS DEVICE` + die Tabellen-Abschnitte in wide; kompakt rendern `ScreenHeaderPhone` + `SectionLabel` + `ClusterRowPhone` (wie DSN-10 `— phone`).

### 4.3 Settings-Einstieg

- Eine `SettingsCard` nach derselben Vorlage wie die Devices- und Sync-Karten, in **beiden** Breiten: Label `Cluster`, Wert z. B. `2 paired · 1 nearby` (aus `cluster_state()`, tolerant: Fehlt der Command, bleibt die Karte verborgen — gleiche Regel wie die Sync-Karte), Caption `on local network · no server, no internet`, Action-Button `Action` mit **`action-name="openCluster"`**; der Handler navigiert auf Route `cluster`.
- Der Einstieg erscheint in `Settings.ts` sowohl im wide Settings-Block (`L07`) als auch im kompakten (`09`).

### 4.4 Pairing-Oberfläche (DSN-13)

- **Aufnehmende Seite** (`cluster_start_pairing()` aktiv, `pairing` im DTO): Panel mit großem Code, `418 907`-Anmutung (**34/600, 6 px Tracking, zentriert**), darunter `rolls every 30 s · valid 120 s`, darunter `Pairing grants trust · unpair revokes it`, ein `Cancel` (`cluster_cancel_pairing()`). Kein QR, keine `OR TYPE THIS CODE`-Zeile, kein Countdown-Ring. Die Zahl aktualisiert sich beim Roll (`rollsInMs`). Das Ergebnis eines Versuchs steht als `pairingOutcome` im selben DTO (beide Seiten): `wrong code` mit `attemptsLeft` (verbleibende Versuche, solange die Sitzung läuft), `expired`, `cancelled` (eigener `Cancel` oder fünfter Fehlversuch), `refused` mit `reason` (`not in the trust list`, `protocol version`, `data version`), `paired`, `failed` mit `reason` (`host not found`, `invalid code`, `unreachable`, `no answer`, `bad reply`, `refused`, `link dropped`, `unknown` — ein unbekannter Grund öffnet den Fehlerdialog und benennt ihn ausdrücklich); `pairingOutcome` ist `null` vor dem ersten Versuch und nach einem neuen `start_pairing`. Die aufnehmende Seite zeigt den falschen Code mit verbleibenden Versuchen und den Abbruch-/Ablehnungsgrund am Code-Panel: `wrong code` → `Wrong code — try again. 4 attempts left.` (der Satz des Beitretenden plus verbleibende Versuche, live unter dem Code, solange die Sitzung läuft), am Sitzungsende `The code expired — start a new code to pair.`, `The code was cancelled — start a new code to pair.`, `Refused — <reason>.` und `Pairing failed` — das Panel bleibt mit dem Grund offen und bietet ein `Close`; der eigene `Cancel` schließt es ohne Grundzeile (der Kern setzt zwar `cancelled`, die Bedienung hat abgebrochen). Ein Aktionsfehler steht beim Control: eine Zeilen-Aktion unter ihrer Zeile, `Pair a device` im selben Meldungsdialog (`Pairing failed`, der Grund, ein `Close`), ein `cancel_pairing`-Fehler im Code-Panel.
- **Beitretende Seite** (nach `Pair…` auf einer `NEARBY`-Zeile): Titel `Enter the code`, Untertitel `shown on <Name> · <platform>` (z. B. `shown on LP-XPS 15 · laptop`), sechs Eingabezellen (40×54, 52 Pitch wie DSN-13), Hilfstexte wörtlich: `Ask the other device for the code it shows.`, `Five wrong attempts cancel the code.`, `Both devices pin each other's key.`, Aktionen `Cancel` / `Pair` (ButtonSecondary / ButtonPrimary). Kein `Scan a QR code instead ›`. Der Dialog liest das Ergebnis aus `pairingOutcome` statt aus `ErrorDto.message`: `wrong code` → `Wrong code — try again.` plus verbleibende Versuche (`attemptsLeft`), `expired` → `The code expired — ask the other device for a new code.`, `cancelled` → `The code is no longer valid — ask the other device for a new code.`, `refused` → `Pairing failed` mit Grund, `failed` → der benannte Grundsatz (`host not found`, `invalid code`, `unreachable`, `no answer`, `bad reply`, `refused`, `link dropped`) bzw. `unknown` im Fehlerdialog. Solange der Code geht, zeigt der Primär-Button `Pairing…` mit dem geteilten Bus-Ring (`ui/src/lib/spinner.*`; Ruhebild bei reduzierter Bewegung, Style-Guide §11).
- **Ablehnung**: `NoticeDialog` `Cannot join — data version` (oder `— protocol version`), Text mit beiden Versionen, `Nothing was written · your store stays usable`, ein `Close`. Die Entscheidung fällt am `pairingOutcome` (`refused` + `reason`), nicht an einem Fehlertext.
- **`PAIRED DEVICES`**: je Zeile `Unpair` auf der Zeile (rechts), Zustandswort `connected` / `not reachable`; `not reachable`, wenn `lastSeenAgeMs` > 3000 oder keine Verbindung.
- **`REFUSED`-Zeilen**: Gerät, `askedAtMs` als Uhrzeit (24-h), Grund (`not in the trust list`, `code expired`, `code cancelled`, `protocol version`, `data version`).
- **Zustände**: leer (`EmptyState` `No other StatsBiker device on this local network yet.` + `Pairing code`-Aktion), laden (erster `cluster_state()`-Aufruf ausstehend), Fehler (`Notice`/Textzeile mit dem `ErrorDto.message`, Karte bleibt bedienbar), gefüllt. Pairing-Ergebnis als `pairingOutcome` (falscher Code + verbleibende Versuche, abgelaufen, abgebrochen, abgelehnt mit Grund) — kein Raten aus Fehlertexten.
- **Keine Cluster-Peers im BLE-`Devices`-Screen** (DSN-10/CLU-19): `Devices.ts` bleibt unberührt.

### 4.5 Beleg (Messwerte liefert Karte 3, nicht dieser Plan)

- Kompakt: Header 80, Abschnittslabel 12/600 `color.text.secondary` + 1-px-Regel, Zeilen `ClusterRowPhone` 358×64, Body-Scroll ohne horizontales Overflow bei 390/600/768/1200/1440/1920 (`assertRouteAtSixWidths`).
- Wide: Inhaltsspalte 1152 (Rail 240 + 24 + 24), `ClusterRowWide` 1152×56, 56er-Pitch, `ClusterBlock` 1152 breit; alle Belegzahlen kommen aus dem Playwright-Lauf in Karte 3, nicht aus diesem Plan.

### 4.6 Deviations (Abweichungen vom DSN-Entwurf, bewusst)

1. **Settings-Einstieg als `SettingsCard` statt `cmp / pref-row`/`cmp / pref-row-phone`** — die vorhandenen Screens (`Devices`, `Sync`) nutzen die `SettingsCard`-Vorlage; ein `pref-row` wäre eine zweite Einstiegsform und würde die Struktur-Konsistenz brechen. Die Route und das Wort `Cluster` bleiben wie in DSN-10.
2. **Keine Session-Tabellen, kein Quorum/Chip, keine Leases, keine Replication-Tabelle** — der MVP baut keine Session; die Abschnitte des DSN-10-Entwurfs (`MEMBERS`, `QUORUM`, `LEASES`, `REPLICATION`) treten `THIS DEVICE`, `NEARBY`, `PAIRED DEVICES`, `REFUSED`, `WHAT TRUST MEANS`.
3. **Kein QR** — der QR-Block und `Scan a QR code instead ›` entfallen (§3 PLT-07); PLT-07 Kamera-Zweig bleibt offen.
4. **Trust-Liste und Pairing auf einem Screen** (Route `cluster`), nicht als getrennte Screens `Pair a device` / `Trusted devices`: DSN-13 zeichnet sie als eigene Frames; der MVP führt die Trust-Liste (`PAIRED DEVICES`, `REFUSED`, `WHAT TRUST MEANS`) und den Pairing-Dialog auf demselben Screen, damit der Operator nach dem Koppeln den Zustand sofort sieht.
5. **Kein `Pair another device ›`-Einstieg** — die `NEARBY`-Zeile `Pair…` und der `Pairing code`-Knopf im leeren Zustand übernehmen das.
6. **Kein 56-px-Notice-Band** — die Cluster-Notices (Rollen, Quorum, Pairing-Request) gehören zur Session; im MVP gibt es nur die `NoticeDialog`-Ablehnung und die `REFUSED`-Zeile.
7. **`CLU-12` pairing-request notice** entfällt (kein Request-Flow; der Code liegt auf dem aufnehmenden Gerät).
8. **`DSN-13`-Zusatz „key pinned“** erscheint als Zustand der Zeile (`key pinned`, DTO-Feld `keyPinned`), der Fingerprint selbst nicht in der Zeile (wie DSN-13 notiert).
9. **`WHAT TRUST MEANS`** trägt den MVP-Zusatz „Rides and settings do not move yet“ — die DSN-13-Sätze bleiben, ein Satz nennt den Cut.

---

## 5. Technischer Vertrag (fix — Karten 2–4 übernehmen diese Namen unverändert)

### 5.1 Crates, Dateien, Ports

| Name | Pfad | Inhalt / Verantwortung |
|---|---|---|
| Crate `sb-cluster` (L3) | `crates/sb-cluster/` (`Cargo.toml`, `src/lib.rs`, `src/discovery/mod.rs`, `src/discovery/linux.rs`, `src/transport.rs`, `src/trust.rs`, `src/service.rs`, `src/protocol.rs`) | Discovery-Adapter (Linux `mdns-sd`), TCP+rustls-Transport, Pin-Prüfung, PAKE-Pairing, Hintergrund-Worker, `ClusterService` als Implementierung des Runtime-Ports |
| Ports | `crates/sb-ports/src/cluster.rs` | Typen + Traits (synchron, kein `serde`, kein `tokio`, kein `std::net`) |
| Use-Case | `crates/sb-app/src/cluster.rs` | orchestriert Ports → DTO-nahe Domain-Ergebnisse: Start, Pairing starten/abbrechen, Code einlösen, verbinden/trennen, entpinnen |
| DTOs | `crates/sb-ipc/src/cluster.rs` (+ `lib.rs` Re-Export, ts-rs-Export → `ui/src/ipc.generated.ts`) | `ClusterStateDto` und Untermodelle (§5.5), Golden-JSON |
| Store | `crates/sb-adapter-store/migrations/0035_cluster_devices.sql`, `crates/sb-adapter-store/src/cluster.rs` | Tabellen `cluster_self`, `cluster_peers`; Implementierung des Trust-Store-Ports |
| Android-Bridge | `crates/sb-adapter-android/src/cluster.rs` + `apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/ClusterDiscovery.kt` | `NsdManager` hinter demselben Discovery-Port, `cfg(target_os = "android")`; JNI-Einträge für advertise/stop/onFound/onLost |
| Shell | `crates/sb-shell-core/src/commands.rs`, `wire.rs`, `lib.rs` (`generate_handler!`) | die 7 Commands (§5.6) + Verdrahtung in `wire()` |
| UI | `ui/src/screens/Cluster.ts`, `ui/src/screens/Cluster.css`, `ui/src/ipc.ts` (Wrapper) | Route `cluster` |

**Architecture-Regeln (Karte 2, gleicher Commit):** `TABLE["sb-cluster"]` in `scripts/arch-rules.py` (layer 3, `internal = {sb-domain, sb-ports}`, `external = {mdns-sd, rustls, rcgen, spake2, sha2, serde, serde_json, tokio, tokio-rustls?}` — exakt was die Crate braucht; kein `tauri`, kein `rusqlite`, kein `ureq`, kein `keyring`), D-V4-15-Ausnahme um `sb-cluster` erweitern (der `--self-test`-Audit prüft die Banned-Token-Tafel und muss die neue Ausnahme kennen), Zeile für `sb-cluster` in `docs/architecture/README.md` (gleiche Commit), `scripts/check-architecture.sh` grün. `sb-ipc` bekommt `sb-cluster` **nicht** als Abhängigkeit (DTOs bleiben rein).

**Grenzen der Ports (ADR-0005):** `sb-ports::cluster` ist synchron und seriell-frei. Der asynchrone Anteil (tokio, rustls, TCP, mDNS-Callbacks) lebt vollständig in `sb-cluster`; der Service hält einen Hintergrund-Thread (Runtime) und einen `Arc<Mutex<…>>`-Snapshot, den `state()` synchron liest. `sb-app` und `sb-shell-core` sehen nur die Port-Traits.

```
// crates/sb-ports/src/cluster.rs — Namen fix
pub enum ClusterTransportKind { Wired, Wifi, Unknown }      // DTO-Wörter: wired | wifi | unknown
pub enum ClusterPlatform { Laptop, Phone }                   // DTO-Wörter: laptop | phone
pub enum RefusalReason { NotInTrustList, ProtocolVersion, DataVersion, CodeExpired, CodeCancelled }
                                                             // DTO-Wörter: s. §5.4
pub struct ThisDevice { id: String, short_id: String, name: String, platform: ClusterPlatform, transport: ClusterTransportKind }
pub struct PeerAdvert { id: String, name: String, platform: ClusterPlatform, proto_version: u16, data_version: u32, port: u16, addresses: Vec<String>, transport: ClusterTransportKind }
pub struct TrustedPeer { device_id: String, name: String, platform: ClusterPlatform, cert_fingerprint: String, cert_pem: String, paired_at_ms: i64 }
pub struct RefusedPeer  { device_id: String, name: String, platform: ClusterPlatform, asked_at_ms: i64, reason: RefusalReason }
pub struct PairingCode  { code: String, issued_at_ms: i64 }   // rollsInMs / validForMs rechnet der Use-Case aus Clock

pub trait ClusterDiscoveryPort {                             // Linux: sb-cluster/src/discovery/linux.rs; Android: sb-adapter-android
    fn start(&mut self, advert: PeerAdvert) -> Result<(), PortError>;
    fn stop(&mut self);
    fn peers(&self) -> Vec<PeerAdvert>;                       // aktueller Stand inkl. 3-s-Expiry
}
pub trait ClusterTrustStorePort {                             // sb-adapter-store/src/cluster.rs
    fn self_identity(&self) -> Result<Option<ThisDevice>, PortError>;
    fn save_self_identity(&self, device: &ThisDevice) -> Result<(), PortError>;
    fn certificate(&self) -> Result<Option<(String /*pem*/, String /*fingerprint*/)>, PortError>;
    fn save_certificate(&self, pem: &str, fingerprint: &str) -> Result<(), PortError>;
    fn peers(&self) -> Result<Vec<TrustedPeer>, PortError>;    // state = paired
    fn refused(&self) -> Result<Vec<RefusedPeer>, PortError>;  // state = refused
    fn upsert_paired(&mut self, peer: &TrustedPeer) -> Result<(), PortError>;
    fn upsert_refused(&mut self, peer: &RefusedPeer) -> Result<(), PortError>;
    fn remove_peer(&mut self, device_id: &str) -> Result<(), PortError>;
}
pub trait ClusterLinkPort {                                   // ein Verbindungsversuch, synchron blockierend mit Timeout
    fn listen(&mut self, preferred_port: u16) -> Result<u16, PortError>;   // 47820, sonst OS-Port
    fn accept_and_handshake(&mut self) -> Result<LinkOutcome, PortError>;
    fn dial_and_handshake(&mut self, addr: &str, port: u16, intent: DialIntent) -> Result<LinkOutcome, PortError>;
    fn send_refuse(&mut self, reason: RefusalReason) -> Result<(), PortError>;
    fn close(&mut self);
}
pub enum DialIntent { Rejoin, Pair { code: String } }
pub enum LinkOutcome { Paired { peer: PeerAdvert, cert_pem: String, fingerprint: String },
                       Rejoined { peer: PeerAdvert },
                       Refused { peer: PeerAdvert, reason: RefusalReason },
                       WrongCode { attempts_left: u8 } }
pub trait ClusterServicePort {                                // sb-cluster::service::ClusterService, Fake: sb-testkit
    fn snapshot(&self) -> ClusterSnapshot;
    fn refresh_discovery(&self);
    fn start_pairing(&self) -> ClusterSnapshot;
    fn cancel_pairing(&self) -> ClusterSnapshot;
    fn pair_with_code(&self, device_id: &str, code: &str) -> ClusterSnapshot;
    fn connect(&self, device_id: &str) -> ClusterSnapshot;
    fn disconnect(&self, device_id: &str) -> ClusterSnapshot;
    fn unpair(&self, device_id: &str) -> ClusterSnapshot;
}
```

`ClusterSnapshot` ist der port-interne Zustand (`this_device`, `nearby`, `paired`, `refused`, `pairing`, `pairing_outcome`, `protocol_version`, `data_version`, `discovery`); `sb-app::cluster::ClusterStateView`/`ClusterStateDto`-Bau ist 1:1 (`sb-ipc`). `pairing_outcome` ist das `PairingOutcome` des letzten Pairing-Versuchs (`paired`, `wrong code` + `attempts_left`, `expired`, `cancelled`, `refused` + Grund, `failed`; Issue 515) und wird von beiden Seiten gesetzt: der Beitretende nach `pair_with_code`, die aufnehmende Seite bei jedem Fehlversuch und am Sitzungsende (`start_pairing` löscht es).

### 5.2 Discovery — Dienst, TXT, Advertise/Query

- **Service-Typ:** `_statsbiker._tcp.local.` (Linux `mdns-sd` `ServiceType`/`fullname`; Android NSD `NsdManager.registerService` mit Typ `_statsbiker._tcp` und Name `<name>._statsbiker._tcp`, Android hängt `local.` selbst an).
- **TXT-Schlüssel (mindestens, alle UTF-8, Kleinschreibung der Schlüssel):** `id` (Geräte-ID voll, 32 Hex), `name` (Gerätename, max. 40 Byte, nicht-ASCII ersetzt), `platform` (`laptop`/`phone`), `proto` (Wire-Protokoll als Dezimalstring, MVP `1`), `data` (Store-Schema-Version als Dezimalstring, nach 0035 `35`). Kurz-ID wird aus `id` abgeleitet (letzte 4 Hex, `short_id(id)`) — nicht zusätzlich im TXT.
- **SRV/Port:** Der TCP-Listener bindet bevorzugt **47820** (Fallback OS-Port), der Port steht in SRV (Linux `mdns-sd` ServiceInfo mit port; Android NSD ServiceInfo mit port).
- **Expiry:** Linux `mdns-sd`-Receiver-Expiry; Android: `onServiceLost` plus 3-s-Eigentimer ab letztem `onServiceFound`. Beide Ports cachen Peer-Adverts (id → PeerAdvert + last_seen_ms) und liefern `peers()` in Discover-Reihenfolge.
- **Kein Service-Record-Infrastruktur-Blob in der GUI:** Name/Plattform kommen aus dem TXT, nicht aus dem Instanznamen.
- **Kein handgeschriebener mDNS-Parser, kein Raw-Socket, keine manuell erzeugten DNS-Pakete.**

### 5.3 Transport, Trust, Versionen (Version/Lizenz geprüft am 2026-12-27 auf crates.io)

| Baustein | Crate + exakter Pin | Lizenz | Quelle | Warum / Limit |
|---|---|---|---|---|
| Discovery Linux | `mdns-sd = "=0.23.1"` (2026-12-18) | Apache-2.0 OR MIT | crates.io/crates/mdns-sd · github.com/keepsimple1/mdns-sd | einziger §13.3-Kandidat mit Advertise **und** Query für Linux; §13.3 nennt 0.22.1 (2026-12-02) — gepinnt wird der neuere Release derselben Lizenz (NFR-60: neuerer Upstream wird gemeldet, nicht verboten); die §13.3-Tabelle bleibt unverändert |
| Discovery Android | Plattform `NsdManager` (Android SDK, kein Crate) | Plattform-API | developer.android.com/develop/connectivity/wifi/use-nsd | §13.3 nennt Android-NSD als Plattform-Pfad; kein mDNS-Parser im Produkt |
| TLS | `rustls = "0.23"` (Lockfile 0.23.49, Provider `aws-lc-rs` — derselbe Stack wie `ureq` in `sb-adapter-sync`) | Apache-2.0 OR MIT / ISC | crates.io/crates/rustls | bereits im Lockfile; keine neue TLS-Implementierung, kein OpenSSL auf Android |
| Zertifikat | `rcgen = "=0.14.12"` (2026-12-07) | MIT OR Apache-2.0 | crates.io/crates/rcgen · github.com/rustls/rcgen | selbstsigniertes Gerätezertifikat, 10 Jahre; kein handgeschriebenes DER/X.509 |
| PAKE | `spake2 = "=0.4.0"` (2023-07-28) | MIT OR Apache-2.0 | crates.io/crates/spake2 · github.com/RustCrypto/PAKEs | SPAKE2 (Ed25519-Gruppe) mit dem sechsstelligen Code als Passwort, Identitäten = beide Geräte-IDs; schützt ein aufgezeichnetes Pairing gegen Offline-Bruteforce der 10^6 Codes. **Limit/Risiko:** letzter stabiler Release 2023 (0.5.0-pre.0 existiert, wird nicht genutzt); Abhängigkeiten `curve25519-dalek 4`, `sha2 0.10`, `hkdf 0.12`, `rand_core 0.6` — `sha2 0.10.9` ist bereits im Lockfile |
| Hash/Zufall | `sha2 = "0.10"` (Lockfile 0.10.9) für den Fingerprint (SHA-256 über das Zertifikat-DER, hex); Code aus dem OS-CSPRNG (`getrandom` ist im Lockfile; über `rand_core::OsRng`) | MIT OR Apache-2.0 | crates.io/crates/sha2 | keine handgeschriebene Krypto, keine eigene RNG |

**Handshake (Wire-Protokoll, `protocolVersion = 3`, JSON über TLS, serde_json, keine Binärformate):**

1. **TLS** auf TCP (Listener-Port 47820/SRV); jede Seite zeigt ihr selbstsigniertes Gerätezertifikat (rcgen), Client und Server authentifizieren sich gegenseitig. Der TLS-Verifier der MVP-Phase akzeptiert ein unbekanntes Zertifikat **nur** in der Pairing-Absicht und pinnt es erst **nach** bestandenem PAKE; im Rejoin-Pfad akzeptiert der Verifier **nur** das gepinnte Zertifikat (Fingerprint-Vergleich SHA-256 über DER) und bricht sonst ab.
2. **`Hello { proto: 3, data: 35, deviceId, name, platform, intent: "rejoin" | "pair" | "listen" }`.**
   - `proto != 3` oder `data != CURRENT_SCHEMA_VERSION` → `Refuse { reason }` (`protocol version` / `data version`), beidseitig `cluster_peers`-Zeile `refused` mit Grund + `asked_at_ms`, Verbindung zu.
   - `intent = "rejoin"` und `deviceId` ist gepaart und Fingerprint passt → `Accepted`, Verbindung bleibt als **Trust-Kanal** offen (Keepalive alle 1 s).
   - `intent = "rejoin"` und `deviceId` nicht gepaart (oder Fingerprint weicht ab) → `Refuse { reason: "not in the trust list" }`, `refused`-Zeile auf der ablehnenden Seite.
   - `intent = "pair"`: nur wenn auf dem **aufnehmenden** Gerät eine Pairing-Sitzung läuft; sonst `Refuse { reason: "not in the trust list" }`.
3. **Pairing (SPAKE2):** Passwort `w` = die sechs Ziffern (ASCII), `idA` = aufnehmende Geräte-ID, `idB` = beitretende Geräte-ID, beide Nachrichten in einem `PairMsg`-Frame. Das aufnehmende Gerät probiert die vier gültigen Codes (aktueller + die drei vorherigen 30-s-Rolls) — höchstens ein Treffer; kein Treffer = Fehlversuch (`attempts += 1`, `WrongCode { attempts_left }`), bei `attempts == 5` wird die Sitzung invalidiert (`code cancelled`) und die Verbindung geschlossen. Nach Bestätigung (die SPAKE2-Schlüsselbestätigung bindet beide Geräte-IDs und den TLS-Transkript-Hash ein) speichern beide Seiten `cluster_peers` mit `state = 'paired'`, `paired_at_ms`, `cert_pem`, `cert_fingerprint` — **symmetrisch aus demselben Ergebnis (CLU-02, Issue 544):** Das aufnehmende Gerät schreibt seine Zeile, sendet `PairConfirm` und behält die Zeile nur, wenn der Beitretende mit `PairAck` antwortet — sonst rollt es die Zeile zurück (`failed`). Der Beitretende verifiziert `PairConfirm`, schreibt seine Zeile, sendet `PairAck` und behält die Zeile erst nach `Accepted` des aufnehmenden Geräts — sonst rollt er sie zurück (`failed`). Ein Abbruch zwischen den beiden Trust-Schreibvorgängen hinterlässt daher **beide** Seiten ungepaart.
4. **Vertraulichkeit/Größe:** Code-Nachricht ≤ 256 Byte; alle Nachrichten ≤ 4 KiB; ein ungültiger/unparsebarer Frame schließt die Verbindung, ohne Store-Zugriff.
5. **Code-Roll-Schema:** `cluster_start_pairing()` setzt `issued_at_ms = clock.now_ms()` und erzeugt **einen** Pairing-Schlüssel (`pairing_secret`, 16 Byte CSPRNG) — die vier 30-s-Codes werden daraus deterministisch abgeleitet (`HKDF-SHA256(secret, "sb-cluster-code" || roll_index) mod 10^6`, sechsstellig mit führenden Nullen, Roll 0 = jetzt, 1 = +30 s, 2 = +60 s, 3 = +90 s). Dadurch sind alle vier Codes ab Sitzungsstart gültig, der Roll ist reine Anzeige (`code(now)`) und der Fehlversuch-Zähler gilt für die ganze Sitzung. `validForMs` = `120000 − (now − issued_at_ms)` ab dem jeweils gezeigten Code (Fenster endet 120 s nach dem ersten Zeigen des Codes), `rollsInMs` = `30000 − ((now − issued_at_ms) mod 30000)`.
   - Ein Code ist ab dem Zeitpunkt seines Roll-Index 120 s gültig; nach 150 s ab Sitzungsstart ist der älteste Roll abgelaufen, die Sitzung läuft mit den jüngeren Codes weiter (Anzeige rollt weiter, jeweils 4 gültige Fenster).
   - `cluster_cancel_pairing()` beendet die Sitzung sofort; die Gegenseite erhält `code cancelled`.
6. **Keepalive/Trennung:** gepaarte Verbindung sendet `Ping` alle 1 s; 3 s ohne `Ping` ⇒ `connected = false`, `lastSeenAgeMs` wächst; Discovery-Verlust entfernt den Peer aus `NEARBY` ≤ 3 s, die `PAIRED DEVICES`-Zeile bleibt stehen und wechselt auf `not reachable`.
7. **Auto-Rejoin:** Sind zwei gepaarte Geräte in `NEARBY` und nicht verbunden, versucht der Dienst alle 2 s einen Rejoin (nur gepinnte Zertifikate, kein Code). `cluster_disconnect` setzt eine manuelle Sperre, die bis zum nächsten `cluster_connect` oder Neustart gilt.
8. **Unpair:** `cluster_unpair(device_id)` löscht die `cluster_peers`-Zeile, sendet `Refuse { reason: "not in the trust list" }` auf der offenen Sitzung und schließt sie (Wirksamkeit ≤ 2 s); die Gegenseite **behält ihre gepaarte Zeile mit Pin** und führt die Ablehnung (`not in the trust list`) getrennt daneben (CLU-02, Issue 544); ihr Store bleibt vollständig (kein Remote-Wipe). `cluster_unpair` nimmt jede Geräte-ID der Liste an — gepaart, nur abgelehnt oder in der Nähe; ein abgelehnter Peer wird damit vergessen (seine Zeile verschwindet). Ein fehlgeschlagener Dial zu einem unerreichbaren Peer ist **keine** Ablehnung.

### 5.4 Identität/Trust im Store (Migration 0035)

`crates/sb-adapter-store/migrations/0035_cluster_devices.sql`, `PRAGMA user_version` danach **35** (`CURRENT_SCHEMA_VERSION` wird 35):

```sql
CREATE TABLE cluster_self (
  id            INTEGER PRIMARY KEY CHECK (id = 1),
  device_id     TEXT    NOT NULL,
  short_id      TEXT    NOT NULL,
  name          TEXT    NOT NULL,
  platform      TEXT    NOT NULL CHECK (platform IN ('laptop','phone')),
  cert_pem      TEXT    NOT NULL,
  fingerprint   TEXT    NOT NULL,
  created_at_ms INTEGER NOT NULL
);
CREATE TABLE cluster_peers (
  device_id        TEXT    PRIMARY KEY,
  short_id         TEXT    NOT NULL,
  name             TEXT    NOT NULL,
  platform         TEXT    NOT NULL CHECK (platform IN ('laptop','phone')),
  cert_pem         TEXT,
  cert_fingerprint TEXT,
  state            TEXT    NOT NULL CHECK (state IN ('paired','refused')),
  paired_at_ms     INTEGER,
  asked_at_ms      INTEGER,
  refused_reason   TEXT    CHECK (refused_reason IN
                     ('not in the trust list','protocol version','data version','code expired','code cancelled'))
);
```

- **Nur öffentliche Daten in SQLite.** Der private Schlüssel des Geräts liegt im OS-Keystore hinter `SecretPort` unter der festen Referenz `cluster-identity-key` (nie in der DB, nie im Dump, nie in Logs).
- **Geräte-lokal, nicht im Full-Store-Backup:** Karte 2 ergänzt `docs/architecture/full-store-export.md` **§9.2** um die dritte Exclusion („the device-local cluster trust: `cluster_self`, `cluster_peers` — identity and trust of this installation, not athlete records; a restore into a fresh instance must neither clone a device identity nor import pins, and a restored store starts with a fresh identity“). Es ist **kein** `format_version`-Bump (2 bleibt), weil nur die Exclusion wächst; `crates/sb-adapter-store/tests/store_export.rs` wird erweitert: ein Store mit Cluster-Zeilen dumpt weiter als Format 2 **ohne** Cluster-Abschnitt.
- **Eine Ablehnung demotet nie eine `paired`-Zeile (CLU-02, Issue 544):** `upsert_refused` lässt eine bestehende `paired`-Zeile unverändert (`state`, `cert_pem`, `cert_pin`, `paired_at_ms`); die Ablehnung führt der Dienst getrennt neben der Paarung (im Sitzungszustand, im Snapshot als eigener `refused`-Eintrag mit `asked_at_ms` + Grund neben dem `paired`-Eintrag derselben `deviceId`) und sie verschwindet mit `cluster_unpair` oder einem neuen Pairing. Eine `refused`-Zeile in `cluster_peers` gehört damit immer zu einem Gerät ohne Paarung (ein erneutes Pairing mit Code macht sie zur `paired`-Zeile).

### 5.5 DTO `ClusterStateDto` (`crates/sb-ipc/src/cluster.rs`, serde camelCase, ts-rs → `ui/src/ipc.generated.ts`)

```jsonc
{
  "thisDevice": { "id": "9c1f…", "shortId": "8f3c", "name": "LP-XPS 15", "platform": "laptop", "transport": "wired" },
  "nearby": [ { "deviceId": "…", "shortId": "a41f", "name": "Pixel 8", "platform": "phone",
                "transport": "wifi", "paired": false, "connected": false, "refusedReason": null } ],
  "paired": [ { "deviceId": "…", "name": "Pixel 8", "platform": "phone", "pairedAtMs": 1798342697000,
                "keyPinned": true, "connected": true, "lastSeenAgeMs": 400 } ],
  "refused": [ { "deviceId": "…", "name": "ThinkPad", "platform": "laptop", "askedAtMs": 1798340000000,
                 "reason": "not in the trust list" } ],
  "pairing": { "code": "418907", "validForMs": 84000, "rollsInMs": 12000 },   // null wenn keine Sitzung
  "pairingOutcome": { "state": "wrong code", "attemptsLeft": 4, "reason": null }, // null vor dem ersten Versuch
  "protocolVersion": 3,
  "dataVersion": 35,
  "discovery": "scanning"   // "scanning" | "settled" (always on: issue 509)
}
```

- Transport-Wörter: `wired` | `wifi` | `unknown`. Plattform-Wörter: `laptop` | `phone`.
- `refused` führt die getrennt geführten Ablehnungen (CLU-02, Issue 544): eine `deviceId` darf **zugleich** in `paired` stehen (die Paarung bleibt, die Ablehnung steht daneben); die UI entscheidet, ob sie sie als Hinweis an der gepaarten Zeile zeigt.
- `pairing` ist `null`, wenn keine Pairing-Sitzung läuft; `refusedReason` ist `null` oder eines der fünf Wörter aus §5.4. `pairedAtMs`/`askedAtMs`/`lastSeenAgeMs` sind `i64`/`u64`, `lastSeenAgeMs` ist `null` wenn nie gesehen.
- `pairingOutcome` ist das Ergebnis des letzten Pairing-Versuchs (Issue 515): `{ state, attemptsLeft, reason }` mit `state` ∈ `paired` | `wrong code` | `expired` | `cancelled` | `refused` | `failed`; `attemptsLeft` (Zahl) nur bei `wrong code`, `reason` (Ablehnungswort aus §5.4) nur bei `refused`, sonst `null`. Beide Seiten setzen es: der Beitretende aus der Antwort auf den Code (`WrongCode { attempts_left }`, `Refuse`), die aufnehmende Seite bei jedem Fehlversuch und am Sitzungsende; `null` vor dem ersten Versuch und direkt nach `cluster_start_pairing`. Die UI liest den Zustand hier, nie aus `ErrorDto.message`.
- Die Anzeige gruppiert `code` als `418 907` in der UI (DTO trägt die sechs Ziffern roh).
- `discovery` ist das Zustandswort der Cluster-Suche (`scanning` | `settled`, `ClusterDiscoveryState` in `sb-ports`): Der Scan ist **immer an** (Issue 509, Operator-Befund F2: „Cluster Scan should always be on. (use a background interval 5 Seconds or so to refresh here)"). Der Look wird im Kern (`sb-cluster`) alle `DISCOVERY_REFRESH_INTERVAL_MS = 5000` neu bewaffnet: `refresh_discovery()` — das 1-Hz-`sb-cluster`-Lane der Shell ruft es bei jedem Pass auf — erneuert den Look, sobald er älter als das Intervall ist; der Start setzt ihn, `cluster_scan` (`scan_discovery()`) bewaffnet ihn sofort neu (Mount/Retry der Cluster-Seite). `discovery` liest `scanning`, solange der Look jünger als das Intervall ist (also im laufenden Dienst immer), und `settled` nur, wenn ein direkter Snapshot den Look älter als das Intervall findet (kein Refresh). Der DTO-Vertrag bleibt unverändert.
- Alle acht Commands liefern **immer** den vollen `ClusterStateDto` (kein Delta), damit die UI zustandslos neu rendert.

### 5.6 Tauri-Commands (exakt; `crates/sb-shell-core/src/commands.rs` + `generate_handler!`)

| Command | Argumente | Rückgabe |
|---|---|---|
| `cluster_state` | — | `ClusterStateDto` |
| `cluster_scan` | — | `ClusterStateDto` |
| `cluster_start_pairing` | — | `ClusterStateDto` |
| `cluster_cancel_pairing` | — | `ClusterStateDto` |
| `cluster_pair_with_code` | `{ deviceId, code }` | `ClusterStateDto` |
| `cluster_connect` | `{ deviceId }` | `ClusterStateDto` |
| `cluster_disconnect` | `{ deviceId }` | `ClusterStateDto` |
| `cluster_unpair` | `{ deviceId }` | `ClusterStateDto` |

- Alle `async fn`, in `generate_handler![…]` registriert (`scripts/check-command-registry.py` muss grün sein), in `ui/src/ipc.ts` als Wrapper `clusterState()`, `clusterStartPairing()`, … gespiegelt.
- Fehler: `ErrorDto` (bestehende Form) — z. B. `cluster_pair_with_code` bei falschem Code: kein Fehler, sondern DTO mit `pairing` fortgeführt/`null` und dem Ergebnis in `pairingOutcome` (`wrong code` + `attemptsLeft`, `expired`, `cancelled`, `refused` + `reason`, `failed`); bei Nichtverfügbarkeit (kein Listener, kein Netz) `ErrorDto` mit sprechender `message`.
- `wire()` in `sb-shell-core` konstruiert den Cluster-Service aus `sb-cluster` + Store-Trust-Port + `SecretPort`; Android wählt die NSD-Discovery (`sb-adapter-android`), Linux die `mdns-sd`-Discovery; im `--features sim`-Build ein deterministischer Fake-Port (keine Sockets, kein Thread).

### 5.7 UI-Dateien und Contract-Namen

- `ui/src/screens/Cluster.ts`, `ui/src/screens/Cluster.css`, `ui/src/screens/Cluster.test.ts`; Komponenten `ui/src/components/ClusterBlock.ts|.css`, `ClusterRowWide.ts|.css`, `ClusterRowPhone.ts|.css` (+ Tests).
- Route `cluster`; Settings-Action `openCluster`; Settings-Karte mit Wert aus `cluster_state()`.
- `ui/src/fixtures/transport.ts` + `ui/tests/fixtures/cluster-*.json`: `cluster-empty`, `cluster-nearby`, `cluster-pairing` (Code gezeigt), `cluster-enter-code`, `cluster-paired-connected`, `cluster-refused`, `cluster-refused-row`, `cluster-error`.
- Tokens nur aus `ui/src/theme/` (keine Farb-/Größen-Literale in `Cluster.css`); englische Strings in `ui/src/copy/strings.ts` unter `screens.cluster.*` und `screens.settings.cards.cluster.*`.

---

## 6. Test- und Beweisstrategie

**Grundsatz:** keine echten Netzaufrufe in CI, keine echten Geräte in CI; der echte mDNS-Fund und Android-NSD sind **manuelle Operator-Abnahme** (§6.4). Android bleibt CI-only Build (`android (apk/check)`).

### 6.1 Kern (Karte 2)

- **Fake-Ports** in `sb-testkit` (`FakeClusterDiscovery`, `FakeClusterLink`, `FakeClusterTrustStore` auf Temp-SQLite bzw. `InMemory`, `ManualClock`) — deterministisch, kein Thread, kein Socket.
- **Unit-Tests `sb-cluster`:** Code-Ableitung (vier Roll-Codes aus `pairing_secret`, deterministisch), Roll-/Fensterrechnung mit `ManualClock` (`rollsInMs`, `validForMs`), `attempts`-Zähler (5. Fehlversuch invalidiert), TXT-Encode/Decode-Rundlauf der fünf Schlüssel, Fingerprint (SHA-256 hex eines rcgen-Zertifikats) stabil, `Hello`-Parser lehnt Größe > 4 KiB ab.
- **Zwei-Knoten-Loopback-Tests** (`crates/sb-cluster/tests/two_nodes.rs`): zwei `ClusterService` in einem Prozess, je eigener Temp-Store, `ManualClock`, Listener auf `127.0.0.1:0`, Discovery fake (Adverts injiziert). Fälle:
  1. Pairing happy path (Code zeigen → Code eingeben → beide `paired`, beide pinnen denselben Fingerprint, beide `connected`; `pairing_outcome` = `paired` auf beiden Seiten).
  2. Falscher Code ×5 → jeder Fehlversuch trägt `pairing_outcome = wrong code` + `attempts_left` (beide Seiten), der fünfte invalidiert die Sitzung (`pairing` wird `null`, Grund `code cancelled`, `pairing_outcome` = `cancelled`), sechster Versuch wird abgelehnt (`refused` + `not in the trust list`).
  3. Code läuft nach 120 s ab (Uhr +121 s → `code expired`, `refused`-Zeile).
  4. Rejoin ohne Code mit gepinntem Zertifikat (`cluster_connect` → `connected`, kein Code gefragt).
  5. Unpaired wird abgelehnt **bevor** eine andere Nachricht als `Hello`/`Refuse` fließt (Assertion auf den Frame-Mitschnitt: nach `Refuse` null weitere Frames).
  6. Versions-Mismatch: `data` 34 vs. 35 und `proto` 1 vs. 2 → `Refuse` mit Grund, beide Stores unverändert (Zeilenzahl vor/nach gleich), lokaler Store weiter lesbar.
  7. `cluster_unpair` trennt sofort (≤ 1 Tick des Test-Treibers), Gegenseite `refused` mit `not in the trust list`, Gegenseite behält ihre Fahrten.
  8. Discovery-Expiry: Peer verschwindet ≤ 3 s nach letztem Advert (Uhr +3001 ms).
- **Store-Tests** (`crates/sb-adapter-store/tests/cluster.rs`): Migration 0035 auf einer 0034-DB, `CURRENT_SCHEMA_VERSION == 35`, `cluster_self`-Einzelzeile, `cluster_peers` CRUD, `state`/`refused_reason` CHECK-Verletzungen schlagen fehl, Pre-Migration-Backup-Lauf (bestehender Mechanismus).
- **Backup-Exclusion-Test** (`store_export.rs` erweitert): Format bleibt 2, kein `cluster_*`-Abschnitt im Dump, jede andere Tabelle bleibt gemappt.
- **Use-Case-Tests `sb-app`** mit `FakeClusterService`: die sieben Operationen liefern den erwarteten Zustand, Fehler werden `AppError`.
- **Architektur-Gates:** `scripts/check-architecture.sh` (+ `--self-test`), `scripts/check-licences.py` (die drei neuen Pins im Inventar), `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p sb-cluster -p sb-ports -p sb-app -p sb-adapter-store`, `cargo llvm-cov`-Floor ≥ 80 % Linien für `sb-domain`, `sb-ports`, `sb-app` (die neuen Port-Traits/Use-Cases sind abgedeckt).

### 6.2 UI (Karte 3)

- **DOM-Tests** (`Cluster.test.ts`, Komponenten-Tests): jeder Zustand (leer, laden, Fehler, nearby, pairing-Code, enter-code, connected, refused-Row, refused-Dialog), Abschnittsreihenfolge, Wortlaute wörtlich (§4.1/§4.4), `Unpair`-Link je `PAIRED DEVICES`-Zeile und nie bei `this device`, `REFUSED` nur wenn nicht leer, Settings-Karte mit `openCluster` → Route `cluster` in beiden Breiten, `Devices.ts` unberührt (keine Cluster-Zeile im BLE-Screen).
- **Playwright-Sechs-Breiten-Gate:** `ui/e2e/cluster.spec.ts` mit `assertRouteAtSixWidths` (`SIX_WIDTHS = [390, 600, 768, 1200, 1440, 1920]`, `ui/e2e/layout.ts`) **je Zustand** (leer, nearby, pairing, enter-code, paired-connected, refused-row, refused-Dialog, Fehler) über die Fixture-Transport-Routen `?route=cluster&fixture=cluster-…`.
- **Tokens/Sprache:** `scripts/check-tokens.py` grün, `check-component-coverage.py` grün **ohne** die drei Cluster-Einträge in der Baseline, Strings nur aus `strings.ts`.
- `ui`-Job: `npm ci && npm run build && npm test -- --run` (bzw. die vorhandenen Skripte aus `ui/package.json`) + `browser`-Job für die Playwright-Spec.

### 6.3 Shell + Android (Karte 4)

- `apps/laptop/src-tauri/tests/cluster_commands.rs` unter `--features sim`: Fake-Cluster-Port + Temp-Store; jeder der 7 Commands liefert den DTO, `cluster_pair_with_code` mit falschem Code lässt `pairing` bestehen und dekrementiert die Versuche (`pairingOutcome` = `wrong code` + `attemptsLeft`), `cluster_unpair` entfernt die Zeile, Settings-Karte sieht den Zustand.
- `scripts/check-command-registry.py` (+ `--self-test`) grün; `crates/sb-shell-core` Tests für `wire()` (Android- vs. Linux-Auswahl über `cfg`-Fakes).
- Android-Seite: `scripts/check-android-build.py` (Manifest-Freigaben, `ClusterDiscovery.kt` im Gradle-Build) und `android (apk/check)` in CI; JNI-Signaturen statisch geprüft (`javap`-freier String-Vergleich wie für `Probe`/`Radio`). **Kein** NSD-Lauf in CI.
- Manifest: `android.permission.CHANGE_WIFI_MULTICAST_STATE` **nur** wenn der MulticastLock-Pfad gebaut wird (dann zusammen mit `ACCESS_WIFI_STATE`); NSD selbst braucht keine Berechtigung, `INTERNET` ist vorhanden; `usesCleartextTraffic` bleibt unverändert (TLS).

### 6.4 Manuelle Operator-Abnahme (Checkliste; Gerät + Laptop im selben WLAN)

1. Release v0.1.22 auf dem Linux-Laptop und dem Android-Gerät installieren (beide im **selben** WLAN, kein Gastnetz mit Client-Isolation).
2. Settings → `Cluster` öffnen: jedes Gerät zeigt unter `THIS DEVICE` Name, Kurz-ID, Plattform, Transport.
3. **≤ 3 s** nach Öffnen auf beiden Geräten: das jeweils andere Gerät steht in `NEARBY` (`id <4 Hex>`, Name, `laptop`/`phone`, `wifi`/`wired`).
4. Auf einem Gerät `Pairing code` starten: sechsstelliger Code erscheint, Text `rolls every 30 s · valid 120 s`; Code rollt nach 30 s sichtbar.
5. Auf dem anderen Gerät die `NEARBY`-Zeile antippen, Code eingeben, `Pair` → beide zeigen das andere unter `PAIRED DEVICES` mit `connected` und `key pinned`; der Code-Dialog schließt.
6. Falscher Code fünfmal → die Sitzung bricht ab (`Five wrong attempts cancel the code`), der Code ist nicht mehr gültig.
7. **Neustart beider Apps** (und einmal Gerät neu starten): beide finden sich wieder, sind `connected` **ohne** Code.
8. Flugmodus/WLAN auf einem Gerät aus → das andere zeigt nach **≤ 3 s** `not reachable` und der Peer verschwindet aus `NEARBY`; WLAN wieder an → `connected`.
9. Eine ältere App-Version (z. B. v0.1.21) gegen v0.1.22: Ablehnung mit `Cannot join — data version` bzw. `not in the trust list`, Store bleibt nutzbar.
10. `Unpair` auf einem Gerät → die Verbindung trennt ≤ 2 s, die Gegenseite steht unter `REFUSED` mit `not in the trust list` und behält ihre Fahrten; erneutes Pairing mit Code funktioniert.
11. Neustart nach `Unpair`: Identität (Kurz-ID) bleibt gleich, die Ablehnung bleibt bestehen.
12. Firewall-Hinweis (Laptop): falls `ufw` aktiv ist, `sudo ufw allow 5353/udp` und `sudo ufw allow 47820/tcp` (siehe §7.4).

---

## 7. Karten 2–5, Abhängigkeiten, Risiken

### 7.1 Die Kartenreihenfolge (jede Karte liest nur ihren Body + diesen Plan auf `main`)

| # | Karte | Hängt ab von | Liefert |
|---|---|---|---|
| 1 | **Plan: Cluster-Sync-MVP — Spec + Vertrag** (diese Karte) | — | `docs/planning/cluster-mvp-plan.md` |
| 2 | **Impl: Cluster-Sync-MVP Kern** — `crates/sb-cluster`, `sb-ports/src/cluster.rs`, `sb-app/src/cluster.rs`, `sb-ipc/src/cluster.rs` (DTO + ts-rs), Migration `0035_cluster_devices.sql`, `sb-adapter-store/src/cluster.rs`, Exclusion `full-store-export.md` §9.2, `arch-rules.py` + `README.md`-Zeile, Fake-Ports + Zwei-Knoten-Loopback-Tests | 1 | §5.1–§5.5, §6.1 |
| 3 | **Impl: Cluster-Sync-MVP UI** — Route `cluster`, `Cluster.ts/.css`, `ClusterBlock`/`ClusterRowWide`/`ClusterRowPhone` (Baseline-Einträge entfernen), Settings-Karte `openCluster`, Fixtures, DOM-Tests, Playwright-Sechs-Breiten-Gate | 2 (DTO + `ipc.generated.ts`) | §4, §5.7, §6.2 |
| 4 | **Impl: Cluster-Sync-MVP Shell + Android** — 7 Tauri-Commands in `sb-shell-core`, `wire()`, `ui/src/ipc.ts`-Wrapper, `sb-adapter-android/src/cluster.rs` + `ClusterDiscovery.kt`, Manifest-Freigaben, `MainActivity`-Anhang, Shell-Tests, `check-command-registry` | 3 | §5.6, §6.3 |
| 5 | **Release v0.1.22 — Cluster-Gerätemanagement** — Release-PR/Tag, Linux-Assets + signiertes APK, Operator-Checkliste §6.4 an den Operator | 4 | §2 Punkt 7, §6.4 |

Die Kanten sind echte Abhängigkeiten (`2←1`, `3←2`, `4←3`, `5←4`), keine Serialisierungskette: Karte 3 braucht das DTO/`ipc.generated.ts` aus Karte 2, Karte 4 braucht Route + Commands-Namen aus 3 (UI-Umfang steht vor der Shell-Verdrahtung) und die Port-Typen aus 2, Karte 5 braucht das Release-fähige Gerätemanagement.

### 7.2 Was Karte 2 ausdrücklich **nicht** ändert

- Kein `format_version`-Bump (§9.1 bleibt 2), keine Änderung an `docs/requirements.md`, `docs/style-guide.md`, `docs/penpot/*`, der Roadmap.
- Kein `sb-ipc`-Import von `sb-cluster`; `sb-adapter-sync`/`sb-adapter-secret`/`sb-adapter-ble` bleiben unberührt; `sb-adapter-store` bekommt nur die neue Migration, das Cluster-Modul und die Test-Erweiterung.

### 7.3 Risiken und offene Punkte

| Risiko | Auswirkung | Umgang |
|---|---|---|
| **Android-NSD nur auf dem Gerät beweisbar** | `NsdManager`-Callbacks, Service-Registrierung und Multicast-Verhalten lassen sich in CI nicht ausführen; ein Fehler zeigt sich erst in der Operator-Abnahme | Kotlin-Bridge klein halten (register/unregister/onServiceFound/onServiceLost/resolve), JNI-Signaturen statisch geprüft, Rückfallebene: `ClusterDiscovery.kt`-Logzeilen in den Diagnose-Logstrom; Checkliste §6.4 ist der Abnahmebeweis |
| **MulticastLock** | Manche Android-WLAN-Stacks verwerfen Multicast im Standby/Doze; Discovery findet dann nichts | erst ohne Lock bauen; wenn die Abnahme es zeigt: `WifiManager.MulticastLock` während der Cluster-Route halten (Manifest `CHANGE_WIFI_MULTICAST_STATE` + `ACCESS_WIFI_STATE`), kein Dauer-Lock |
| **IPv6/IPv4** | mdns-sd liefert A und AAAA; Android NSD lässt die Adresswahl offen | Listener bindet dual-stack (`[::]:47820` bzw. `0.0.0.0:47820` je nach Plattform), Dial versucht alle aufgelösten Adressen nacheinander mit 1 s Timeout; im Test wird `127.0.0.1` genutzt |
| **Ephemerer Port + Firewall** | Ein blockierter Port lässt Pairing still scheitern | fester bevorzugter Port **47820/tcp** (Fallback OS-Port, SRV trägt den echten Port) + Firewall-Hinweis in der Oberfläche (`WHAT TRUST MEANS`-Fußnote bzw. Fehlertext) und in der Checkliste |
| **`spake2 0.4.0` ist von 2023** | Sicherheitsrelevante Abhängigkeit ohne aktuelle Releases | Pin exakt, nur SPAKE2-Bestätigung (keine eigene Krypto), Code nur 120 s / 5 Versuche gültig; wird die Crate in Karte 2 nicht baubar, ist die dokumentierte Alternative eine Rückfrage an den Operator (`kanban_block`), nicht eine Ersatz-Krypto |
| **`mdns-sd 0.23.1` jünger als die §13.3-Zeile (0.22.1)** | Abweichung zur Requirements-Tabelle | dokumentiert in §5.3; die §13.3-Tabelle bleibt unverändert; `check-licences.py` meldet den Kandidaten weiter ohne Fehler |
| **Zwei-Knoten-Test mit Loopback-Sockets in CI** | Sandbox-Runner können `bind` auf 47820 verbieten | Test bindet `127.0.0.1:0` (OS-Port), kein Multicast, kein externer Verkehr; schlägt der Loopback-Bind in CI fehl, läuft derselbe Test über den `FakeClusterLink` (in-process) und der Socket-Test bleibt lokal/auf dem Gerät |
| **Kompakte 320-px-Breite** | DSN-10 nennt 320 als kritische Breite (Subtitle-Wrap) | Sechs-Breiten-Gate deckt 390…1920; Header-Wortlaut ist der 41-Zeichen-Text aus DSN-10 (2026-12-15) und damit bei 390 einzeilig |
| **Gastnetz/Client-Isolation** | WLAN blockiert Peer-to-Peer, obwohl beide „im LAN“ sind | Checkliste §6.4 Punkt 1; Fehlertext nennt „both devices on the same local network“ |
| **Zwei Geräte, ein Identitätsrestore** | Ein Backup-Restore darf keine Geräteidentität klonen | Exclusion §9.2 (Karte 2) + Test: frischer Store nach Restore erhält eine neue Identität |

### 7.4 Firewall-/Netzwerk-Hinweis für den Operator (Laptop)

- eingehend: **47820/tcp** (Cluster-Listener) und **5353/udp** (mDNS) erlauben; ausgehend braucht der MVP nichts außerhalb des LAN.
- `sudo ufw allow 5353/udp && sudo ufw allow 47820/tcp` (falls `ufw` aktiv ist); bei `firewalld`: `sudo firewall-cmd --add-service=mdns` bzw. Port 47820/tcp.
- Beide Geräte im selben WLAN, kein Gastnetz mit Client-Isolation.

---

## 8. Quellen der Mechanismus-Prüfung (Stand 2026-12-27)

| Frage | Quelle | Ergebnis |
|---|---|---|
| mDNS/DNS-SD Linux | `docs/requirements.md` §13.3; crates.io API `crates/mdns-sd` (Version 0.23.1, 2026-12-18, Lizenz „Apache-2.0 OR MIT“, Repo github.com/keepsimple1/mdns-sd) | gepinnt `mdns-sd = "=0.23.1"`; §13.3 nennt 0.22.1 (2026-12-02), gleiche Lizenz |
| mDNS/DNS-SD Android | `docs/requirements.md` §13.3 (Android-NSD als Plattform-Pfad); Android-Doku `NsdManager` | Plattform-API, kein Crate, keine Berechtigung nötig |
| TLS | `Cargo.lock`: `rustls 0.23.49`, `aws-lc-rs 1.20.0`, `ring 0.17.14`; `Cargo.toml` `ureq = 3.6` (Default „rustls 0.23 + aws-lc-rs“); crates.io `crates/rustls` | vorhandener Stack, keine neue TLS-Bibliothek |
| Zertifikat | crates.io API `crates/rcgen` (0.14.12, 2026-12-07, „MIT OR Apache-2.0“, Repo github.com/rustls/rcgen) | gepinnt `rcgen = "=0.14.12"` |
| PAKE | crates.io API `crates/spake2` (max stable 0.4.0, 2023-07-28, „MIT OR Apache-2.0“, Repo github.com/RustCrypto/PAKEs; 0.5.0-pre.0 existiert); Abhängigkeiten `curve25519-dalek 4`, `hkdf 0.12`, `sha2 0.10`, `rand_core 0.6` | gepinnt `spake2 = "=0.4.0"`, Risiko §7.3 |
| Fingerprint-Hash | `Cargo.lock`: `sha2 0.10.9` | vorhanden, kein neues Crate |
| Zufall | `Cargo.lock`: `getrandom 0.2.17 / 0.3.4 / 0.4.4` | OS-CSPRNG vorhanden |
| Bestehende Regeln, die der Cluster berührt | `scripts/arch-rules.py` (R5/`TABLE`/D-V4-15-Audit), `docs/architecture/README.md` (Crate-Tabelle, W6), `docs/architecture/full-store-export.md` §9.1/§9.2, `scripts/check-command-registry.py`, `scripts/check-licences.py`, `scripts/check-component-coverage.py` + `scripts/component-coverage-baseline.json` | in Karten 2–4 im selben Commit gepflegt |
| Design | `docs/penpot/dsn-10-cluster.md` (§Header-Wortlaut 2026-12-15, `cluster-row-wide`/`-phone`, Entry-Rows, 3-s-Subtitle), `docs/penpot/dsn-13-pairing.md` (Pairing-Karte, Code 34/600 + 6 px, Trust-Liste, Refusal-Dialog), `docs/design-system/component-contract.md` „Local cluster“, `ui/src/screens/{Settings,Devices,Pair,Sync}.ts`, `ui/e2e/layout.ts` | §4, §4.6 |

---

## 9. PR-Body der Plan-Karte (docs-only)

- **Was:** neuer Plan `docs/planning/cluster-mvp-plan.md` (dieses Dokument), ein PR gegen `main`, keine Codeänderung.
- **Entscheidungen:** Vertrag §5 (Namen fix), Design §4 (Route `cluster`, `ClusterBlock`/`ClusterRowWide`/`ClusterRowPhone`, SettingsCard-Einstieg), MVP-Cuts §4.6.
- **Abweichungen:** QR-Kamera-Zweig (PLT-07) nicht im MVP; MVP-Cut bei CLU-01/CLU-02 (Rollen, Session, Replikation); `mdns-sd` auf 0.23.1 statt der §13.3-Zeile 0.22.1 (gleiche Lizenz); Einstieg als `SettingsCard` statt `pref-row` (DSN-10-Entwurf).
- **Quellen-URLs:** crates.io/crates/mdns-sd, crates.io/crates/rcgen, crates.io/crates/spake2, crates.io/crates/rustls, github.com/keepsimple1/mdns-sd, github.com/rustls/rcgen, github.com/RustCrypto/PAKEs, developer.android.com/develop/connectivity/wifi/use-nsd.
- **Gates:** docs-only; GitHub Actions ist das Gate (keine lokale Voll-CI), alle Checks grün einschließlich `coverage (80 % line gate)` und `coverage/coveralls`.
