//! The [MachineConfig] and sub-types.
//! See documentation of file-format.

use super::{
    error::{Error, ErrorKind},
    generic::{get_item, get_item_named_struct, get_item_struct, Config, ConfigItem},
    parser::Value,
    position::Position,
};
use fraction::{CheckedAdd, CheckedMul, Fraction};
use itertools::Itertools;
use std::collections::{HashMap, HashSet};

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone)]
pub struct MachineConfig {
    pub name: String,
    pub movement: MovementConfig,
    pub time: TimeConfig,
    pub distance: DistanceConfig,
    pub zone: HashMap<String, ZoneConfig>,
    pub trap: HashMap<String, TrapConfig>,
}

impl TryFrom<Config> for MachineConfig {
    type Error = Error;
    fn try_from(mut value: Config) -> Result<Self, Self::Error> {
        let mut machine = Self {
            name: get_item(&mut value, "name")?,
            movement: get_item_struct(&mut value, "movement")?,
            time: get_item_struct(&mut value, "time")?,
            distance: get_item_struct(&mut value, "distance")?,
            zone: named_items(&mut value, "zone")?,
            trap: named_items(&mut value, "trap")?,
        };
        let mut layout = Layout::default();
        let mut storage = blocks(&mut value, "storage")?;
        if let Some((id, group)) = storage.pop() {
            if id.is_some() || !storage.is_empty() {
                return Err(ErrorKind::WrongType("one storage block").into());
            }
            layout.add(group, false)?;
        }
        let mut pair_ids = HashSet::new();
        for (name, pair) in blocks(&mut value, "array_pair")? {
            if let Some(name) = name {
                if !pair_ids.insert(numeric_id(name)?) {
                    return Err(ErrorKind::Invalid("duplicate array_pair ID").into());
                }
            }
            layout.add(pair, true)?;
        }
        if let Some(mut global) = layout.bounds.take() {
            for (id, trap) in &machine.trap {
                if layout.generates(id) {
                    return Err(ErrorKind::Invalid("duplicate trap ID").into());
                }
                global.include(trap.position);
            }
            if machine.zone.insert("global".into(), global).is_some() {
                return Err(ErrorKind::Invalid("global is reserved for the machine bounds").into());
            }
            machine
                .trap
                .try_reserve(layout.capacity)
                .map_err(|_| ErrorKind::Invalid("array is too large"))?;
            for (id, array) in layout.arrays {
                array.expand(id, &mut machine.trap)?;
            }
        } else if machine.zone.is_empty() {
            return Err(ErrorKind::MissingField("zone").into());
        }
        if machine.trap.is_empty() {
            return Err(ErrorKind::MissingField("trap or array").into());
        }
        Ok(machine)
    }
}

fn named_items<T: TryFrom<Config, Error = Error>>(
    config: &mut Config,
    key: &'static str,
) -> Result<HashMap<String, T>, Error> {
    if !config.0.contains_key(key) {
        return Ok(HashMap::new());
    }
    Ok(get_item_named_struct(config, key, |v| match v {
        Value::Identifier(id) => Some(id),
        _ => None,
    })?
    .into_iter()
    .collect())
}

/// Keep named and anonymous blocks in declaration order.
fn blocks(config: &mut Config, key: &'static str) -> Result<Vec<(Option<Value>, Config)>, Error> {
    match config.0.remove(key) {
        Some(ConfigItem::Struct(group)) => Ok(vec![(None, group)]),
        Some(ConfigItem::Map(blocks)) => Ok(blocks),
        None => Ok(Vec::new()),
        _ => Err(ErrorKind::WrongType(key).into()),
    }
}

fn numeric_id(value: Value) -> Result<u64, Error> {
    if let Value::Number(n) = value {
        if let Ok(id) = u64::try_from(n) {
            return Ok(id);
        }
    }
    Err(ErrorKind::WrongType("nonnegative integer ID").into())
}

struct Array {
    rows: u64,
    cols: u64,
    origin: Position,
    spacing: Position,
}

fn coordinate(origin: Fraction, spacing: Fraction, index: u64) -> Result<Fraction, Error> {
    spacing
        .checked_mul(&Fraction::from(index))
        .and_then(|offset| origin.checked_add(&offset))
        .ok_or_else(|| ErrorKind::Invalid("array exceeds coordinate range").into())
}

impl Array {
    fn expand(self, id: u64, traps: &mut HashMap<String, TrapConfig>) -> Result<(), Error> {
        for r in 0..self.rows {
            let y = coordinate(self.origin.1, self.spacing.1, r)?;
            for c in 0..self.cols {
                let x = coordinate(self.origin.0, self.spacing.0, c)?;
                let trap = TrapConfig { position: (x, y) };
                traps.insert(format!("trap{id}_{r}_{c}"), trap);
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
            row < array.rows && col < array.cols && suffix == format!("{id}_{row}_{col}")
        })
    }

