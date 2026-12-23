//! The in-memory `TrainerGearWattsPort` double and the shared contract.
//!
//! [`trainer_gear_watts_port_contract`] is the suite every adapter runs
//! against its real store (the SQLite adapter calls it from
//! `tests/gear_watts_sqlite.rs`); the test at the bottom runs the same suite
//! against [`InMemoryTrainerGearWatts`], so the double and the adapter cannot
//! drift apart.

use std::collections::BTreeMap;

use sb_domain::{DeviceId, GearLevel, GearWattModel, Watt};
use sb_ports::{PortError, TrainerGearWattsPort};

/// In-memory `TrainerGearWattsPort`: one model per device, replacement in one
/// step, clear idempotent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryTrainerGearWatts {
    models: BTreeMap<String, GearWattModel>,
}

impl InMemoryTrainerGearWatts {
    pub fn new() -> Self {
        Self::default()
    }
}

impl TrainerGearWattsPort for InMemoryTrainerGearWatts {
    fn load_trainer_gear_watts(&self, device_id: &DeviceId) -> Result<GearWattModel, PortError> {
        Ok(self
            .models
            .get(device_id.as_str())
            .cloned()
            .unwrap_or_default())
    }

    fn store_trainer_gear_watts(
        &mut self,
        device_id: &DeviceId,
        model: &GearWattModel,
    ) -> Result<GearWattModel, PortError> {
        if device_id.as_str().trim().is_empty() {
            return Err(PortError::Store(
                "trainer_gear_watts.device_id must not be empty".into(),
            ));
        }
        for (_, watts) in model.entries() {
            if watts.value() == 0 {
                return Err(PortError::Store(
                    "trainer_gear_watts.watts must be greater than zero".into(),
                ));
            }
        }
        self.models
            .insert(device_id.as_str().to_owned(), model.clone());
        self.load_trainer_gear_watts(device_id)
    }

    fn clear_trainer_gear_watts(&mut self, device_id: &DeviceId) -> Result<(), PortError> {
        self.models.remove(device_id.as_str());
        Ok(())
    }
}

