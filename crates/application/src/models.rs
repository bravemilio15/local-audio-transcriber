use serde::{Deserialize, Serialize};

use crate::ports::{Device, ModelId, ModelStore, Result, TranscriptionEngine};

/// Lo que elige la persona en Ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    #[default]
    Auto,
    Large,
    Light,
}

/// El modelo grande llega a 2,9 GB; se deja margen para el juego.
const LARGE_NEEDS_MB: u64 = 3500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelChoice {
    pub model: ModelId,
    /// Se quería el grande, pero ahora no cabe.
    pub low_memory: bool,
    /// No hay tarjeta dedicada: será más lento.
    pub slow: bool,
}

pub fn pick_model(quality: Quality, devices: &[Device]) -> ModelChoice {
    let gpu = devices.iter().filter(|d| d.discrete).max_by_key(|d| d.memory_total_mb);
    let fits = gpu.is_some_and(|d| d.memory_free_mb >= LARGE_NEEDS_MB);
    let model = match quality {
        Quality::Light => ModelId::Light,
        Quality::Large => ModelId::Large,
        Quality::Auto if fits => ModelId::Large,
        Quality::Auto => ModelId::Light,
    };
    ModelChoice {
        model,
        low_memory: quality == Quality::Auto && gpu.is_some() && !fits,
        slow: gpu.is_none(),
    }
}

/// Elige el modelo y lo deja cargado. Si ya hay uno que sirve, lo mantiene.
pub fn prepare(engine: &mut dyn TranscriptionEngine, models: &dyn ModelStore, quality: Quality) -> Result<ModelChoice> {
    let mut choice = match (quality, engine.loaded()) {
        // Con el modelo ya en la GPU, la memoria libre engaña: no se vuelve a medir.
        (Quality::Auto, Some(model)) => ModelChoice {
            model,
            low_memory: false,
            slow: false,
        },
        _ => pick_model(quality, &engine.devices()?),
    };
    let other = if choice.model == ModelId::Large { ModelId::Light } else { ModelId::Large };
    if !models.ready(choice.model) && models.ready(other) {
        choice.model = other;
    }
    engine.load(choice.model)?;
    Ok(choice)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(discrete: bool, free: u64) -> Device {
        Device {
            name: "x".into(),
            kind: "vulkan".into(),
            discrete,
            memory_total_mb: 8000,
            memory_free_mb: free,
        }
    }

    #[test]
    fn elige_segun_la_memoria() {
        assert_eq!(pick_model(Quality::Auto, &[gpu(false, 16_000), gpu(true, 5900)]).model, ModelId::Large);
        let c = pick_model(Quality::Auto, &[gpu(true, 2000)]);
        assert_eq!((c.model, c.low_memory), (ModelId::Light, true));
    }

    #[test]
    fn sin_tarjeta_dedicada_usa_el_ligero_y_avisa() {
        let c = pick_model(Quality::Auto, &[gpu(false, 16_000)]);
        assert_eq!((c.model, c.slow, c.low_memory), (ModelId::Light, true, false));
    }

    #[test]
    fn respeta_lo_que_se_elige() {
        assert_eq!(pick_model(Quality::Large, &[]).model, ModelId::Large);
        assert_eq!(pick_model(Quality::Light, &[gpu(true, 8000)]).model, ModelId::Light);
    }
}
