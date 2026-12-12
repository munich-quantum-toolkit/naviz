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

#[test]
fn zoned_circuit_placement_and_gate_targets() {
    let tokens = lexer::lex(include_str!("../examples/qmap/rotation.naviz")).unwrap();
    let instructions = Instructions::new(parser::parse(&tokens).unwrap()).unwrap();
    let machine: MachineConfig =
        config_from_bytes(include_bytes!("../examples/qmap/rotation.namachine"))
            .unwrap()
            .try_into()
            .unwrap();
    let style: VisualConfig = Repository::empty()
        .bundled_styles()
        .unwrap()
        .get("tum")
        .unwrap()
        .unwrap();
    let animator = Animator::new(machine.clone(), style.clone(), instructions.clone());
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
        let start = Animator::new(machine.clone(), style.clone(), prefix).duration();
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
