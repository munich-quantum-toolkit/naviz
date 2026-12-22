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

const ARCHITECTURE: &str = include_str!("../examples/qmap/rotation.json");

fn style() -> VisualConfig {
    Repository::empty()
        .bundled_styles()
        .unwrap()
        .get("tum")
        .unwrap()
        .unwrap()
}

fn animate(architecture: &str, program: &str, style: VisualConfig) -> Animator {
    let tokens = lexer::lex(program).unwrap();
    let instructions = Instructions::new(parser::parse(&tokens).unwrap()).unwrap();
    let architecture = ArchitectureConfig::from_json(architecture.as_bytes()).unwrap();
    Animator::new(architecture, style, instructions)
}

#[test]
fn zoned_circuit_placement_and_gate_targets() {
    let tokens = lexer::lex(include_str!("../examples/qmap/rotation.naviz")).unwrap();
    let instructions = Instructions::new(parser::parse(&tokens).unwrap()).unwrap();
    let architecture = ArchitectureConfig::from_json(ARCHITECTURE.as_bytes()).unwrap();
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
        let midpoint = (start + duration / 2).to_f32().unwrap();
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
    for (first, second, radius, expected) in [
        ("0, 0", "0.1, 0", "0.1", 2),
        ("0.2, 0", "0.8, 0", "0.6", 2),
        ("0, 0", "0.100000001, 0", "0.1", 0),
        ("0, 0", "0.035, 0.012", "0.037", 2),
        ("0, 0", "0.100000000000000001, 0", "0.1", 0),
        ("0, 0", "1, 1", "1.41421356", 0),
        ("0, 0", "1, 1", "1.41421357", 2),
        ("0, 0", "2, 3", "3.605551275463989", 2),
        ("0, 0", "1, 5", "5.0990195135927845", 2),
    ] {
        let program = format!("atom ({first}) atom0\natom ({second}) atom1\n@+ cz global\n");
        let text = ARCHITECTURE.replace(
            r#""interaction": 10"#,
            &format!(r#""interaction": {radius}"#),
        );
        let animator = animate(&text, &program, style.clone());
        let midpoint = (animator.duration() / 2).to_f32().unwrap();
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
fn cz_at_end_of_decimal_move() {
    let style = style();
    let resting_radius = style.atom.radius.to_f32().unwrap();
    let architecture = ARCHITECTURE.replace(r#""interaction": 10"#, r#""interaction": 0.6"#);
    let program = "atom (0.2, 0) atom0\natom (0.1, 0) atom1\n@1 move (0.8, 0) atom1\n@+ cz global";
    let animator = animate(&architecture, program, style);
    // At max speed 30 the move takes 1.5 * 0.7 / 30 = 0.035 us.
    assert!((animator.duration().to_f32().unwrap() - 2.035).abs() < 1e-6);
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
    let architecture = ARCHITECTURE.replace(r#""interaction": 10"#, r#""interaction": 0.6"#);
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
fn rotation_zone_includes_its_decimal_boundary() {
    let style = style();
    let resting_radius = style.atom.radius.to_f32().unwrap();
    let text = ARCHITECTURE.replace(
        r#""zones": ["#,
        r#""zones": [{"id":"narrow","from":[0,0],"to":[0.1,1]},"#,
    );
    let program = "atom (0.1, 0) atom0\natom (0.100000000000000001, 0) atom1\n@0 ry 0.5 narrow";
    let animator = animate(&text, program, style);
    let atoms = animator.state(0.5.into()).atoms;
    assert!(atoms[0].size > resting_radius);
    assert_eq!(atoms[1].size, resting_radius);
}
