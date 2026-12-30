use fraction::ToPrimitive;
use naviz_animator::animator::Animator;
use naviz_parser::{
    config::{architecture::ArchitectureConfig, visual::VisualConfig},
    input::{
        concrete::{Instructions, TimedInstruction},
        lexer, parser,
    },
};
use naviz_repository::Repository;

fn architecture() -> ArchitectureConfig {
    ArchitectureConfig::from_json(include_bytes!("../examples/qmap/rotation.json")).unwrap()
}

fn style() -> VisualConfig {
    Repository::empty()
        .bundled_styles()
        .unwrap()
        .get("tum")
        .unwrap()
        .unwrap()
}

fn animate(architecture: &ArchitectureConfig, program: &str, style: VisualConfig) -> Animator {
    let tokens = lexer::lex(program).unwrap();
    let instructions = Instructions::new(parser::parse(&tokens).unwrap()).unwrap();
    Animator::from_architecture(architecture, style, instructions)
}

fn target_count(animator: &Animator, time: f64, style: &VisualConfig) -> usize {
    let resting_radius = style.atom.radius.to_f32().unwrap();
    animator
        .state(time.into())
        .atoms
        .iter()
        .filter(|atom| atom.size > resting_radius)
        .count()
}

#[test]
fn zoned_circuit_placement_and_gate_targets() {
    let tokens = lexer::lex(include_str!("../examples/qmap/rotation.naviz")).unwrap();
    let instructions = Instructions::new(parser::parse(&tokens).unwrap()).unwrap();
    let architecture = architecture();
    let style = style();
    let animator = Animator::from_architecture(&architecture, style.clone(), instructions.clone());
    let config = animator.config();
    let zones = config
        .legend
        .entries
        .iter()
        .find(|section| section.name == style.zone.legend.title)
        .unwrap();
    let labels: Vec<_> = zones
        .entries
        .iter()
        .map(|entry| entry.text.as_str())
        .collect();
    assert_eq!(labels, ["global", "CZ"]);

    let mut atoms = animator.state(0.0.into()).atoms;
    atoms.sort_by(|a, b| a.position.0.total_cmp(&b.position.0));
    let labels: Vec<_> = atoms.iter().map(|atom| atom.label.as_str()).collect();
    assert_eq!(labels, ["0", "2", "1", "3"]);

    let resting_radius = style.atom.radius.to_f32().unwrap();
    let mut expected = [
        ("CZ", &["0", "1"][..]),
        ("RY", &["0", "1", "2", "3"][..]),
        ("RZ", &["2"][..]),
        ("CZ", &["0", "2"][..]),
    ]
    .into_iter();

    // The compiler schedules each group relative to the end of the previous one.
    for (index, (_, _, group)) in instructions.instructions[0].1.iter().enumerate() {
        let (gate, duration) = match group.instructions.as_slice() {
            [TimedInstruction::Cz { .. }] => ("CZ", architecture.time.cz),
            [TimedInstruction::Ry { .. }] => ("RY", architecture.time.ry),
            [TimedInstruction::Rz { .. }] => ("RZ", architecture.time.rz),
            _ => continue,
        };
        // Animate the preceding groups to find this gate's start after shuttling.
        let mut prefix = instructions.clone();
        prefix.instructions[0].1.truncate(index);
        let start = Animator::from_architecture(&architecture, style.clone(), prefix).duration();
        let midpoint = start + duration / 2.;
        let frame = animator.state(midpoint.into());
        let mut targets: Vec<_> = frame
            .atoms
            .iter()
            .filter(|atom| atom.size > resting_radius)
            .map(|atom| atom.label.as_str())
            .collect();
        targets.sort_unstable();
        assert_eq!(Some((gate, targets.as_slice())), expected.next());
    }
    assert_eq!(expected.next(), None, "missing gate");
}

