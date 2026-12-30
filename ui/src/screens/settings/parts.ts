// The persistent DOM parts of <sb-screen-settings> — split out of
// `screens/Settings.ts` (same elements, same classes, same
// labels, same order, same listeners). `createSettingsParts` builds every
// node once and `createSettingsRowSet` builds the nine entry rows per
// layout master (phone <-> laptop).

import { t, type StringKey } from "../../copy/strings";
import { ButtonSecondary } from "../../components/ButtonSecondary";
import { DialogDanger } from "../../components/DialogDanger";
import { DialogForm } from "../../components/DialogForm";
import { DialogShell } from "../../components/DialogShell";
import { EmptyState } from "../../components/EmptyState";
import { ScreenHeaderPhone } from "../../components/ScreenHeaderPhone";
import { PrefRowPhone } from "../../components/PrefRowPhone";
import { PrefRowWide } from "../../components/PrefRowWide";
import { SectionLabel } from "../../components/SectionLabel";
import { SegmentedControl } from "../../components/SegmentedControl";
import { SettingsCard } from "../SettingsCard";
import { FtpStepper } from "../../lib/ftpStepper";
import { PrefRowBase } from "../../lib/prefRow";
import {
  SYNC_PROVIDERS,
  destinationLabel,
  type SyncProvider
} from "../../lib/syncWords";
import { APP_VERSION } from "../../version.generated";
import { SETTINGS_ACTIONS } from "./actions";
import { ATHLETE_NAME_MAX_CHARS } from "./validation";
import { RETENTION_POLICIES, retentionPolicyCaption, retentionPolicyLabel } from "./retention";

/** The four input listeners the dialog fields bind once at build time. */
export interface SettingsPartHandlers {
  onAthleteNameInput: () => void;
  onFtpInput: (event: Event) => void;
  onBpmInput: () => void;
  onAgeInput: () => void;
}

/** Every focusable control the Tab trap cycles through inside an open dialog. */
export const FOCUSABLE_SELECTOR =
  'button:not([disabled]), input:not([disabled]), [role="radio"]:not([disabled]), [tabindex]:not([tabindex="-1"]), a[href], select, textarea';

/** The pref-row elements of the four entry sections (built per layout). */
export interface SettingsRowSet {
  pairedRow: PrefRowBase;
  clusterRow: PrefRowBase;
  syncRows: PrefRowBase[];
  retentionRow: PrefRowBase;
  backupRow: PrefRowBase;
  diagnosticsRow: PrefRowBase;
  setupRow: PrefRowBase;
}