    fn add(&mut self, mut group: Config, paired: bool) -> Result<(), Error> {
        let arrays = blocks(&mut group, "array")?;
        if arrays.is_empty() || (paired && arrays.len() != 2) {
            return Err(ErrorKind::Invalid(
                "storage needs arrays and an array_pair needs exactly two arrays",
            )
            .into());
        }
        let mut shape = None;
        for (id, mut array) in arrays {
            let id = numeric_id(id.ok_or(ErrorKind::MissingField("array ID"))?)?;
            if self.arrays.contains_key(&id) {
                return Err(ErrorKind::Invalid("duplicate array ID").into());
            }
            let count = |n: Fraction| {
                u64::try_from(n)
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or(ErrorKind::WrongType("positive integer dimension"))
            };
            let rows = count(get_item(&mut array, "rows")?)?;
            let cols = count(get_item(&mut array, "columns")?)?;
            if paired
                && shape
                    .replace((rows, cols))
                    .is_some_and(|s| s != (rows, cols))
            {
                return Err(
                    ErrorKind::Invalid("paired arrays must have matching dimensions").into(),
                );
            }
            let (x, y): Position = get_item(&mut array, "origin")?;
            let (dx, dy): Position = get_item(&mut array, "spacing")?;
            if dx <= 0.into() || dy <= 0.into() {
                return Err(ErrorKind::Invalid("array spacing must be positive").into());
            }
            let end = (coordinate(x, dx, cols)?, coordinate(y, dy, rows)?);
            self.capacity = rows
                .checked_mul(cols)
                .and_then(|n| usize::try_from(n).ok())
                .and_then(|n| self.capacity.checked_add(n))
                .ok_or(ErrorKind::Invalid("array is too large"))?;
            let bounds = self.bounds.get_or_insert(ZoneConfig {
                from: (x, y),
                to: end,
            });
            bounds.include((x, y));
            bounds.include(end);
            self.arrays.insert(
                id,
                Array {
                    rows,
                    cols,
                    origin: (x, y),
                    spacing: (dx, dy),
                },
            );
        }
        Ok(())
    }
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone)]
pub struct MovementConfig {
    pub max_speed: Fraction,
}

impl TryFrom<Config> for MovementConfig {
    type Error = Error;
    fn try_from(mut value: Config) -> Result<Self, Self::Error> {
        Ok(Self {
            max_speed: get_item(&mut value, "max_speed")?,
        })
    }
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone)]
pub struct TimeConfig {
    pub load: Fraction,
    pub store: Fraction,
    pub ry: Fraction,
    pub rz: Fraction,
    pub cz: Fraction,
    pub unit: String,
}

impl TryFrom<Config> for TimeConfig {
    type Error = Error;
    fn try_from(mut value: Config) -> Result<Self, Self::Error> {
        Ok(Self {
            load: get_item(&mut value, "load")?,
            store: get_item(&mut value, "store")?,
            ry: get_item(&mut value, "ry")?,
            rz: get_item(&mut value, "rz")?,
            cz: get_item(&mut value, "cz")?,
            unit: get_item(&mut value, "unit")?,
        })
    }
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone)]
pub struct DistanceConfig {
    pub interaction: Fraction,
    pub unit: String,
}

impl TryFrom<Config> for DistanceConfig {
    type Error = Error;
    fn try_from(mut value: Config) -> Result<Self, Self::Error> {
        Ok(Self {
            interaction: get_item(&mut value, "interaction")?,
            unit: get_item(&mut value, "unit")?,
        })
    }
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

impl TryFrom<Config> for ZoneConfig {
    type Error = Error;
    fn try_from(mut value: Config) -> Result<Self, Self::Error> {
        Ok(Self {
            from: get_item(&mut value, "from")?,
            to: get_item(&mut value, "to")?,
        })
    }
}

#[cfg_attr(test, derive(PartialEq))]
#[derive(Debug, Clone)]
pub struct TrapConfig {
    pub position: Position,
}

impl TryFrom<Config> for TrapConfig {
    type Error = Error;
    fn try_from(mut value: Config) -> Result<Self, Self::Error> {
        Ok(Self {
            position: get_item(&mut value, "position")?,
        })
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::config::{generic::get_item_raw, lexer, parser};

    const EXAMPLE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/rsc/test/example.namachine"
    ));

    fn parse_machine(input: &str) -> Result<MachineConfig, Error> {
        let tokens = lexer::lex(input).expect("Failed to lex");
        let parsed = parser::parse(&tokens).expect("Failed to parse");
        Config::from(parsed).try_into()
    }

