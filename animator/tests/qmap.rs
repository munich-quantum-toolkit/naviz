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
        let midpoint = (start + duration / 2.) as f32;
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
    let resting_radius = style.atom.radius.to_f32().unwrap();
    let mut architecture = architecture();
    architecture.zone.get_mut("global").unwrap().to = (u64::MAX.into(), u64::MAX.into());
    for (first, second, radius, expected) in [
        ("0, 0", "0.1, 0", "0.1", 2),
        ("0.2, 0", "0.8, 0", "0.6", 2),
        // In floating point 0.1 + 0.7 falls just below 0.8.
        ("0.1, 0", "0.8, 0", "0.7", 2),
        ("0, 0", "0.100000001, 0", "0.1", 0),
        ("0, 0", "0.035, 0.012", "0.037", 2),
        ("0, 0", "0.100000000000000001, 0", "0.1", 0),
        // Integer offsets follow the compiler's double-precision comparison.
        ("0, 0", "0, 1", "0.99999999999999999", 2),
        ("0, 0", "1, 1", "1.41421356", 0),
        ("0, 0", "1, 1", "1.41421357", 2),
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
        let midpoint = (animator.duration() / 2.) as f32;
        let targets = animator
            .state(midpoint.into())
            .atoms
            .into_iter()
            .filter(|atom| atom.size > resting_radius)
            .count();
        assert_eq!(targets, expected);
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
                   @+ move (20, 0) atom0";
    let animator = animate(&architecture(), program, style());
    assert_eq!(animator.duration(), 1.);
    let atoms = animator.state(1.0.into()).atoms;
    assert_eq!(atoms[0].position, (20., 0.));
    assert_eq!(atoms[1].position, (5., 0.));
    assert_eq!(atoms[2].position, (20., 0.));
}

#[test]
fn cz_at_end_of_decimal_move() {
    let style = style();
    let resting_radius = style.atom.radius.to_f32().unwrap();
    let mut architecture = architecture();
    architecture.distance.interaction = "0.6".parse().unwrap();
    let program = "atom (0.2, 0) atom0\natom (0.1, 0) atom1\n@1 move (0.8, 0) atom1\n@+ cz global";
    let animator = animate(&architecture, program, style);
    // At max speed 30 the move takes 1.5 * 0.7 / 30 = 0.035 us.
    assert!((animator.duration() - 2.035).abs() < 1e-6);
    let moving = &animator.state(1.0175.into()).atoms[1];
    assert!((moving.position.0 - 0.45).abs() < 1e-5);
    let during_cz = animator.state(1.535.into());
    assert!(during_cz
        .atoms
        .iter()
        .all(|atom| atom.size > resting_radius));
}

#[test]
fn cz_during_decimal_move() {
    let style = style();
    let resting_radius = style.atom.radius.to_f32().unwrap();
    let mut architecture = architecture();
    architecture.distance.interaction = "0.6".parse().unwrap();
    // At the midpoint of the one-microsecond load, the moving atom is at x = 0.8.
    for (time, targets) in [("0.5", 2), ("0.51", 0)] {
        let program = format!(
            "atom (0.2, 0) atom0\natom (0.6, 0) atom1\n@0 load (1, 0) atom1\n@{time} cz global"
        );
        let animator = animate(&architecture, &program, style.clone());
        assert_eq!(
            animator
                .state(1.0.into())
                .atoms
                .iter()
                .filter(|atom| atom.size > resting_radius)
                .count(),
            targets
        );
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
                   atom (0.100000000000000001, 0) atom1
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