export interface SettingsParts extends SettingsRowSet {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  sections: HTMLDivElement;
  footer: HTMLElement;
  athleteCard: SettingsCard;
  ftpCard: SettingsCard;
  maxHrCard: SettingsCard;
  powerZonesCard: SettingsCard;
  powerList: HTMLUListElement;
  sweetSpot: HTMLParagraphElement;
  sweetSpotText: HTMLSpanElement;
  zonesCard: SettingsCard;
  // The Backup & restore dialog (issue 677)
  backupShell: DialogShell;
  backupForm: DialogForm;
  backupFields: HTMLDivElement;
  backupCaption: HTMLParagraphElement;
  backupNowButton: HTMLElement;
  backupRestoreButton: ButtonSecondary;
  backupRestoreStartersButton: ButtonSecondary;
  starterStatus: HTMLParagraphElement;
  starterError: HTMLParagraphElement;
  zonesHost: HTMLDivElement;
  zonesEmpty: HTMLParagraphElement;
  errorView: EmptyState;
  // issue 497: the section hosts whose visibility depends on the tolerant
  // reads and the row hosts the layout switch rebuilds.
  devicesSection: HTMLElement;
  syncSection: HTMLElement;
  syncNote: HTMLParagraphElement;
  devicesRows: HTMLDivElement;
  syncRowsHost: HTMLDivElement;
  privacyRows: HTMLDivElement;
  appRows: HTMLDivElement;
  // Athlete-name dialog
  athleteShell: DialogShell;
  athleteForm: DialogForm;
  athleteInput: HTMLInputElement;
  athleteHint: HTMLParagraphElement;
  athleteError: HTMLParagraphElement;
  // FTP dialog
  ftpShell: DialogShell;
  ftpForm: DialogForm;
  ftpStepper: FtpStepper;
  ftpHint: HTMLParagraphElement;
  ftpError: HTMLParagraphElement;
  // Max-HR dialog
  maxHrShell: DialogShell;
  maxHrForm: DialogForm;
  maxHrModeControl: SegmentedControl;
  maxHrMeasured: HTMLDivElement;
  bpmLabel: HTMLParagraphElement;
  bpmInput: HTMLInputElement;
  bpmUnit: HTMLSpanElement;
  maxHrEstimate: HTMLDivElement;
  ageLabel: HTMLParagraphElement;
  ageLabelText: HTMLSpanElement;
  ageInput: HTMLInputElement;
  ageHint: HTMLSpanElement;
  estimateButton: ButtonSecondary;
  estimateNote: HTMLParagraphElement;
  estimateResult: HTMLParagraphElement;
  maxHrError: HTMLParagraphElement;
  // Retention dialog
  retentionShell: DialogShell;
  retentionForm: DialogForm;
  policyGroup: HTMLDivElement;
  policyRows: HTMLButtonElement[];
  consequence: HTMLParagraphElement;
  retentionRule: HTMLParagraphElement;
  deleteButton: ButtonSecondary;
  retentionError: HTMLParagraphElement;
  // Delete confirmation (inside the retention dialog)
  deleteShell: DialogShell;
  deleteDialog: DialogDanger;
  deleteError: HTMLParagraphElement;
}

export function attach(host: HTMLElement, node: HTMLElement): void {
  if (node.parentElement !== host) host.append(node);
}

export function detach(host: HTMLElement, node: HTMLElement): void {
  if (node.parentElement === host) node.remove();
}

/**
 * Build the nine entry rows for one layout (issue 497): the phone's
 * `<sb-pref-row-phone>` or the laptop's `<sb-pref-row-wide>`. Label and
 * action name are static; value, `hidden` and `data-credential-state` are
 * applied per render.
 */
export function createSettingsRowSet(
  wide: boolean,
  devicesHost: HTMLDivElement,
  syncHost: HTMLDivElement,
  privacyHost: HTMLDivElement,
  appHost: HTMLDivElement
): SettingsRowSet {
  const make = (className: string): PrefRowBase => {
    const row = wide
      ? (document.createElement("sb-pref-row-wide") as PrefRowWide)
      : (document.createElement("sb-pref-row-phone") as PrefRowPhone);
    row.classList.add(className);
    return row;
  };
  const pairedRow = make("sb-screen-settings__paired-devices");
  pairedRow.applyProps({
    label: t("screens.settings.rows.pairedDevices"),
    value: "",
    action: SETTINGS_ACTIONS.openDevices
  });
  pairedRow.hidden = true;
  const clusterRow = make("sb-screen-settings__cluster");
  clusterRow.applyProps({
    label: t("screens.settings.rows.cluster"),
    value: "",
    action: SETTINGS_ACTIONS.openCluster
  });
  clusterRow.hidden = true;
  const syncRows: PrefRowBase[] = SYNC_PROVIDERS.map((destination: SyncProvider) => {
    const row = make("sb-screen-settings__sync-row");
    row.dataset.destination = destination;
    row.applyProps({
      label: destinationLabel(destination),
      value: "",
      action: SETTINGS_ACTIONS.openSync
    });
    row.hidden = true;
    return row;
  });

  const retentionRow = make("sb-screen-settings__retention");
  retentionRow.applyProps({
    label: t("screens.settings.rows.retention"),
    value: "",
    action: SETTINGS_ACTIONS.editRetention
  });
  retentionRow.hidden = true;

  const backupRow = make("sb-screen-settings__backup");
  backupRow.applyProps({
    label: t("screens.settings.rows.backup"),
    value: "",
    action: SETTINGS_ACTIONS.openBackup
  });
  backupRow.hidden = true;

  const diagnosticsRow = make("sb-screen-settings__diagnostics");
  diagnosticsRow.applyProps({
    label: t("screens.settings.rows.diagnostics"),
    value: "",
    action: SETTINGS_ACTIONS.openDiagnostics
  });
  const setupRow = make("sb-screen-settings__setup");
  setupRow.applyProps({
    label: t("screens.settings.rows.setup"),
    value: "",
    action: SETTINGS_ACTIONS.openSetup
  });

  devicesHost.replaceChildren(pairedRow, clusterRow);
  syncHost.replaceChildren(...syncRows);
  privacyHost.replaceChildren(retentionRow, backupRow);
  appHost.replaceChildren(diagnosticsRow, setupRow);
  return {
    pairedRow,
    clusterRow,
    syncRows,
    retentionRow,
    backupRow,
    diagnosticsRow,
    setupRow
  };
}

