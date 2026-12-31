use naviz_state::{
    config::{AtomsConfig, Config},
    state::{AtomState, State},
};
use wgpu::{Device, Queue, RenderPass};

use crate::{
    buffer_updater::BufferUpdater,
    component::drawable::Drawable,
    viewport::{Viewport, ViewportProjection},
};

use super::{
    primitive::{
        circles::{CircleSpec, Circles},
        lines::{LineSpec, Lines},
        text::{Alignment, HAlignment, Text, TextSpec, VAlignment},
    },
    updatable::Updatable,
    ComponentInit,
};

/// A component to draw atoms:
/// - Circle representing atom
/// - Measurement ring
/// - Shuttle lines
/// - Label
pub struct Atoms {
    viewport: Viewport,
    atoms: Circles,
    shuttles: Lines,
    labels: Text,
    viewport_projection: ViewportProjection,
}

impl Atoms {
    pub fn new(
        ComponentInit {
            device,
            queue,
            format,
            globals,
            shader_composer,
            config,
            state,
            viewport_projection,
            screen_resolution,
        }: ComponentInit,
    ) -> Self {
        let AtomSpec {
            atom_circles,
            shuttles,
            labels,
        } = get_specs(config, state, viewport_projection);
        let viewport = Viewport::new(viewport_projection, device);

        Self {
            atoms: Circles::new(
                device,
                format,
                globals,
                &viewport,
                shader_composer,
                &atom_circles,
            ),
            shuttles: Lines::new(
                device,
                format,
                globals,
                &viewport,
                shader_composer,
                &shuttles,
            ),
            labels: Text::new(device, queue, format, labels, screen_resolution),
            viewport,
            viewport_projection,
        }
    }

    /// Updates the viewport resolution of these [Atoms]
    pub fn update_viewport(
        &mut self,
        device: &Device,
        queue: &Queue,
        screen_resolution: (u32, u32),
    ) {
        self.labels
            .update_viewport((device, queue), screen_resolution);
    }
}

impl Drawable for Atoms {
    /// Draws these [Atoms].
    ///
    /// May overwrite bind groups.
    /// If `REBIND` is `true`, will call the passed `rebind`-function to rebind groups.
    fn draw<const REBIND: bool>(
        &self,
        render_pass: &mut RenderPass<'_>,
        rebind: impl Fn(&mut RenderPass),
    ) {
        self.viewport.bind(render_pass);
        self.shuttles.draw(render_pass);
        self.atoms.draw(render_pass);
        self.labels.draw::<REBIND>(render_pass, rebind);
    }
}

impl Updatable for Atoms {
    fn update(
        &mut self,
        updater: &mut impl BufferUpdater,
        device: &Device,
        queue: &Queue,
        config: &Config,
        state: &State,
    ) {
        let AtomSpec {
            atom_circles,
            shuttles,
            labels,
        } = get_specs(config, state, self.viewport_projection);
        self.atoms.update(updater, &atom_circles);
        self.shuttles.update(updater, &shuttles);
        self.labels.update((device, queue), labels);
    }

    fn update_full(
        &mut self,
        updater: &mut impl BufferUpdater,
        device: &Device,
        queue: &Queue,
        config: &Config,
        state: &State,
        viewport_projection: ViewportProjection,
    ) {
        self.viewport_projection = viewport_projection;
        self.viewport.update(updater, viewport_projection);
        self.update(updater, device, queue, config, state);
    }
}

#[derive(Clone, Debug)]
struct AtomSpec<'a, TextIterator: IntoIterator<Item = (&'a str, (f32, f32), Alignment)>> {
    /// Circles representing the atoms
    atom_circles: Vec<CircleSpec>,
    /// Lines representing the atom shuttles
    shuttles: Vec<LineSpec>,
    /// Labels drawn over the atoms at their positions
    labels: TextSpec<'a, TextIterator>,
}

/// Gets the specs for [Atoms] from the passed [State] and [Config].
fn get_specs<'a>(
    config: &'a Config,
    state: &'a State,
    viewport_projection: ViewportProjection,
) -> AtomSpec<'a, impl IntoIterator<Item = (&'a str, (f32, f32), Alignment)>> {
    let atoms = &state.atoms;
    let AtomsConfig { shuttle, label } = &config.atoms;

    // Draw the rings behind all atoms so they cannot cover a neighbor.
    let rings = atoms.iter().filter_map(|atom| {
        let ring = atom.measurement?;
        Some(CircleSpec {
            center: atom.position.into(),
            radius: ring.radius,
            radius_inner: ring.radius - 0.25 * atom.size,
            color: ring.color,
        })
    });
    let circles = atoms.iter().map(|atom| CircleSpec {
        center: atom.position.into(),
        radius: atom.size,
        color: atom.color,
        radius_inner: 0.,
    });
    let atom_circles = rings.chain(circles).collect();

    // The shuttle lines
    let shuttles: Vec<_> = atoms
        .iter()
        .filter(|s| s.shuttle)
        .flat_map(
            |AtomState {
                 position: (x, y), ..
             }| {
                [
                    LineSpec {
                        start: [*x, viewport_projection.source.top()],
                        end: [*x, viewport_projection.source.bottom()],
                        color: shuttle.color,
                        width: shuttle.width,
                        segment_length: shuttle.segment_length,
                        duty: shuttle.duty,
                    },
                    LineSpec {
                        start: [viewport_projection.source.left(), *y],
                        end: [viewport_projection.source.right(), *y],
                        color: shuttle.color,
                        width: shuttle.width,
                        segment_length: shuttle.segment_length,
                        duty: shuttle.duty,
                    },
                ]
            },
        )
        .collect();

    // The labels
    let labels: Vec<_> = atoms
        .iter()
        .map(
            |AtomState {
                 position: (x, y),
                 label,
                 ..
             }| {
                (
                    label.as_str(),
                    (*x, *y),
                    Alignment(HAlignment::Center, VAlignment::Center),
                )
            },
        )
        .collect();

    AtomSpec {
        atom_circles,
        shuttles,
        labels: TextSpec {
            viewport_projection,
            font_size: label.size,
            font_family: &label.family,
            texts: labels,
            color: label.color,
        },
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use naviz_state::state::MeasurementRing;

    #[test]
    fn measurement_ring_surrounds_only_the_measured_atom() {
        let config = Config::example();
        let mut state = State::example();
        let ring = MeasurementRing {
            radius: 6.,
            color: [210, 80, 140, 128],
        };
        state.atoms[1].measurement = Some(ring);
        let specs = get_specs(&config, &state, ViewportProjection::identity());
        let mut rings = specs
            .atom_circles
            .iter()
            .filter(|circle| circle.radius_inner > 0.);
        let circle = rings.next().unwrap();
        let atom = &state.atoms[1];
        assert_eq!(circle.center, [atom.position.0, atom.position.1]);
        assert_eq!(circle.color, ring.color);
        assert_eq!(circle.radius, ring.radius);
        assert!(atom.size < circle.radius_inner && circle.radius_inner < circle.radius);
        assert!(rings.next().is_none());
    }
}
