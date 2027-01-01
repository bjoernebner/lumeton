use super::{ConsoleMessageError, RendererUpdate, Session};
use crate::compile::{CompileError, effect_preview};
use crate::library::Library;
use crate::model::{ClipContent, Effect, EffectFile, HoldsKind, Mode, ObjectKind, Show, ShowError};
use crate::runtime::{CompiledEffectPreview, EffectPreviewSource};
use crate::value::Value;
use uuid::Uuid;

/// The previewed effect and what it was compiled from, so an edit elsewhere in the show compiles
/// nothing.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Preview {
    source: EffectPreviewSource,
    effect: Effect,
    mode: Mode,
    parameter_values: Vec<Value>,
}

impl Preview {
    /// On a grid, in the start mode of its form and with its start values.
    fn on_its_own(source: EffectPreviewSource, effect: Effect) -> Self {
        Self {
            source,
            mode: Mode::start_of(effect.form(), HoldsKind::Grid),
            parameter_values: effect.parameter_start_values(),
            effect,
        }
    }

    /// The preview as show and library have its effect now.
    fn of(
        source: EffectPreviewSource,
        show: &Show,
        library: &Library,
    ) -> Result<Self, ConsoleMessageError> {
        match source {
            EffectPreviewSource::Show(id) => Ok(Self::on_its_own(source, show.effect(id)?.clone())),
            EffectPreviewSource::Library(id) => {
                let named = library.read::<EffectFile>(id).map_err(|error| {
                    ConsoleMessageError::LibraryEffectUnreadable {
                        id,
                        reason: error.to_string(),
                    }
                })?;
                Ok(Self::on_its_own(source, named.into_effect(id)))
            }
            EffectPreviewSource::Clip(id) => clip_effect(source, show, id),
        }
    }

    fn compile(&self) -> Result<CompiledEffectPreview, CompileError> {
        effect_preview(&self.effect, self.mode, &self.parameter_values, self.source)
    }
}

impl Session {
    /// Starts the preview, or ends it with `None`. A library effect is read from its file once.
    pub(super) fn choose_effect_preview(
        &mut self,
        source: Option<EffectPreviewSource>,
    ) -> Result<(), ConsoleMessageError> {
        let Some(source) = source else {
            self.preview = None;
            self.send_to_renderer(RendererUpdate::EffectPreview(None));
            return Ok(());
        };
        let preview = Preview::of(source, self.current_show(), &self.library)?;
        let compiled =
            preview
                .compile()
                .map_err(|error| ConsoleMessageError::EffectNotCompiled {
                    id: preview.effect.id,
                    reason: error.to_string(),
                })?;
        self.preview = Some(preview);
        self.send_to_renderer(RendererUpdate::EffectPreview(Some(Box::new(compiled))));
        Ok(())
    }

    /// After an edit the preview follows its effect or clip, and ends when that is gone. A library
    /// effect stays as it was read.
    pub(super) fn follow_effect_preview(&mut self) {
        let Some(preview) = &self.preview else {
            return;
        };
        if matches!(preview.source, EffectPreviewSource::Library(_)) {
            return;
        }
        let followed = Preview::of(preview.source, self.current_show(), &self.library).ok();
        if followed.as_ref() == Some(preview) {
            return;
        }
        // The show compiled with this effect, so the preview should too. If not, the Log says why.
        let compiled = match followed.as_ref().map(Preview::compile) {
            Some(Ok(compiled)) => Some(Box::new(compiled)),
            Some(Err(error)) => {
                self.news.report(&error);
                None
            }
            None => None,
        };
        self.preview = followed;
        self.send_to_renderer(RendererUpdate::EffectPreview(compiled));
    }
}

/// The effect of the clip in its mode and with its parameter values.
fn clip_effect(
    source: EffectPreviewSource,
    show: &Show,
    clip_id: Uuid,
) -> Result<Preview, ConsoleMessageError> {
    let clip = show
        .clips()
        .find(|clip| clip.id == clip_id)
        .ok_or(ShowError::NotFound {
            kind: ObjectKind::Clip,
            id: clip_id,
        })?;
    let ClipContent::Effect(played) = &clip.content else {
        return Err(ConsoleMessageError::SceneClipWithoutPreview(clip_id));
    };
    let effect = show.effect(played.effect_id)?.clone();
    Ok(Preview {
        source,
        parameter_values: effect.parameter_values_of_clip(&played.parameters),
        mode: played.mode,
        effect,
    })
}
