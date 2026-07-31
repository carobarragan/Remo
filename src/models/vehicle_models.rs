//! src/models/vehicle_models.rs
//! Vehicle row and the pure compatibility derivation (§2.3): which tow equipment fits.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::enums::{
    capability_enum::Capability, drivetrain_enum::Drivetrain, fuel_type_enum::FuelType,
    tow_type_enum::TowType, transmission_enum::Transmission, vehicle_class_enum::VehicleClass,
};

/// A vehicle as stored in the `vehicle` table.
#[derive(Debug, Clone, FromRow)]
pub struct Vehicle {
    /// Primary key.
    pub id: Uuid,
    /// Normalized plate (see [`crate::models::plate_models::Plate`]).
    pub plate: String,
    /// Broad class.
    #[sqlx(try_from = "String")]
    pub class: VehicleClass,
    /// Fuel/propulsion.
    #[sqlx(try_from = "String")]
    pub fuel: FuelType,
    /// Drive configuration.
    #[sqlx(try_from = "String")]
    pub drivetrain: Drivetrain,
    /// Gearbox type.
    #[sqlx(try_from = "String")]
    pub transmission: Transmission,
    /// Low/sport clearance (needs low-angle ramps).
    pub low_clearance: bool,
    /// Creation timestamp.
    pub dttm_created: DateTime<Utc>,
    /// Last update timestamp.
    pub dttm_updated: DateTime<Utc>,
}

/// Raw attributes to upsert a vehicle (no id/timestamps).
#[derive(Debug, Clone)]
pub struct NewVehicle {
    /// Normalized plate — the upsert key.
    pub plate: String,
    /// Broad class.
    pub class: VehicleClass,
    /// Fuel/propulsion.
    pub fuel: FuelType,
    /// Drive configuration.
    pub drivetrain: Drivetrain,
    /// Gearbox type.
    pub transmission: Transmission,
    /// Low/sport clearance.
    pub low_clearance: bool,
}

impl Vehicle {
    /// Tow equipment that fits this vehicle, derived from its attributes (§2.3). Never empty.
    #[must_use]
    pub fn required_tow_types(&self) -> BTreeSet<TowType> {
        match self.class {
            VehicleClass::Motorcycle => BTreeSet::from([TowType::Motorcycle]),
            VehicleClass::HeavyVehicle => BTreeSet::from([TowType::HeavyDuty]),
            VehicleClass::Car => self.car_tow_types(),
        }
    }

    /// Capabilities this vehicle demands from a unit/operator (§2.2), orthogonal to tow type.
    #[must_use]
    pub fn capabilities_needed(&self) -> BTreeSet<Capability> {
        let ev = matches!(self.fuel, FuelType::Electric | FuelType::PluginHybrid);
        let heavy = self.class == VehicleClass::HeavyVehicle;
        [
            (ev, Capability::EvCertified),
            (self.low_clearance, Capability::LowClearanceRamps),
            (heavy, Capability::HeavyLoad),
        ]
        .into_iter()
        .filter_map(|(needed, capability)| needed.then_some(capability))
        .collect()
    }
}

