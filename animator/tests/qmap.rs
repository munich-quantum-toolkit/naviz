use fraction::ToPrimitive;
use naviz_animator::animator::Animator;
use naviz_parser::{
    config::{machine::MachineConfig, visual::VisualConfig},
    input::{
        concrete::{Instructions, TimedInstruction},
        lexer, parser,
    },
};
use naviz_repository::{config_from_bytes, Repository};

const MACHINE: &str = include_str!("../examples/qmap/rotation.namachine");

fn style() -> VisualConfig {
    Repository::empty()
        .bundled_styles()
        .unwrap()
        .get("tum")
        .unwrap()
        .unwrap()
}

#[test]
fn zoned_circuit_placement_and_gate_targets() {
    let tokens = lexer::lex(include_str!("../examples/qmap/rotation.naviz")).unwrap();
    let instructions = Instructions::new(parser::parse(&tokens).unwrap()).unwrap();
    let machine: MachineConfig = config_from_bytes(MACHINE.as_bytes())
        .unwrap()
        .try_into()
        .unwrap();
    let style = style();
    let animator = Animator::from_machine(&machine, style.clone(), instructions.clone());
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
            [TimedInstruction::Cz { .. }] => ("CZ", machine.time.cz),
            [TimedInstruction::Ry { .. }] => ("RY", machine.time.ry),
            [TimedInstruction::Rz { .. }] => ("RZ", machine.time.rz),
            _ => continue,
        };
        // Animate the preceding groups to find this gate's start after shuttling.
        let mut prefix = instructions.clone();
        prefix.instructions[0].1.truncate(index);
        let start = Animator::from_machine(&machine, style.clone(), prefix).duration();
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
fn diagonal_pair_at_interaction_boundary() {
    let style = style();
    let resting_radius = style.atom.radius.to_f32().unwrap();
    for (x, y, radius, expected) in [
        (1, 1, "1.41421356", 0),
        (1, 1, "1.41421357", 2),
        (2, 3, "3.605551275463989", 2),
        (1, 5, "5.0990195135927845", 2),
    ] {
        let program = format!("atom (0, 0) atom0\natom ({x}, {y}) atom1\n@+ cz global\n");
        let tokens = lexer::lex(program.as_str()).unwrap();
        let instructions = Instructions::new(parser::parse(&tokens).unwrap()).unwrap();
        let text = format!(
            r#"{MACHINE}
distance {{ interaction: {radius} unit: "um" }}"#
        );
        let machine = config_from_bytes(text.as_bytes()).unwrap();
        let animator = Animator::new(machine.try_into().unwrap(), style.clone(), instructions);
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
