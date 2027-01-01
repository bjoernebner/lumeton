use super::CompileError;
use super::instances::{MotionOutput, PatchedFixture, SilentCapabilities};
use crate::model::LevelPlay;
use crate::model::{
    Capability, CapabilityBody, ChannelRange, DmxRange, FixturePart, HeldBy, Setting, Show, Stage,
};
use crate::runtime::{
    BeamPlan, ColorOutput, DimOutput, FixturePreviewPlan, GoboPreview, GoboStretch, LightPlan,
    MotionPreviewPlan, RangeOffDefault,
};
use imbl::Vector;
use uuid::Uuid;

pub(super) fn preview_plans(
    show: &Show,
    stage: &Stage,
) -> Result<Vec<FixturePreviewPlan>, CompileError> {
    let mut plans = Vec::with_capacity(stage.fixtures.len());
    // The preview shows what goes out, so a capability that does not play keeps its address and
    // shows its default.
    let mut silent = SilentCapabilities::none();
    for fixture in &stage.fixtures {
        let mut plan = FixturePreviewPlan {
            fixture_id: fixture.id,
            universe: fixture.start_address.universe,
            lights: Vec::new(),
            motion: None,
        };
        if let Some(fixture) = PatchedFixture::of_type(show, fixture, &mut silent)? {
            let mut planner = Planner {
                fixture: &fixture,
                plan: &mut plan,
            };
            planner.visit(None, &fixture.fixture_type.parts, &ActsFromAbove::default());
        }
        plans.push(plan);
    }
    Ok(plans)
}

/// What acts on a lamp, from its own part up to the fixture.
#[derive(Clone, Default)]
struct ActsFromAbove {
    dimmers: Vec<DimOutput>,
    colors: Vec<ColorOutput>,
    beam: BeamPlan,
}

/// Walks the part tree of a fixture type and collects its lamps and the first motion with a known
/// travel.
struct Planner<'a> {
    fixture: &'a PatchedFixture<'a>,
    plan: &'a mut FixturePreviewPlan,
}

impl Planner<'_> {
    /// One part, or the type itself with `None`. The lamps are the lowest parts with a Dim or a
    /// Color. Everything from the lamp's part up acts on it; a virtual dimmer is already in the
    /// bytes of its color.
    fn visit(&mut self, part_id: Option<Uuid>, parts: &Vector<FixturePart>, above: &ActsFromAbove) {
        let mut acting = above.clone();
        let mut lights = false;
        let here = self.fixture.fixture_type.capabilities.iter();
        for capability in here.filter(|capability| capability.part_id == part_id) {
            let body = &capability.body;
            let kind = capability.held_by();
            lights |= matches!(kind, HeldBy::Dim | HeldBy::Color);
            if let Some(MotionOutput { pan, tilt, travel }) = self.fixture.motion_output(capability)
            {
                if self.plan.motion.is_none() {
                    self.plan.motion = travel.map(|travel| MotionPreviewPlan { pan, tilt, travel });
                }
            } else if body.dims_lights() {
                acting.dimmers.extend(self.fixture.dim_output(capability));
            } else if let Some(color) = self.fixture.color_output(capability) {
                acting.colors.push(color);
            } else {
                self.add_to_beam(capability, &mut acting.beam);
            }
            let dark = self.fixture.dark_settings(capability);
            acting.beam.dark_settings.extend(dark);
            // Settings with a color outside of a Color capability act as a filter in the beam.
            if kind != HeldBy::Color {
                let settings = self.fixture.wheel_settings(capability);
                if !settings.is_empty() {
                    acting.colors.push(ColorOutput::Wheel {
                        settings,
                        dark: Vec::new(),
                    });
                }
            }
        }
        let lamps_before = self.plan.lights.len();
        for part in parts {
            self.visit(Some(part.id), &part.parts, &acting);
        }
        if lights && self.plan.lights.len() == lamps_before {
            self.plan.lights.push(LightPlan {
                colors: acting.colors,
                dimmers: acting.dimmers,
                beam: acting.beam,
            });
        }
    }

    fn add_to_beam(&self, capability: &Capability, beam: &mut BeamPlan) {
        let ranged = |range: ChannelRange| self.fixture.range(capability, range);
        let off_default = |range: ChannelRange, settings: &[Setting]| {
            let default = self.fixture.default_of(range);
            let resting = settings
                .iter()
                .find(|setting| (setting.dmx_from..=setting.dmx_to).contains(&default));
            RangeOffDefault {
                range: ranged(range),
                default: resting.map_or(DmxRange::new(default, default), |setting| {
                    DmxRange::new(setting.dmx_from, setting.dmx_to)
                }),
            }
        };
        match &capability.body {
            CapabilityBody::Zoom(LevelPlay { range, .. }) => beam.zooms.push(ranged(*range)),
            CapabilityBody::Frost(LevelPlay { range, .. }) => beam.frosts.push(ranged(*range)),
            CapabilityBody::Iris(LevelPlay { range, .. }) => beam.irises.push(ranged(*range)),
            // Without its settings, because one setting often spans the whole range of a strobe and
            // would keep it from blinking.
            CapabilityBody::Strobe(LevelPlay { range, .. }) => {
                beam.strobes.push(off_default(*range, &[]));
            }
            // A picked setting sends its middle, so the default value alone would show a prism in
            // the setting that takes it out.
            CapabilityBody::Prism(LevelPlay { range, settings }) => {
                beam.prisms.push(off_default(*range, settings));
            }
            // A setting without an image is open.
            CapabilityBody::Gobo(LevelPlay { settings, .. }) => {
                let pictured = settings.iter().filter(|setting| setting.image.is_some());
                for (place, setting) in (1_u32..).zip(pictured) {
                    beam.gobos.push(GoboStretch {
                        stretch: self.fixture.setting(capability, setting),
                        gobo: GoboPreview {
                            place,
                            capability_id: capability.id,
                        },
                    });
                }
            }
            _ => {}
        }
    }
}
