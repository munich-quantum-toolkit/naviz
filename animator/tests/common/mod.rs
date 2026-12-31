use std::sync::LazyLock;

use naviz_animator::animator::Animator;
use naviz_parser::{
    config::{architecture::ArchitectureConfig, visual::VisualConfig},
    input::{concrete::Instructions, lexer, parser},
};
use naviz_repository::Repository;

pub fn style() -> VisualConfig {
    static STYLE: LazyLock<VisualConfig> = LazyLock::new(|| {
        Repository::empty()
            .bundled_styles()
            .unwrap()
            .get("tum")
            .unwrap()
            .unwrap()
    });
    STYLE.clone()
}

pub fn animate(architecture: &ArchitectureConfig, program: &str, style: VisualConfig) -> Animator {
    let tokens = lexer::lex(program).unwrap();
    let instructions = Instructions::new(parser::parse(&tokens).unwrap()).unwrap();
    Animator::from_architecture(architecture, style, instructions)
}
