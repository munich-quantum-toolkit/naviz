//! Load JSON architecture files.

use super::{
    error::{Error, ErrorKind},
    position::Position,
};
use crate::input::lexer::{token::token, Token};
use fraction::{BigUint, CheckedAdd, CheckedMul, DynaFraction, Fraction, ToPrimitive};
use itertools::Itertools;
use serde::{
    de::{
        value::MapAccessDeserializer, DeserializeOwned, Error as _, IgnoredAny, MapAccess, Visitor,
    },
    Deserialize, Deserializer,
};
use serde_json::Number;
use std::{
    collections::{HashMap, HashSet},
    fmt,
    marker::PhantomData,
};

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone)]
pub struct ArchitectureConfig {
    pub name: String,
    pub movement: MovementConfig,
    pub time: TimeConfig,
    pub distance: DistanceConfig,
    pub zone: HashMap<String, ZoneConfig>,
    pub trap: HashMap<String, TrapConfig>,
}

// Serde also accepts positional arrays for structs. Architecture records
// require named fields so that, for example, [30] cannot stand for movement.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Record<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Record<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }
        input.deserialize_map(Record(PhantomData))
    }
}

fn records<'de, D: Deserializer<'de>, T: Deserialize<'de>>(input: D) -> Result<Vec<T>, D::Error> {
    let entries = Vec::<Object<T>>::deserialize(input)?;
    if entries.is_empty() {
        return Err(D::Error::custom("expected at least one entry"));
    }
    Ok(entries.into_iter().map(|Object(entry)| entry).collect())
}

/// Check the compact layout before expanding arrays into individual traps.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchitectureFile {
    version: u64,
    name: String,
    movement: Object<MovementConfig>,
    time: Object<TimeConfig>,
    distance: Object<DistanceConfig>,
    #[serde(default, deserialize_with = "records")]
    zones: Vec<Zone>,
    #[serde(default, deserialize_with = "records")]
    traps: Vec<Trap>,
    #[serde(default, deserialize_with = "records")]
    storage: Vec<Array>,
    #[serde(default, deserialize_with = "records")]
    array_pairs: Vec<ArrayPair>,
    // Ignore compiler settings during playback.
    #[serde(default, rename = "native_gates")]
    _native_gates: IgnoredAny,
    #[serde(default, rename = "aods")]
    _aods: IgnoredAny,
    #[serde(default, rename = "operation_duration")]
    _operation_duration: IgnoredAny,
    #[serde(default, rename = "operation_fidelity")]
    _operation_fidelity: IgnoredAny,
    #[serde(default, rename = "qubit_spec")]
    _qubit_spec: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrayPair {
    id: Option<u64>,
    arrays: [Object<Array>; 2],
}