/// Private derivation helpers.
impl Vehicle {
    /// Tow types for a passenger car: flatbed-only when the drivetrain/fuel/gearbox forbid rolling.
    fn car_tow_types(&self) -> BTreeSet<TowType> {
        // Electric/plug-in, AWD, or automatic → flatbed only (conservative, §2.3 caveat).
        let flatbed_only = matches!(self.fuel, FuelType::Electric | FuelType::PluginHybrid)
            || self.drivetrain == Drivetrain::Awd
            || self.transmission == Transmission::Automatic;
        match flatbed_only {
            true => BTreeSet::from([TowType::Flatbed]),
            false => BTreeSet::from([TowType::Flatbed, TowType::WheelLift]),
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::collections::BTreeSet;

    // ── required_tow_types ─────────────────────────────────────────────────────

    /// Scenario:
    /// A vehicle with attributes covering each row of the compatibility matrix (§2.3)
    /// Expectation:
    /// The derived required_tow_types set matches the matrix exactly
    #[rstest]
    #[case(make_vehicle(VehicleClass::Motorcycle, FuelType::Combustion, Drivetrain::Rwd, Transmission::Manual, false), &[TowType::Motorcycle])]
    #[case(make_vehicle(VehicleClass::HeavyVehicle, FuelType::Combustion, Drivetrain::Rwd, Transmission::Manual, false), &[TowType::HeavyDuty])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Electric, Drivetrain::Fwd, Transmission::Automatic, false), &[TowType::Flatbed])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Awd, Transmission::Manual, false), &[TowType::Flatbed])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Fwd, Transmission::Automatic, false), &[TowType::Flatbed])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Fwd, Transmission::Manual, false), &[TowType::Flatbed, TowType::WheelLift])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Rwd, Transmission::Manual, false), &[TowType::Flatbed, TowType::WheelLift])]
    fn when_deriving_required_tow_types_should_match_matrix(
        #[case] vehicle: Vehicle,
        #[case] expected: &[TowType],
    ) {
        let expected: BTreeSet<TowType> = expected.iter().copied().collect();
        assert_eq!(expected, vehicle.required_tow_types());
    }

    /// Scenario:
    /// Any vehicle
    /// Expectation:
    /// required_tow_types is never empty (invariant §11.8)
    #[rstest]
    #[case(make_vehicle(
        VehicleClass::Car,
        FuelType::Combustion,
        Drivetrain::Fwd,
        Transmission::Manual,
        false
    ))]
    #[case(make_vehicle(
        VehicleClass::Motorcycle,
        FuelType::Electric,
        Drivetrain::Awd,
        Transmission::Automatic,
        true
    ))]
    fn when_deriving_required_tow_types_should_never_be_empty(#[case] vehicle: Vehicle) {
        assert!(!vehicle.required_tow_types().is_empty());
    }

    // ── capabilities_needed ────────────────────────────────────────────────────

    /// Scenario:
    /// Attributes that each trigger one capability
    /// Expectation:
    /// The derived capabilities_needed set matches §2.2
    #[test]
    fn when_deriving_capabilities_should_match_attributes() {
        let ev = make_vehicle(
            VehicleClass::Car,
            FuelType::Electric,
            Drivetrain::Fwd,
            Transmission::Automatic,
            false,
        );
        assert_eq!(
            BTreeSet::from([Capability::EvCertified]),
            ev.capabilities_needed()
        );

        let low = make_vehicle(
            VehicleClass::Car,
            FuelType::Combustion,
            Drivetrain::Fwd,
            Transmission::Manual,
            true,
        );
        assert_eq!(
            BTreeSet::from([Capability::LowClearanceRamps]),
            low.capabilities_needed()
        );

        let heavy = make_vehicle(
            VehicleClass::HeavyVehicle,
            FuelType::Combustion,
            Drivetrain::Rwd,
            Transmission::Manual,
            false,
        );
        assert_eq!(
            BTreeSet::from([Capability::HeavyLoad]),
            heavy.capabilities_needed()
        );

        let plain = make_vehicle(
            VehicleClass::Car,
            FuelType::Combustion,
            Drivetrain::Fwd,
            Transmission::Manual,
            false,
        );
        assert!(plain.capabilities_needed().is_empty());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`Vehicle`] stub with the given attributes for use in derivation tests.
    fn make_vehicle(
        class: VehicleClass,
        fuel: FuelType,
        drivetrain: Drivetrain,
        transmission: Transmission,
        low_clearance: bool,
    ) -> Vehicle {
        use chrono::TimeZone;
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: "AB123CD".to_string(),
            class,
            fuel,
            drivetrain,
            transmission,
            low_clearance,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