#[test]
fn pairs_at_interaction_boundary() {
    let style = style();
    let mut architecture = architecture();
    architecture.zone.get_mut("global").unwrap().to = (u64::MAX.into(), u64::MAX.into());
    for (first, second, radius, expected) in [
        ("0, 0", "0.1, 0", "0.1", 2),
        ("0.2, 0", "0.8, 0", "0.6", 2),
        // In floating point 0.1 + 0.7 falls just below 0.8.
        ("0.1, 0", "0.8, 0", "0.7", 2),
        ("0, 0", "0.100000001, 0", "0.1", 0),
        ("16777216, 0", "16777216.1, 0", "0.1", 2),
        ("0, 0", "0.035, 0.012", "0.037", 2),
        // Integer offsets follow the compiler's double-precision comparison.
        ("0, 0", "0, 1", "0.99999999999999999", 2),
        ("0, 0", "1, 1", "1.41421356", 0),
        ("0, 0", "1, 1", "1.41421357", 2),
        ("0, 0", "2, 3", "3.605551275463988", 0),
        ("0, 0", "2, 3", "3.605551275463989", 2),
        ("0, 0", "1, 5", "5.0990195135927845", 2),
        (
            "9223372036854775808, 9223372036854775808",
            "9223372036854775814, 9223372036854775816",
            "10",
            2,
        ),
    ] {
        let program = format!("atom ({first}) atom0\natom ({second}) atom1\n@+ cz global\n");
        architecture.distance.interaction = radius.parse().unwrap();
        let animator = animate(&architecture, &program, style.clone());
        let midpoint = animator.duration() / 2.;
        assert_eq!(
            target_count(&animator, midpoint, &style),
            expected,
            "{program}"
        );
    }
}

#[test]
fn cz_highlights_every_atom_with_a_targeted_neighbor() {
    let style = style();
    let resting_radius = style.atom.radius.to_f32().unwrap();
    // The middle atom has two neighbors. Each isolated atom shares an axis with atom4.
    let program = "atom (40, 0) atom0
                   atom (12, 16) atom1
                   atom (0, 40) atom2
                   atom (6, 8) atom3
                   atom (0, 0) atom4
                   @+ cz global";
    let animator = animate(&architecture(), program, style);
    let frame = animator.state(0.5.into());
    let highlighted: Vec<_> = frame
        .atoms
        .iter()
        .map(|a| a.size > resting_radius)
        .collect();
    assert_eq!(highlighted, [false, true, false, true, true]);
}

#[test]
fn successive_cz_durations() {
    let mut architecture = architecture();
    architecture.time.cz = 0.30000000000000004;
    let program = format!(
        "atom (0, 0) atom0\natom (1, 0) atom1\n@900 cz global\n{}",
        "@+ cz global\n".repeat(119)
    );
    let animator = animate(&architecture, &program, style());
    assert!((animator.duration() - 936.).abs() < 1e-10);
}

#[test]
fn move_targets_only_matching_atoms_in_setup_order() {
    let program = "atom (0, 0) atom0
                   atom (5, 0) atom1
                   atom (8, 0) atom0
                   @+ move (20, 0) atom0
                   @0.5 ry 0.5 global";
    let mut architecture = architecture();
    architecture.time.ry = 0.25;
    architecture.zone.get_mut("global").unwrap().to.0 = 10.into();
    let style = style();
    let animator = animate(&architecture, program, style.clone());
    assert_eq!(animator.duration(), 1.);
    // The two atoms named atom0 pass through x = 10 and x = 14 at the midpoint.
    assert_eq!(target_count(&animator, 0.625, &style), 2);
    let atoms = animator.state(1.0.into()).atoms;
    assert_eq!(atoms[0].position, (20., 0.));
    assert_eq!(atoms[1].position, (5., 0.));
    assert_eq!(atoms[2].position, (20., 0.));
}

#[test]
fn cz_at_end_of_decimal_move() {
    let style = style();
    let mut architecture = architecture();
    architecture.distance.interaction = "0.6".parse().unwrap();
    // At speed 30 the atom reaches the boundary after 1.5 * 0.7 / 30 = 0.035 us.
    for (time, targets) in [("@1.0349999", 0), ("@1.035", 2), ("@+", 2)] {
        let program = format!(
            "atom (0.2, 0) atom0
             atom (1.5, 0) atom1
             @1 move (0.8, 0) atom1
             {time} cz global"
        );
        let animator = animate(&architecture, &program, style.clone());
        assert!((animator.duration() - 2.035).abs() < 1e-5);
        let moving = &animator.state(1.0175.into()).atoms[1];
        assert!((moving.position.0 - 1.15).abs() < 1e-5);
        assert_eq!(target_count(&animator, 1.535, &style), targets, "{time}");
    }
}