#[derive(Default, Deserialize)]
enum Role {
    #[default]
    #[serde(rename = "cz")]
    Cz,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Zone {
    id: String,
    #[serde(default, rename = "role")]
    _role: Role,
    #[serde(deserialize_with = "point")]
    from: Position,
    #[serde(deserialize_with = "point")]
    to: Position,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trap {
    id: String,
    #[serde(deserialize_with = "point")]
    position: Position,
}

// Read speed and time as f64. Keep the original decimal digits for positions
// and the interaction radius because rounding can change which atoms interact.
fn playback_value(number: &Number) -> Option<f64> {
    number
        .as_f64()
        .filter(|v| (1e-19..u64::MAX as f64).contains(v))
}

fn positive<'de, D: Deserializer<'de>>(input: D) -> Result<f64, D::Error> {
    playback_value(&Number::deserialize(input)?)
        .ok_or_else(|| D::Error::custom("expected a positive number in the playback range"))
}

fn decimal(number: &Number) -> Option<DynaFraction<u64>> {
    let literal = number.as_str();
    let Some((mantissa, exponent)) = literal.split_once(['e', 'E']) else {
        return literal.parse().ok();
    };
    let value: DynaFraction<u64> = mantissa.parse().ok()?;
    let exponent: i32 = exponent.parse().ok()?;
    // A larger exponent cannot yield a nonzero coordinate in a u64 ratio.
    if exponent.unsigned_abs() as usize > mantissa.len() + 19 {
        return None;
    }
    let power = BigUint::from(10u8).pow(exponent.unsigned_abs());
    let factor = DynaFraction::new(power, 1u64);
    Some(if exponent < 0 {
        value / factor
    } else {
        value * factor
    })
}

fn radius<'de, D: Deserializer<'de>>(input: D) -> Result<DynaFraction<u64>, D::Error> {
    let number = Number::deserialize(input)?;
    playback_value(&number)
        .and_then(|_| decimal(&number))
        .ok_or_else(|| D::Error::custom("expected an interaction radius in the playback range"))
}

fn point<'de, D: Deserializer<'de>>(input: D) -> Result<Position, D::Error> {
    let [x, y] = <[Number; 2]>::deserialize(input)?;
    let coordinate = |n: &Number| {
        let DynaFraction::Rational(sign, ratio) = decimal(n)? else {
            return None;
        };
        let (numerator, denominator) = ratio.into();
        Fraction::new_generic(sign, numerator.to_u64()?, denominator.to_u64()?)
    };
    coordinate(&x)
        .zip(coordinate(&y))
        .ok_or_else(|| D::Error::custom("coordinate exceeds playback range"))
}

fn read_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Error> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    serde_json::from_slice(bytes).map_err(|error| ErrorKind::InvalidArchitectureJson(error).into())
}

impl ArchitectureConfig {
    /// Read the architecture name from JSON bytes without expanding the trap arrays.
    pub fn name_from_json(bytes: &[u8]) -> Result<String, Error> {
        #[derive(Deserialize)]
        struct Label {
            name: String,
        }
        Ok(read_json::<Label>(bytes)?.name)
    }