/// The `TrainerGearWattsPort` contract (WKT-26, operator decision 2026-12-23).
///
/// `fresh` returns a new store in its fresh-install state; `reopen` returns a
/// new handle over the store `fresh` last opened, proving persistence across a
/// restart. Every point runs on its own instance.
pub fn trainer_gear_watts_port_contract(
    mut fresh: impl FnMut() -> Box<dyn TrainerGearWattsPort>,
    mut reopen: impl FnMut() -> Box<dyn TrainerGearWattsPort>,
) {
    let trainer = DeviceId::new("sb-gear-contract-kickr");
    let gear = |value: u8| GearLevel::new(value).unwrap();
    let watt = |value: u16| Watt::new(value).unwrap();

    // 1. A fresh store has learned nothing: an empty model, never a default.
    {
        let port = fresh();
        assert!(
            port.load_trainer_gear_watts(&trainer)
                .expect("a fresh store loads")
                .is_empty(),
            "a fresh store has no learned gear wattage"
        );
    }

    // 2. Storing a model returns exactly what was stored and persists across
    //    reopen.
    {
        let mut port = fresh();
        let model = GearWattModel::from_pairs([
            (gear(2), watt(150)),
            (gear(5), watt(310)),
            (gear(9), watt(620)),
        ]);
        let stored = port
            .store_trainer_gear_watts(&trainer, &model)
            .expect("the model stores");
        assert_eq!(stored, model, "store returns the stored model after commit");
        let reopened = reopen();
        assert_eq!(
            reopened
                .load_trainer_gear_watts(&trainer)
                .expect("reopen loads"),
            model,
            "the learned model survives a reopen"
        );
    }

    // 3. Storing replaces the model of that device only; another trainer keeps
    //    its own map.
    {
        let mut port = fresh();
        let other = DeviceId::new("sb-gear-contract-other");
        let first = GearWattModel::from_pairs([(gear(2), watt(150)), (gear(3), watt(200))]);
        port.store_trainer_gear_watts(&trainer, &first)
            .expect("first model stores");
        port.store_trainer_gear_watts(&other, &first)
            .expect("other model stores");
        let second = GearWattModel::from_pairs([(gear(4), watt(260))]);
        port.store_trainer_gear_watts(&trainer, &second)
            .expect("replacement stores");
        assert_eq!(
            port.load_trainer_gear_watts(&trainer).unwrap(),
            second,
            "the stored model is replaced, not merged row-wise"
        );
        assert_eq!(
            port.load_trainer_gear_watts(&other).unwrap(),
            first,
            "another trainer's model is untouched"
        );
    }

    // 4. Clearing drops the device's rows and is idempotent.
    {
        let mut port = fresh();
        let model = GearWattModel::from_pairs([(gear(1), watt(95))]);
        port.store_trainer_gear_watts(&trainer, &model)
            .expect("model stores");
        port.clear_trainer_gear_watts(&trainer)
            .expect("clear succeeds");
        assert!(
            port.load_trainer_gear_watts(&trainer)
                .expect("load after clear")
                .is_empty(),
            "clear drops every row of the device"
        );
        port.clear_trainer_gear_watts(&trainer)
            .expect("a second clear is idempotent");
    }

    // 5. All ten gears round-trip deterministically.
    {
        let mut port = fresh();
        let model = GearWattModel::from_pairs(
            (0..=9u8).map(|value| (gear(value), watt(50 * u16::from(value) + 10))),
        );
        port.store_trainer_gear_watts(&trainer, &model)
            .expect("all ten gears store");
        assert_eq!(
            port.load_trainer_gear_watts(&trainer).unwrap(),
            model,
            "every gear 0..=9 round-trips"
        );
    }

    // 6. An empty device id and a zero wattage are refused loudly.
    {
        let mut port = fresh();
        let empty = DeviceId::new("");
        assert!(matches!(
            port.store_trainer_gear_watts(&empty, &GearWattModel::new()),
            Err(PortError::Store(_))
        ));
        let mut zero = GearWattModel::new();
        zero.learn(gear(2), Watt::ZERO);
        assert!(matches!(
            port.store_trainer_gear_watts(&trainer, &zero),
            Err(PortError::Store(_))
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn the_in_memory_double_satisfies_the_contract() {
        struct Handle(Rc<RefCell<InMemoryTrainerGearWatts>>);
        impl TrainerGearWattsPort for Handle {
            fn load_trainer_gear_watts(
                &self,
                device_id: &DeviceId,
            ) -> Result<GearWattModel, PortError> {
                self.0.borrow().load_trainer_gear_watts(device_id)
            }

            fn store_trainer_gear_watts(
                &mut self,
                device_id: &DeviceId,
                model: &GearWattModel,
            ) -> Result<GearWattModel, PortError> {
                self.0
                    .borrow_mut()
                    .store_trainer_gear_watts(device_id, model)
            }

            fn clear_trainer_gear_watts(&mut self, device_id: &DeviceId) -> Result<(), PortError> {
                self.0.borrow_mut().clear_trainer_gear_watts(device_id)
            }
        }
        // Every point starts empty: `fresh` gives a new double and points
        // `reopen` at the same instance.
        let current: Rc<RefCell<Rc<RefCell<InMemoryTrainerGearWatts>>>> = Rc::new(RefCell::new(
            Rc::new(RefCell::new(InMemoryTrainerGearWatts::new())),
        ));
        trainer_gear_watts_port_contract(
            {
                let current = Rc::clone(&current);
                move || {
                    let inner = Rc::new(RefCell::new(InMemoryTrainerGearWatts::new()));
                    *current.borrow_mut() = Rc::clone(&inner);
                    Box::new(Handle(inner))
                }
            },
            {
                let current = Rc::clone(&current);
                move || Box::new(Handle(Rc::clone(&current.borrow())))
            },
        );
    }
}
