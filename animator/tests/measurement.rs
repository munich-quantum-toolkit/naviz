mod common;

use common::{animate, style};
use naviz_animator::animator::Animator;
use naviz_parser::config::{architecture::ArchitectureConfig, visual::NumberOrPercentage};

fn architecture() -> ArchitectureConfig {
    ArchitectureConfig::from_json(include_bytes!("../examples/measurement/measurement.json"))
        .unwrap()
}

#[test]
fn measure_after_move_and_store() {
    let program = include_str!("../examples/measurement/measurement.naviz");
    let animator = animate(&architecture(), program, style());
    assert_eq!(animator.duration(), 5.);
    let before = animator.state(3.5.into());
    let during = animator.state(4.5.into());
    let after = animator.state(5.0.into());
    assert!(before.atoms.iter().all(|atom| atom.measurement.is_none()));
    assert!(after.atoms.iter().all(|atom| atom.measurement.is_none()));
    assert_eq!(during.atoms[1].position, (30., 30.));
    assert!(during.atoms[0].measurement.is_none());
    assert!(during.atoms[1].measurement.is_some());
    assert!(during.atoms[2].measurement.is_none());
    for (atom, resting) in during.atoms.iter().zip(&after.atoms) {
        assert_eq!(atom.position, resting.position);
        assert_eq!(atom.color, resting.color);
        assert_eq!(atom.size, resting.size);
        assert_eq!(atom.label, resting.label);
        assert!(!atom.shuttle);
    }
}

#[test]
fn measure_selected_atoms() {
    let architecture = architecture();
    for (targets, expected) in [
        ("atom1", [false, true, false]),
        ("{ atom0, atom2 }", [true, false, true]),
        ("[\n    atom0\n    atom2\n]", [true, false, true]),
    ] {
        let program = format!(
            "atom (10, 10) atom0
             atom (30, 10) atom1
             atom (50, 10) atom2
             @2 measure {targets}
             @+ load atom1"
        );
        let animator = animate(&architecture, &program, style());
        assert_eq!(animator.duration(), 4.);
        let frame = animator.state(2.5.into());
        let measured: Vec<_> = frame
            .atoms
            .iter()
            .map(|atom| atom.measurement.is_some())
            .collect();
        assert_eq!(measured, expected, "{targets}");
        assert!(!frame.atoms[1].shuttle);
        assert!(animator.state(3.0.into()).atoms[1].shuttle);
    }
}

#[test]
fn zone_uses_positions_at_the_start_of_measurement() {
    // At time 3, only atom0 is in the zone. By 3.5, it has left and atom1 has entered.
    let program = "atom (10, 30) atom0
                   atom (30, 10) atom1
                   @0 rz 0.5 atom0
                   @+2 measure readout
                   @2 move [
                       (50, 30) atom0
                       (30, 30) atom1
                   ]";
    let animator = animate(&architecture(), program, style());
    let frame = animator.state(3.5.into());
    assert!(frame.atoms[0].position.0 > 37.);
    assert!(frame.atoms[0].measurement.is_some());
    assert!(frame.atoms[1].position.1 > 23.);
    assert!(frame.atoms[1].measurement.is_none());
}

#[test]
fn measurement_at_large_absolute_time() {
    // At this time, f32 cannot distinguish the start and end of the measurement.
    let program = "atom (30, 10) atom0
                   @16777216.1 measure readout
                   @=-1 move (30, 30) atom0";
    let animator = animate(&architecture(), program, style());
    let measured = |time: f64| animator.state(time.into()).atoms[0].measurement.is_some();
    assert!(!measured(16_777_216.0));
    assert!(measured(16_777_216.1));
    assert!(measured(16_777_216.6));
    assert!(!measured(16_777_217.1));
}

#[test]
fn measurement_in_fixed_and_variable_groups() {
    // The move takes two time units. Only a fixed group extends the measurement.
    for (group, still_measuring) in [("[", true), ("~[", false)] {
        let program = format!(
            "atom (10, 10) atom0
             atom (30, 10) atom1
             @+ {group}
                 measure atom0
                 move (30, 50) atom1
             ]"
        );
        let animator = animate(&architecture(), &program, style());
        assert_eq!(animator.duration(), 2.);
        let frame = animator.state(1.5.into());
        assert_eq!(
            frame.atoms[0].measurement.is_some(),
            still_measuring,
            "{group}"
        );
    }
}

#[test]
fn measurement_style_and_seeking() {
    let mut style = style();
    let measure = &mut style.operation.config.measure;
    measure.name = "Readout".into();
    measure.color = "ce398a".parse().unwrap();
    measure.radius = NumberOrPercentage::Number(4u64.into());

    let architecture = architecture();
    let animator = animate(
        &architecture,
        "atom (10, 10) atom0\n@0 measure atom0",
        style.clone(),
    );
    let ring = |time: f64| animator.state(time.into()).atoms[0].measurement.unwrap();
    let peak = ring(0.5);
    assert_eq!(peak.color, [0xce, 0x39, 0x8a, 255]);
    assert_eq!(peak.radius, 4.);
    assert!(ring(0.875).color[3] < peak.color[3]);
    assert!(ring(0.125).radius < peak.radius);
    assert_eq!(ring(0.5).color, peak.color);

    let legend_color = |animator: &Animator| {
        animator
            .config()
            .legend
            .entries
            .iter()
            .flat_map(|section| &section.entries)
            .find(|entry| entry.text == "Readout")
            .and_then(|entry| entry.color)
    };
    assert_eq!(legend_color(&animator), Some(peak.color));
    let idle = animate(&architecture, "atom (10, 10) atom0", style);
    assert_eq!(legend_color(&idle), None);
}