export function createSettingsParts(
  host: HTMLElement,
  wide: boolean,
  handlers: SettingsPartHandlers
): SettingsParts {
  const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
  header.classList.add("sb-screen-settings__header");
  header.applyProps({ title: t("screens.settings.title"), back: true });

  const body = document.createElement("div");
  body.className = "sb-screen-settings__body";
  const sections = document.createElement("div");
  sections.className = "sb-screen-settings__sections";

  // ---- the ATHLETE cards of one template ----------------------------------
  const athleteCard = document.createElement("sb-settings-card") as SettingsCard;
  athleteCard.classList.add("sb-screen-settings__athlete-name");
  const ftpCard = document.createElement("sb-settings-card") as SettingsCard;
  ftpCard.classList.add("sb-screen-settings__ftp");
  const maxHrCard = document.createElement("sb-settings-card") as SettingsCard;
  maxHrCard.classList.add("sb-screen-settings__max-hr");
  const powerZonesCard = document.createElement("sb-settings-card") as SettingsCard;
  powerZonesCard.classList.add("sb-screen-settings__power-zones");
  const zonesCard = document.createElement("sb-settings-card") as SettingsCard;
  zonesCard.classList.add("sb-screen-settings__zones");

  const powerList = document.createElement("ul");
  powerList.className = "sb-screen-settings__power-list";
  const sweetSpot = document.createElement("p");
  sweetSpot.className = "sb-screen-settings__sweet-spot";
  sweetSpot.dataset.band = "ss";
  sweetSpot.hidden = true;
  const sweetSpotKey = document.createElement("span");
  sweetSpotKey.className = "sb-screen-settings__sweet-spot-key";
  sweetSpotKey.setAttribute("aria-hidden", "true");
  const sweetSpotTextEl = document.createElement("span");
  sweetSpotTextEl.className = "sb-screen-settings__sweet-spot-text";
  sweetSpot.append(sweetSpotKey, sweetSpotTextEl);
  powerZonesCard.bodySlot.append(powerList, sweetSpot);

  const zonesHost = document.createElement("div");
  zonesHost.className = "sb-screen-settings__zones-host";
  const zonesEmpty = document.createElement("p");
  zonesEmpty.className = "sb-screen-settings__zones-empty";
  zonesEmpty.hidden = true;
  zonesCard.bodySlot.append(zonesEmpty, zonesHost);

  // ---- the five labelled sections (issue 497) -----------------------------
  const section = (key: string, labelKey: StringKey): HTMLElement => {
    const root = document.createElement("section");
    root.className = "sb-screen-settings__section";
    root.dataset.section = key;
    const label = document.createElement("sb-section-label") as SectionLabel;
    label.id = `sb-settings-section-${key}`;
    label.classList.add("sb-screen-settings__section-label");
    label.applyProps({ label: t(labelKey) });
    root.setAttribute("aria-labelledby", label.id);
    root.append(label);
    return root;
  };
  const rowsHost = (): HTMLDivElement => {
    const host = document.createElement("div");
    host.className = "sb-screen-settings__rows";
    return host;
  };

  const athleteSection = section("athlete", "screens.settings.sections.athlete");
  const athleteCards = document.createElement("div");
  athleteCards.className = "sb-screen-settings__cards";
  athleteCards.append(athleteCard, ftpCard, maxHrCard, powerZonesCard, zonesCard);
  athleteSection.append(athleteCards);

  const devicesSection = section("devices", "screens.settings.sections.devices");
  const devicesRows = rowsHost();
  devicesSection.append(devicesRows);
  devicesSection.hidden = true;

  const syncSection = section("sync", "screens.settings.sections.sync");
  const syncRowsHost = rowsHost();
  const syncNote = document.createElement("p");
  syncNote.className = "sb-screen-settings__note";
  syncNote.textContent = t("screens.settings.sections.syncNote");
  syncSection.append(syncRowsHost, syncNote);
  syncSection.hidden = true;

  const privacySection = section("privacy", "screens.settings.sections.privacy");
  const privacyRows = rowsHost();
  privacySection.append(privacyRows);

  const appSection = section("app", "screens.settings.sections.app");
  const appRows = rowsHost();
  appSection.append(appRows);

  sections.append(athleteSection, devicesSection, syncSection, privacySection, appSection);

  const footer = document.createElement("footer");
  footer.className = "sb-screen-settings__footer";
  const appName = document.createElement("span");
  appName.className = "sb-screen-settings__app-name";
  appName.textContent = t("app.name");
  const version = document.createElement("span");
  version.className = "sb-screen-settings__version";
  version.textContent = `${t("app.footer.version")} ${APP_VERSION}`;
  footer.append(appName, document.createTextNode(" "), version);

  body.append(sections, footer);

  const errorView = document.createElement("sb-empty-state") as EmptyState;
  errorView.classList.add("sb-screen-settings__error");
  errorView.hidden = true;

  // ---- Athlete-name dialog --------------------------------------------------
  const athleteShell = document.createElement("sb-dialog-shell") as DialogShell;
  athleteShell.classList.add(
    "sb-screen-settings__dialog-shell",
    "sb-screen-settings__athlete-name-shell"
  );
  athleteShell.dismissName = SETTINGS_ACTIONS.athleteNameCancel;
  const athleteForm = document.createElement("sb-dialog-form") as DialogForm;
  athleteForm.classList.add("sb-screen-settings__dialog-form");
  athleteShell.cardSlot.append(athleteForm);

  const athleteFields = document.createElement("div");
  athleteFields.className = "sb-screen-settings__fields";
  const athleteLabel = document.createElement("p");
  athleteLabel.className = "sb-screen-settings__field-label";
  athleteLabel.textContent = t("screens.settings.athleteNameDialog.fieldLabel");
  const athleteRow = document.createElement("div");
  athleteRow.className = "sb-screen-settings__stepper-row";
  const athleteInput = document.createElement("input");
  athleteInput.className = "sb-screen-settings__input";
  athleteInput.type = "text";
  athleteInput.maxLength = ATHLETE_NAME_MAX_CHARS;
  athleteInput.autocomplete = "off";
  athleteInput.setAttribute("aria-label", t("screens.settings.athleteNameDialog.aria"));
  athleteInput.addEventListener("input", handlers.onAthleteNameInput);
  athleteRow.append(athleteInput);

  const athleteHint = document.createElement("p");
  athleteHint.className = "sb-screen-settings__hint";
  const athleteError = document.createElement("p");
  athleteError.className = "sb-screen-settings__error-text";
  athleteError.setAttribute("role", "alert");
  athleteError.hidden = true;

  athleteFields.append(athleteLabel, athleteRow, athleteHint, athleteError);
  athleteForm.bodySlot.append(athleteFields);

  // ---- FTP dialog -----------------------------------------------------------
  const ftpShell = document.createElement("sb-dialog-shell") as DialogShell;
  ftpShell.classList.add("sb-screen-settings__dialog-shell", "sb-screen-settings__ftp-shell");
  ftpShell.dismissName = SETTINGS_ACTIONS.ftpCancel;
  const ftpForm = document.createElement("sb-dialog-form") as DialogForm;
  ftpForm.classList.add("sb-screen-settings__dialog-form");
  ftpShell.cardSlot.append(ftpForm);

  const ftpFields = document.createElement("div");
  ftpFields.className = "sb-screen-settings__fields";

  // The shared stepper (ui/src/lib/ftpStepper.ts) in editable mode: the
  // number field plus −5 / −1 / +1 / +5 across the full card width.
  const ftpStepper = document.createElement("sb-ftp-stepper") as FtpStepper;
  ftpStepper.editable = true;
  ftpStepper.addEventListener("input", handlers.onFtpInput);

  const ftpHint = document.createElement("p");
  ftpHint.className = "sb-screen-settings__hint";

  const ftpError = document.createElement("p");
  ftpError.className = "sb-screen-settings__error-text";
  ftpError.setAttribute("role", "alert");
  ftpError.hidden = true;

  ftpFields.append(ftpStepper, ftpHint, ftpError);
  ftpForm.bodySlot.append(ftpFields);

  // ---- Max-HR dialog --------------------------------------------------------
  const maxHrShell = document.createElement("sb-dialog-shell") as DialogShell;
  maxHrShell.classList.add("sb-screen-settings__dialog-shell", "sb-screen-settings__max-hr-shell");
  maxHrShell.dismissName = SETTINGS_ACTIONS.maxHrCancel;
  const maxHrForm = document.createElement("sb-dialog-form") as DialogForm;
  maxHrForm.classList.add("sb-screen-settings__dialog-form");
  maxHrShell.cardSlot.append(maxHrForm);

  const maxHrFields = document.createElement("div");
  maxHrFields.className = "sb-screen-settings__fields";

  const maxHrModeWrap = document.createElement("div");
  maxHrModeWrap.className = "sb-screen-settings__dialog-mode";
  const maxHrModeControl = document.createElement("sb-segmented-control") as SegmentedControl;
  maxHrModeWrap.append(maxHrModeControl);

  const maxHrMeasured = document.createElement("div");
  maxHrMeasured.className = "sb-screen-settings__fields sb-screen-settings__measured";
  const bpmLabel = document.createElement("p");
  bpmLabel.className = "sb-screen-settings__field-label";
  const bpmRow = document.createElement("div");
  bpmRow.className = "sb-screen-settings__stepper-row";
  const bpmInput = document.createElement("input");
  bpmInput.className = "sb-screen-settings__input";
  bpmInput.type = "number";
  bpmInput.inputMode = "numeric";
  bpmInput.min = "1";
  bpmInput.max = "255";
  bpmInput.step = "1";
  bpmInput.autocomplete = "off";
  bpmInput.setAttribute("aria-label", t("screens.settings.maxHrDialog.bpmAria"));
  bpmInput.addEventListener("input", handlers.onBpmInput);
  const bpmUnit = document.createElement("span");
  bpmUnit.className = "sb-screen-settings__unit";
  bpmRow.append(bpmInput, bpmUnit);
  maxHrMeasured.append(bpmLabel, bpmRow);

  const maxHrEstimate = document.createElement("div");
  maxHrEstimate.className = "sb-screen-settings__fields sb-screen-settings__estimate";
  const ageLabel = document.createElement("p");
  ageLabel.className = "sb-screen-settings__field-label";
  const ageLabelText = document.createElement("span");
  ageLabelText.className = "sb-screen-settings__field-label-text";
  const ageHint = document.createElement("span");
  ageHint.className = "sb-screen-settings__field-hint";
  ageLabel.append(ageLabelText, ageHint);
  const ageRow = document.createElement("div");
  ageRow.className = "sb-screen-settings__stepper-row";
  const ageInput = document.createElement("input");
  ageInput.className = "sb-screen-settings__input";
  ageInput.type = "number";
  ageInput.inputMode = "numeric";
  ageInput.step = "1";
  ageInput.autocomplete = "off";
  ageInput.setAttribute("aria-label", t("screens.settings.maxHrDialog.ageAria"));
  ageInput.addEventListener("input", handlers.onAgeInput);
  const estimateButton = document.createElement("sb-button-secondary") as ButtonSecondary;
  estimateButton.classList.add("sb-screen-settings__estimate");
  ageRow.append(ageInput, estimateButton);

  const estimateNote = document.createElement("p");
  estimateNote.className = "sb-screen-settings__hint";
  const estimateResult = document.createElement("p");
  estimateResult.className = "sb-screen-settings__result";
  estimateResult.hidden = true;
  maxHrEstimate.append(ageLabel, ageRow, estimateNote, estimateResult);

  const maxHrError = document.createElement("p");
  maxHrError.className = "sb-screen-settings__error-text";
  maxHrError.setAttribute("role", "alert");
  maxHrError.hidden = true;

  maxHrFields.append(maxHrModeWrap, maxHrMeasured, maxHrEstimate, maxHrError);
  maxHrForm.bodySlot.append(maxHrFields);

  // ---- Retention dialog ------------------------------------------------------
  const retentionShell = document.createElement("sb-dialog-shell") as DialogShell;
  retentionShell.classList.add(
    "sb-screen-settings__dialog-shell",
    "sb-screen-settings__retention-shell"
  );
  retentionShell.dismissName = SETTINGS_ACTIONS.retentionCancel;
  const retentionForm = document.createElement("sb-dialog-form") as DialogForm;
  retentionForm.classList.add("sb-screen-settings__dialog-form");
  retentionShell.cardSlot.append(retentionForm);

  const retentionFields = document.createElement("div");
  retentionFields.className = "sb-screen-settings__fields";

  const policyGroup = document.createElement("div");
  policyGroup.className = "sb-screen-settings__policy-group";
  policyGroup.setAttribute("role", "radiogroup");
  policyGroup.setAttribute("aria-label", t("screens.settings.retentionDialog.policyGroup"));

  const policyRows: HTMLButtonElement[] = [];
  for (const policy of RETENTION_POLICIES) {
    const row = document.createElement("button");
    row.type = "button";
    row.className = "sb-screen-settings__policy-row";
    row.setAttribute("role", "radio");
    row.setAttribute("aria-checked", "false");
    row.dataset.policy = policy;
    row.dataset.selected = "false";
    const radio = document.createElement("span");
    radio.className = "sb-screen-settings__policy-radio";
    radio.setAttribute("aria-hidden", "true");
    const label = document.createElement("span");
    label.className = "sb-screen-settings__policy-label";
    label.textContent = retentionPolicyLabel(policy);
    const caption = document.createElement("span");
    caption.className = "sb-screen-settings__policy-caption";
    caption.textContent = retentionPolicyCaption(policy);
    const text = document.createElement("span");
    text.className = "sb-screen-settings__policy-text";
    text.append(label, caption);
    row.append(radio, text);
    policyGroup.append(row);
    policyRows.push(row);
  }

  const consequence = document.createElement("p");
  consequence.className = "sb-screen-settings__consequence";
  consequence.hidden = true;

  const retentionRule = document.createElement("p");
  retentionRule.className = "sb-screen-settings__hint";

  const retentionActions = document.createElement("div");
  retentionActions.className = "sb-screen-settings__retention-actions";
  const deleteButton = document.createElement("sb-button-secondary") as ButtonSecondary;
  deleteButton.classList.add("sb-screen-settings__delete-old");
  retentionActions.append(deleteButton);

  const retentionError = document.createElement("p");
  retentionError.className = "sb-screen-settings__error-text";
  retentionError.setAttribute("role", "alert");
  retentionError.hidden = true;

  retentionFields.append(
    policyGroup,
    consequence,
    retentionRule,
    retentionActions,
    retentionError
  );
  retentionForm.bodySlot.append(retentionFields);

  // ---- Delete confirmation (DialogDanger inside its own DialogShell) --------
  const deleteShell = document.createElement("sb-dialog-shell") as DialogShell;
  deleteShell.classList.add("sb-screen-settings__delete-shell");
  deleteShell.dismissName = SETTINGS_ACTIONS.deleteCancel;
  const deleteDialog = document.createElement("sb-dialog-danger") as DialogDanger;
  const deleteError = document.createElement("p");
  deleteError.className = "sb-screen-settings__delete-error";
  deleteError.setAttribute("role", "alert");
  deleteError.hidden = true;
  deleteShell.cardSlot.append(deleteDialog, deleteError);

  // ---- Backup & restore dialog (issue 677) --------------------------------
  const backupShell = document.createElement("sb-dialog-shell") as DialogShell;
  backupShell.classList.add(
    "sb-screen-settings__dialog-shell",
    "sb-screen-settings__backup-shell"
  );
  backupShell.dismissName = SETTINGS_ACTIONS.backupClose;
  const backupForm = document.createElement("sb-dialog-form") as DialogForm;
  backupForm.classList.add("sb-screen-settings__dialog-form");
  backupShell.cardSlot.append(backupForm);

  const backupFields = document.createElement("div");
  backupFields.className = "sb-screen-settings__fields";
  const backupCaption = document.createElement("p");
  backupCaption.className = "sb-screen-settings__hint";
  const backupActions = document.createElement("div");
  backupActions.className = "sb-screen-settings__backup-actions";
  const backupRestoreButton = document.createElement("sb-button-secondary") as ButtonSecondary;
  backupRestoreButton.classList.add("sb-screen-settings__backup-action");
  const backupRestoreStartersButton =
    document.createElement("sb-button-secondary") as ButtonSecondary;
  backupRestoreStartersButton.classList.add("sb-screen-settings__backup-action");
  backupActions.append(backupRestoreButton, backupRestoreStartersButton);
  const starterStatus = document.createElement("p");
  starterStatus.className = "sb-screen-settings__starter-status";
  starterStatus.hidden = true;
  const starterError = document.createElement("p");
  starterError.className = "sb-screen-settings__starter-error";
  starterError.setAttribute("role", "alert");
  starterError.hidden = true;
  backupFields.append(backupCaption, backupActions, starterStatus, starterError);
  backupForm.bodySlot.append(backupFields);
  // The dialog's action-row primary is the `Back up now` button DialogForm
  // owns; bodySlot triggered its parts build, so the node exists here.
  const backupNowButton = backupForm.querySelector(".sb-dialog-form__primary") as HTMLElement;

  host.replaceChildren(header, body, errorView);
  const parts: SettingsParts = {
    header,
    body,
    sections,
    footer,
    athleteCard,
    ftpCard,
    maxHrCard,
    powerZonesCard,
    powerList,
    sweetSpot,
    sweetSpotText: sweetSpotTextEl,
    zonesCard,
    backupShell,
    backupForm,
    backupFields,
    backupCaption,
    backupNowButton,
    backupRestoreButton,
    backupRestoreStartersButton,
    starterStatus,
    starterError,
    zonesHost,
    zonesEmpty,
    errorView,
    devicesSection,
    syncSection,
    syncNote,
    devicesRows,
    syncRowsHost,
    privacyRows,
    appRows,
    ...createSettingsRowSet(wide, devicesRows, syncRowsHost, privacyRows, appRows),
    athleteShell,
    athleteForm,
    athleteInput,
    athleteHint,
    athleteError,
    ftpShell,
    ftpForm,
    ftpStepper,
    ftpHint,
    ftpError,
    maxHrShell,
    maxHrForm,
    maxHrModeControl,
    maxHrMeasured,
    bpmLabel,
    bpmInput,
    bpmUnit,
    maxHrEstimate,
    ageLabel,
    ageLabelText,
    ageInput,
    ageHint,
    estimateButton,
    estimateNote,
    estimateResult,
    maxHrError,
    retentionShell,
    retentionForm,
    policyGroup,
    policyRows,
    consequence,
    retentionRule,
    deleteButton,
    retentionError,
    deleteShell,
    deleteDialog,
    deleteError
  };
  return parts;
}
