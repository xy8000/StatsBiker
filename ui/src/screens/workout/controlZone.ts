// The compact control zone of the 04 Workout screen: the ScaleStepper, the
// free-ride / gear stepper, the target readout and the Next | Pause action
// bar (UI-13, WKT-26, WKT-29, LIVE-12).
import { t } from "../../copy/strings";
import type { LiveReadoutDto, SessionStateDto } from "../../ipc";
import { setHiddenIfChanged } from "../../lib/element";
import { formatWatts } from "../../lib/format";
import { WORKOUT_ACTIONS } from "./actions";
import { isLastBlock } from "./clock";
import type { WorkoutParts, WorkoutRenderState } from "./parts";
import {
  GEAR_MAX,
  GEAR_MIN,
  GEAR_STEP,
  headerTargetLabel,
  isFiniteNumber,
  targetReadoutW
} from "./readouts";

/** The control band: the scale, the manual target / gear stepper and readout. */
export function renderSteppers(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  state: WorkoutRenderState
): void {
  if (!state.freeRide && !state.hasResistance) renderScaleStepper(parts, dto);
  renderBandStepper(parts, dto, state);
  renderTargetReadout(parts, dto, live, state);
}

export function renderScaleStepper(parts: WorkoutParts, dto: SessionStateDto | null): void {
  // The footer/band stepper shows no `SCALE` word (operator report
  // 2026-12-20: "unten steht 'scale 100%' — scale streichen"): the value
  // with its `%` speaks for itself, and without the label the stepper is
  // the same 44 px box as Next/Pause and ERG/SIM on the footer line.
  parts.scale.applyProps({
    label: "",
    value: dto?.scalePercent ?? 100,
    canDecrease: dto === null ? null : dto.canScaleDown,
    canIncrease: dto === null ? null : dto.canScaleUp,
    decreaseName: WORKOUT_ACTIONS.scaleDown,
    increaseName: WORKOUT_ACTIONS.scaleUp
  });
}

export function renderBandStepper(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  state: WorkoutRenderState
): void {
  if (state.freeRide && state.hasFreeTarget && dto !== null && isFiniteNumber(dto.targetW)) {
    parts.freeStepper.applyProps({
      label: "",
      // The same element was the gear stepper a moment ago (SIM): the
      // accessible subject moves with the mode, so the watt target reads
      // `Increase POWER`, never a stale `RESISTANCE`.
      name: t("screens.workout.metric.power"),
      value: dto.targetW,
      unit: t("screens.workout.unit.power"),
      // No bounds line under the watt stepper (operator report 2026-12-20:
      // "25 bis 1500 Watt unten unter der Wattzahl ... weg damit").
      bounds: "",
      min: dto.freeTargetMinW,
      max: dto.freeTargetMaxW,
      step: dto.freeTargetStepW,
      decreaseName: WORKOUT_ACTIONS.freeTargetDown,
      increaseName: WORKOUT_ACTIONS.freeTargetUp
    });
    return;
  }
  if (state.gear === null) return;
  parts.freeStepper.applyProps({
    // No label line above the gear stepper (issue 349, operator report
    // 2026-12-24: „re-designe bitte die Resistance-Auswahl, sodass sie
    // nicht höher als die Watt-Anzahl ist. Es ist eigentlich klar, dass
    // hier Resistance eingestellt wird."): with the label hidden the
    // stepper is the same 44 px box as the ERG watt stepper right above
    // and the compact band keeps its 56 px in both modes (NFR-27). The
    // unit `/ 9` stays inline; `name` keeps the subject in the controls'
    // accessible names, which the hidden label no longer supplies.
    label: "",
    name: t("screens.workout.metric.resistance"),
    value: state.gear,
    unit: t("screens.workout.unit.resistance"),
    // No bounds line under the gear stepper either (same report).
    bounds: "",
    min: GEAR_MIN,
    max: GEAR_MAX,
    step: GEAR_STEP,
    decreaseName: WORKOUT_ACTIONS.resistanceDown,
    increaseName: WORKOUT_ACTIONS.resistanceUp
  });
}

export function renderTargetReadout(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  live: LiveReadoutDto | null,
  state: WorkoutRenderState
): void {
  if (state.freeRide && !state.hasFreeTarget) return;
  const label = headerTargetLabel(dto, live);
  const targetW = targetReadoutW(dto);
  setHiddenIfChanged(parts.targetLabel, label === "");
  parts.targetLabel.textContent = label;
  setHiddenIfChanged(parts.targetValue, targetW === null);
  parts.targetValue.textContent = targetW === null ? "" : formatWatts(targetW);
  setHiddenIfChanged(parts.target, label === "" && targetW === null);
}

export function renderActionBar(
  parts: WorkoutParts,
  dto: SessionStateDto | null,
  freeRide: boolean
): void {
  parts.actions.applyProps({
    secondaryLabel: freeRide ? "" : t("common.next"),
    secondaryAction: WORKOUT_ACTIONS.next,
    secondaryDisabled: !freeRide && isLastBlock(dto),
    primaryLabel: t("common.pause"),
    primaryAction: WORKOUT_ACTIONS.pause
  });
}