#[test]
fn cz_during_decimal_move() {
    let style = style();
    let mut architecture = architecture();
    architecture.distance.interaction = "0.6".parse().unwrap();
    // At the midpoint of the one-microsecond load, the moving atom is at x = 0.8.
    for (start, gate, targets) in [
        (0, "0.5", 2),
        (0, "0.500000001", 0),
        (0, "0.51", 0),
        (1_000_000, "1000000.5", 2),
        (1_000_000, "1000000.51", 0),
    ] {
        let program = format!(
            "atom (0.2, 0) atom0
             atom (0.6, 0) atom1
             @{start} load (1, 0) atom1
             @{gate} cz global"
        );
        let animator = animate(&architecture, &program, style.clone());
        assert_eq!(
            target_count(&animator, f64::from(start + 1), &style),
            targets,
            "{gate}"
        );
    }
}

#[test]
fn delaying_a_move_preserves_cz_targets() {
    // At speed 30 the atom reaches the interaction radius halfway through the 0.6 us move.
    let architecture = architecture();
    let style = style();
    for start in [0, 32_768, 1_000_000] {
        for (offset, targets) in [("299", 2), ("300", 2), ("301", 0)] {
            let program = format!(
                "atom (0, 0) atom0
                 atom (4, 0) atom1
                 @{start} move (16, 0) atom1
                 @{start}.{offset} cz global"
            );
            let animator = animate(&architecture, &program, style.clone());
            assert_eq!(
                target_count(&animator, f64::from(start) + 0.8, &style),
                targets,
                "{program}"
            );
        }
    }
}

#[test]
fn cz_after_successive_decimal_moves() {
    // Each round trip takes 0.2 us. The last move reaches the boundary at 160.2 us.
    let program = format!(
        "atom (0, 0) atom0\natom (6, 0) atom1\n{}@+ move (14, 0) atom1\n@160.2 cz global",
        "@+ move (8, 0) atom1\n@+ move (6, 0) atom1\n".repeat(800)
    );
    let style = style();
    let animator = animate(&architecture(), &program, style.clone());
    assert_eq!(target_count(&animator, 160.7, &style), 2);
    assert_eq!(animator.duration(), 161.2);
}

#[test]
fn cz_includes_named_atoms_outside_the_zone() {
    // At the midpoint of the load, atom1 is exactly 10 units from atom0 in zone_cz0.
    let program = "atom (12, 30) atom0
                   atom (1, 30) atom1
                   atom (4, 30) atom2
                   @0 load (3, 30) atom1
                   @0.5 cz {zone_cz0, atom1}";
    let style = style();
    let resting_radius = style.atom.radius.to_f32().unwrap();
    let animator = animate(&architecture(), program, style);
    let atoms = animator.state(1.0.into()).atoms;
    assert!(atoms[0].size > resting_radius);
    assert!(atoms[1].size > resting_radius);
    assert_eq!(atoms[2].size, resting_radius);
}

#[test]
fn cz_uses_scheduled_order_for_relative_times() {
    let style = style();
    // In each program the move finishes by the time the CZ starts.
    for (instructions, midpoint) in [
        ("@+2 cz global\n@2 move (10, 0) atom1", 3.5),
        ("@=+3 cz global\n@2 move (10, 0) atom1", 3.5),
        (
            "@-0.5 cz global\n@0.75 load atom2\n@=-0.75 move (10, 0) atom1",
            1.0,
        ),
    ] {
        let program = format!(
            "atom (0, 0) atom0
             atom (20, 0) atom1
             atom (40, 0) atom2
             @0 load atom0
             {instructions}"
        );
        let animator = animate(&architecture(), &program, style.clone());
        assert_eq!(target_count(&animator, midpoint, &style), 2, "{program}");
    }
}

#[test]
fn viewport_includes_initial_atom_height() {
    let animator = animate(&architecture(), "atom (0, 500) atom0", style());
    let (_, (_, bottom)) = animator.config().content_extent;
    assert!(bottom >= 500.);
}