    #[test]
    fn example() {
        let expected = MachineConfig {
            name: "Name".to_string(),
            movement: MovementConfig {
                max_speed: Fraction::new(23u64, 1u64),
            },
            time: TimeConfig {
                load: Fraction::new(21u64, 5u64),
                store: Fraction::new(12u64, 1u64),
                ry: Fraction::new(1u64, 10u64),
                rz: Fraction::new(3u64, 1u64),
                cz: Fraction::new(1u64, 1u64),
                unit: "us".to_string(),
            },
            distance: DistanceConfig {
                interaction: Fraction::new(12u64, 1u64),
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
                        from: (-Fraction::new(61u64, 5u64), Fraction::new(8u64, 1u64)),
                        to: (Fraction::new(23u64, 1u64), Fraction::new(4u64, 1u64)),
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

        let machine = parse_machine(EXAMPLE).expect("Failed to load config");

        assert_eq!(machine, expected);
    }

    #[test]
    fn expand_array_groups() {
        let text = format!(
            "{EXAMPLE}
            trap trap04_0_3 {{ position: (100, 8) }}
            storage {{ array 4 {{ origin: (16, 8) rows: 1 columns: 4 spacing: (8, 8) }} }}
            array_pair {{
                array 1 {{ origin: (8, 40) rows: 1 columns: 1 spacing: (48, 16) }}
                array 2 {{ origin: (14, 40) rows: 1 columns: 1 spacing: (48, 16) }}
            }}
            array_pair 7 {{
                array 8 {{ origin: (8, 60) rows: 1 columns: 1 spacing: (48, 16) }}
                array 9 {{ origin: (14, 60) rows: 1 columns: 1 spacing: (48, 16) }}
            }}"
        );
        let machine = parse_machine(&text).unwrap();
        assert_eq!(machine.trap["trap04_0_3"].position, (100.into(), 8.into()));
        assert_eq!(machine.trap["trap4_0_3"].position, (40.into(), 8.into()));
        assert_eq!(machine.trap["trap2_0_0"].position, (14.into(), 40.into()));
        assert_eq!(machine.zone["global"].from, (0.into(), 0.into()));
        assert_eq!(machine.zone["global"].to, (100.into(), 76.into()));
    }

    #[test]
    fn reject_invalid_array_groups() {
        let a = "array 1 { origin: (0, 0) rows: 1 columns: 2 spacing: (1, 1) }";
        let b = "array 2 { origin: (0, 2) rows: 1 columns: 1 spacing: (1, 1) }";
        for groups in [
            format!("storage {{ {a} }} storage {{ {b} }}"),
            format!("storage {{ {a} {a} }}"),
            format!("array_pair {{ {a} {b} }}"),
            format!("array_pair {{ {a} }}"),
            format!("storage {{ {a} }} zone global {{ from: (0, 0) to: (2, 2) }}"),
            format!("storage {{ {a} }} trap trap1_0_1 {{ position: (0, 2) }}"),
        ] {
            assert!(
                parse_machine(&format!("{EXAMPLE}\n{groups}")).is_err(),
                "{groups}"
            );
        }
    }

    #[test]
    fn storage_supplies_global_zone() {
        let machine = parse_machine(
            r#"
            name: "Storage"
            movement { max_speed: 1 }
            time { load: 1 store: 1 ry: 1 rz: 1 cz: 1 unit: "us" }
            distance { interaction: 1 unit: "um" }
            storage { array 0 { origin: (2, 4) rows: 1 columns: 2 spacing: (3, 5) } }
        "#,
        )
        .unwrap();
        assert_eq!(machine.zone.len(), 1);
        assert_eq!(machine.zone["global"].from, (2.into(), 4.into()));
        assert_eq!(machine.zone["global"].to, (8.into(), 9.into()));
    }

    #[test]
    fn last_movement_block_overrides_previous_speed() {
        let input = format!("{EXAMPLE}\nmovement {{ max_speed: 12 }}");
        let tokens = lexer::lex(input.as_str()).unwrap();
        let mut config = Config::from(parser::parse(&tokens).unwrap());
        assert!(matches!(
            get_item_raw(&mut config, "movement"),
            Ok(ConfigItem::Struct(_))
        ));
        let machine = parse_machine(&input).unwrap();
        assert_eq!(machine.movement.max_speed, 12.into());
    }

    #[test]
    fn playback_range_applies_to_speed_but_not_calibration() {
        let decimal = "0.00012345678901234567";
        let input = format!("{EXAMPLE}\noperation_duration {{ rydberg_gate: {decimal} }}");
        let machine = parse_machine(&input).unwrap();
        assert_eq!(machine, parse_machine(EXAMPLE).unwrap());

        let input = EXAMPLE.replace("max_speed: 23", &format!("max_speed: {decimal}"));
        let error = parse_machine(&input).unwrap_err();
        assert_eq!(error.kind().to_string(), "number exceeds playback range");
        assert!(error.path().contains(&"max_speed"));
    }
}