    /// Load an architecture from JSON bytes and expand its trap arrays.
    pub fn from_json(bytes: &[u8]) -> Result<Self, Error> {
        let Object(file) = read_json::<Object<ArchitectureFile>>(bytes)?;
        if file.version != 1 {
            return Err(ErrorKind::Invalid("unsupported architecture version").into());
        }
        let mut architecture = Self {
            name: file.name,
            movement: file.movement.0,
            time: file.time.0,
            distance: file.distance.0,
            zone: HashMap::new(),
            trap: HashMap::new(),
        };
        for Zone { id, from, to, .. } in file.zones {
            let mut input = id.as_str();
            if !matches!(token(&mut input), Ok(Token::Identifier(_))) || !input.is_empty() {
                return Err(
                    ErrorKind::Invalid("expected a zone ID usable as a gate target").into(),
                );
            }
            if from.0 > to.0 || from.1 > to.1 {
                return Err(ErrorKind::Invalid("reversed zone bounds").into());
            }
            if architecture
                .zone
                .insert(id, ZoneConfig { from, to })
                .is_some()
            {
                return Err(ErrorKind::Invalid("duplicate zone ID").into());
            }
        }
        for Trap { id, position } in file.traps {
            if architecture
                .trap
                .insert(id, TrapConfig { position })
                .is_some()
            {
                return Err(ErrorKind::Invalid("duplicate trap ID").into());
            }
        }
        let mut layout = Layout::default();
        for array in file.storage {
            layout.add(array)?;
        }
        let mut pair_ids = HashSet::new();
        for pair in file.array_pairs {
            if pair.id.is_some_and(|id| !pair_ids.insert(id)) {
                return Err(ErrorKind::Invalid("duplicate array pair ID").into());
            }
            let [Object(a), Object(b)] = pair.arrays;
            if a.rows != b.rows || a.columns != b.columns {
                return Err(
                    ErrorKind::Invalid("paired arrays must have matching dimensions").into(),
                );
            }
            layout.add(a)?;
            layout.add(b)?;
        }
        if let Some(mut global) = layout.bounds.take() {
            for (id, trap) in &architecture.trap {
                if layout.generates(id) {
                    return Err(ErrorKind::Invalid("duplicate trap ID").into());
                }
                global.include(trap.position);
            }
            if architecture.zone.insert("global".into(), global).is_some() {
                return Err(
                    ErrorKind::Invalid("global is reserved for the architecture bounds").into(),
                );
            }
            architecture
                .trap
                .try_reserve(layout.capacity)
                .map_err(|_| ErrorKind::Invalid("array is too large"))?;
            for array in layout.arrays.into_values() {
                array.expand(&mut architecture.trap)?;
            }
        } else if architecture.zone.is_empty() {
            return Err(ErrorKind::MissingField("zone").into());
        }
        if architecture.trap.is_empty() {
            return Err(ErrorKind::MissingField("trap or array").into());
        }
        Ok(architecture)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Array {
    id: u64,
    rows: u64,
    columns: u64,
    #[serde(deserialize_with = "point")]
    origin: Position,
    #[serde(deserialize_with = "point")]
    spacing: Position,
}

fn coordinate(origin: Fraction, spacing: Fraction, index: u64) -> Result<Fraction, Error> {
    if let (Some(base), Some(step)) = (origin.to_u64(), spacing.to_u64()) {
        step.checked_mul(index)
            .and_then(|offset| base.checked_add(offset))
            .map(Fraction::from)
    } else {
        spacing
            .checked_mul(&Fraction::from(index))
            .and_then(|offset| origin.checked_add(&offset))
    }
    .ok_or_else(|| ErrorKind::Invalid("array exceeds coordinate range").into())
}

impl Array {
    fn expand(self, traps: &mut HashMap<String, TrapConfig>) -> Result<(), Error> {
        for r in 0..self.rows {
            let y = coordinate(self.origin.1, self.spacing.1, r)?;
            for c in 0..self.columns {
                let x = coordinate(self.origin.0, self.spacing.0, c)?;
                let trap = TrapConfig { position: (x, y) };
                traps.insert(format!("trap{}_{r}_{c}", self.id), trap);
            }
        }
        Ok(())
    }
}

/// Check the compact layout before allocating one entry per trap.
#[derive(Default)]
struct Layout {
    arrays: HashMap<u64, Array>,
    bounds: Option<ZoneConfig>,
    capacity: usize,
}

impl Layout {
    /// Check explicit trap names before expanding any array.
    fn generates(&self, name: &str) -> bool {
        let Some(suffix) = name.strip_prefix("trap") else {
            return false;
        };
        let Some((Ok(id), Ok(row), Ok(col))) =
            suffix.split('_').map(str::parse::<u64>).collect_tuple()
        else {
            return false;
        };
        self.arrays.get(&id).is_some_and(|array| {
            row < array.rows && col < array.columns && suffix == format!("{id}_{row}_{col}")
        })
    }

    fn add(&mut self, array: Array) -> Result<(), Error> {
        let Array {
            id,
            rows,
            columns,
            origin: (x, y),
            spacing: (dx, dy),
        } = array;
        if self.arrays.contains_key(&id) {
            return Err(ErrorKind::Invalid("duplicate array ID").into());
        }
        if rows == 0 || columns == 0 {
            return Err(ErrorKind::Invalid("array dimensions must be positive").into());
        }
        if dx <= 0.into() || dy <= 0.into() {
            return Err(ErrorKind::Invalid("array spacing must be positive").into());
        }
        let end = (coordinate(x, dx, columns)?, coordinate(y, dy, rows)?);
        self.capacity = rows
            .checked_mul(columns)
            .and_then(|n| usize::try_from(n).ok())
            .and_then(|n| self.capacity.checked_add(n))
            .ok_or(ErrorKind::Invalid("array is too large"))?;
        let bounds = self.bounds.get_or_insert(ZoneConfig {
            from: (x, y),
            to: end,
        });
        bounds.include((x, y));
        bounds.include(end);
        self.arrays.insert(id, array);
        Ok(())
    }
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementConfig {
    #[serde(deserialize_with = "positive")]
    pub max_speed: f64,
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeConfig {
    #[serde(deserialize_with = "positive")]
    pub load: f64,
    #[serde(deserialize_with = "positive")]
    pub store: f64,
    #[serde(deserialize_with = "positive")]
    pub ry: f64,
    #[serde(deserialize_with = "positive")]
    pub rz: f64,
    #[serde(deserialize_with = "positive")]
    pub cz: f64,
    pub unit: String,
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistanceConfig {
    #[serde(deserialize_with = "radius")]
    pub interaction: DynaFraction<u64>,
    pub unit: String,
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone)]
pub struct ZoneConfig {
    pub from: Position,
    pub to: Position,
}

impl ZoneConfig {
    fn include(&mut self, (x, y): Position) {
        self.from = (self.from.0.min(x), self.from.1.min(y));
        self.to = (self.to.0.max(x), self.to.1.max(y));
    }
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone)]
pub struct TrapConfig {
    pub position: Position,
}

#[cfg(test)]
mod test {
    use super::*;
    use serde_json::{json, Value};

    const EXAMPLE: &[u8] = include_bytes!("../../rsc/test/example.json");

    fn parse_architecture(value: &Value) -> Result<ArchitectureConfig, Error> {
        ArchitectureConfig::from_json(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn example() {
        let expected = ArchitectureConfig {
            name: "Name".to_string(),
            movement: MovementConfig { max_speed: 23. },
            time: TimeConfig {
                load: 4.2,
                store: 12.,
                ry: 0.1,
                rz: 3.,
                cz: 1.,
                unit: "us".to_string(),
            },
            distance: DistanceConfig {
                interaction: 12.into(),
                unit: "um".to_string(),
            },
            zone: HashMap::from([
                (
                    "zone0".to_string(),
                    ZoneConfig {
                        from: (Fraction::new(0u64, 1u64), Fraction::new(0u64, 1u64)),
                        to: (Fraction::new(10u64, 1u64), Fraction::new(10u64, 1u64)),
                    },
                ),
                (
                    "zone1".to_string(),
                    ZoneConfig {
                        from: (-Fraction::new(61u64, 5u64), Fraction::new(4u64, 1u64)),
                        to: (Fraction::new(23u64, 1u64), Fraction::new(8u64, 1u64)),
                    },
                ),
            ]),
            trap: HashMap::from([
                (
                    "trap0".to_string(),
                    TrapConfig {
                        position: (Fraction::new(0u64, 1u64), Fraction::new(0u64, 1u64)),
                    },
                ),
                (
                    "trap1".to_string(),
                    TrapConfig {
                        position: (Fraction::new(1u64, 1u64), Fraction::new(1u64, 1u64)),
                    },
                ),
            ]),
        };

        let architecture = ArchitectureConfig::from_json(EXAMPLE).expect("Failed to load config");

        assert_eq!(architecture, expected);
        let with_bom = [b"\xef\xbb\xbf".as_slice(), EXAMPLE].concat();
        assert_eq!(
            ArchitectureConfig::name_from_json(&with_bom).unwrap(),
            expected.name
        );
        assert_eq!(ArchitectureConfig::from_json(&with_bom).unwrap(), expected);
    }

    #[test]
    fn expand_array_groups() {
        let mut file: Value = serde_json::from_slice(EXAMPLE).unwrap();
        file["traps"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"trap04_0_3", "position":[100,8]}));
        file["storage"] = json!([{"id":4, "origin":[16,8], "rows":1,"columns":4,"spacing":[8,8]}]);
        file["array_pairs"] = json!([{"arrays":[
            {"id":1,"origin":[8,40],"rows":1,"columns":1,"spacing":[48,16]},
            {"id":2,"origin":[14,40],"rows":1,"columns":1,"spacing":[48,16]}]},
            {"id":7,"arrays":[
            {"id":8,"origin":[8,60],"rows":1,"columns":1,"spacing":[48,16]},
            {"id":9,"origin":[14,60],"rows":1,"columns":1,"spacing":[48,16]}]}]);
        let architecture = parse_architecture(&file).unwrap();
        assert_eq!(
            architecture.trap["trap04_0_3"].position,
            (100.into(), 8.into())
        );
        assert_eq!(
            architecture.trap["trap4_0_3"].position,
            (40.into(), 8.into())
        );
        assert_eq!(
            architecture.trap["trap2_0_0"].position,
            (14.into(), 40.into())
        );
        assert_eq!(architecture.zone["global"].from, (0.into(), 0.into()));
        assert_eq!(architecture.zone["global"].to, (100.into(), 76.into()));
    }

    #[test]
    fn reject_invalid_layouts() {
        let a = json!({"id":1,"origin":[0,0],"rows":1,"columns":2,"spacing":[1,1]});
        let b = json!({"id":2,"origin":[0,2],"rows":1,"columns":1,"spacing":[1,1]});
        for patch in [
            json!({"version":2}),
            json!({"zone":[]}),
            json!({"movement":[30]}),
            json!({"zones":[{"id":"false_zone","from":[0,0],"to":[1,1]}]}),
            json!({"zones":[{"id":"cz-0","from":[0,0],"to":[1,1]}]}),
            json!({"zones":[{"id":"a","from":[0,0],"to":[1,1],"role":"storage"}]}),
            json!({"storage":[]}),
            json!({"storage":[a,a]}),
            json!({"storage":[{"id":1,"origin":[u64::MAX,0],"rows":1,"columns":1,"spacing":[1,1]}]}),
            json!({"array_pairs":[{"arrays":[a,b]}]}),
            json!({"array_pairs":[{"arrays":[a]}]}),
            json!({"storage":[a],"zones":[{"id":"global","from":[0,0],"to":[2,2]}]}),
            json!({"storage":[a],"traps":[{"id":"trap1_0_1","position":[0,2]}]}),
            json!({"storage":[{"id":1,"origin":[0,0],"rows":0,"columns":2,"spacing":[1,1]}]}),
            json!({"storage":[{"id":1,"origin":[0,0],"rows":1,"columns":2,"spacing":[0,1]}]}),
        ] {
            let mut file: Value = serde_json::from_slice(EXAMPLE).unwrap();
            file.as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            assert!(parse_architecture(&file).is_err(), "{file}");
        }
    }

    #[test]
    fn storage_supplies_global_zone() {
        let mut file: Value = serde_json::from_slice(EXAMPLE).unwrap();
        file.as_object_mut().unwrap().remove("traps");
        file.as_object_mut().unwrap().remove("zones");
        file["storage"] = json!([{"id":0,"origin":[2,-1],"rows":2,"columns":2,"spacing":[3,0.5]}]);
        let architecture = parse_architecture(&file).unwrap();
        assert_eq!(architecture.zone.len(), 1);
        assert_eq!(architecture.zone["global"].from, (2.into(), (-1).into()));
        assert_eq!(architecture.zone["global"].to, (8.into(), 0.into()));
        assert_eq!(
            architecture.trap["trap0_1_1"].position,
            (5.into(), -Fraction::new(1u64, 2u64))
        );
    }

    #[test]
    fn exact_playback_decimals_are_independent_of_calibration() {
        let mut file: Value = serde_json::from_slice(EXAMPLE).unwrap();
        let tiny: Value = serde_json::from_str("1.2345678901234567e-20").unwrap();
        file["operation_duration"] =
            json!({"rydberg_gate":tiny, "single_qubit_gate":1, "atom_transfer":1});
        file["distance"]["interaction"] = serde_json::from_str("1.00000000000000001e-1").unwrap();
        let architecture = parse_architecture(&file).unwrap();
        assert_eq!(
            architecture.distance.interaction,
            "0.100000000000000001".parse().unwrap()
        );
        file["movement"]["max_speed"] = serde_json::from_str("100e-20").unwrap();
        file["time"]["cz"] = serde_json::from_str("0.33333333333333333333").unwrap();
        let architecture = parse_architecture(&file).unwrap();
        assert_eq!(architecture.movement.max_speed, 1e-18);
        assert_eq!(architecture.time.cz, 1. / 3.);
        file["movement"]["max_speed"] = tiny;
        assert!(parse_architecture(&file).is_err());
    }
}