#[test]
fn rotation_zone_includes_its_decimal_boundary() {
    let style = style();
    let resting_radius = style.atom.radius.to_f32().unwrap();
    let mut architecture = architecture();
    architecture.zone.get_mut("global").unwrap().to.0 = "0.1".parse().unwrap();
    // At the start of the rotation, atom2 reaches the zone boundary halfway through its load.
    let program = "atom (0.1, 0) atom0
                   atom (0.100000001, 0) atom1
                   atom (0, 0) atom2
                   atom (1, 0) atom3
                   @0 load (0.2, 0) atom2
                   @0.5 ry 0.5 {global, atom3}";
    let color = style.operation.config.ry.color.rgba();
    let animator = animate(&architecture, program, style);
    let atoms = animator.state(1.0.into()).atoms;
    assert_eq!(atoms[1].size, resting_radius);
    for i in [0, 2, 3] {
        assert!(atoms[i].size > resting_radius);
        assert_eq!(atoms[i].color, color);
    }
}

#[test]
fn rotation_during_move_includes_zone_boundary() {
    let mut architecture = architecture();
    architecture.zone.get_mut("global").unwrap().to.0 = "0.216".parse().unwrap();
    architecture.movement.max_speed = 1.5;
    // At 0.3 us both atoms have covered 0.3² * (3 - 2 * 0.3) = 0.216 of their path.
    // They reach the two zone boundaries at x = 0.216 and x = 0.
    let program = "atom (0, 0) atom0
                   atom (-23.76, 0) atom1
                   @0 move (1, 0) atom0
                   @0 load (86.24, 0) atom1
                   @0.3 ry 0.5 global";
    let style = style();
    let animator = animate(&architecture, program, style.clone());
    assert!((animator.state(0.3.into()).atoms[0].position.0 - 0.216).abs() < 1e-6);
    assert_eq!(target_count(&animator, 0.8, &style), 2);
}

#[test]
fn move_duration_during_load() {
    // At 0.51 us, the atom is at x = 10.029996. The move ends after the load.
    let program = "atom (9, 0) atom0
                   @1000000 load (11, 0) atom0
                   @1000000.51 move (30, 0) atom0";
    let animator = animate(&architecture(), program, style());
    let expected = 1_000_000.51 + 1.5 * (30. - 10.029996) / 30.;
    assert!((animator.duration() - expected).abs() < 1e-9);
}

#[test]
fn diagonal_duration_uses_the_full_speed_precision() {
    let mut architecture = architecture();
    for speed in [30.0000001, 1e-19] {
        architecture.movement.max_speed = speed;
        let animator = animate(
            &architecture,
            "atom (0, 0) atom0\n@0 move (2, 3) atom0",
            style(),
        );
        let expected = 1.5 * 13_f64.sqrt() / speed;
        assert!((animator.duration() / expected - 1.).abs() < 1e-14);
    }
}

#[test]
fn store_ends_at_its_scheduled_time() {
    let mut architecture = architecture();
    architecture.time.store = 0.1;
    let program = "atom (0, 0) atom0\n@+1 load atom0\n@+ store (1, 0) atom0";
    let animator = animate(&architecture, program, style());
    assert_eq!(animator.duration(), 2.1);
    assert!(animator.state(2.05.into()).atoms[0].shuttle);
    let frame = animator.state(2.1.into());
    assert_eq!(frame.atoms[0].position, (1., 0.));
    assert!(!frame.atoms[0].shuttle);
}

#[test]
fn grouped_moves_use_the_longest_duration_unless_variable() {
    // At speed 30 the two moves take 0.05 and 0.1 us.
    for (prefix, x) in [("", 0.5), ("~", 1.)] {
        let program = format!(
            "atom (0, 0) atom0
             atom (0, 1) atom1
             @0 move {prefix}[
                 (1, 0) atom0
                 (2, 1) atom1
             ]
             @+ load atom1"
        );
        let animator = animate(&architecture(), &program, style());
        assert_eq!(animator.duration(), 1.1);
        assert_eq!(animator.state(0.05.into()).atoms[0].position.0, x);
    }
}

#[test]
fn close_moves_keep_the_last_destination() {
    // The start times are closer together than f32 can represent.
    for moves in [
        "@1000000 move (0.1, 0) atom0\n@+ move (0.2, 0) atom0",
        "@1000000.02 move (0.2, 0) atom0\n@=-0.02 move (0.1, 0) atom0",
    ] {
        let program = format!("atom (0, 0) atom0\n{moves}");
        let animator = animate(&architecture(), &program, style());
        let frame = animator.state(animator.duration().into());
        assert_eq!(frame.atoms[0].position, (0.2, 0.), "{moves}");
    }
}
