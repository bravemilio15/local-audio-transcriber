/// Ventana que se analiza cada vez.
pub(crate) const WINDOW_MS: u64 = 10_000;
/// Une marcas del mismo sonido si las separa menos que esto.
pub(crate) const GAP_MS: u64 = 10_000;

/// Nombre en español de los sonidos que vale la pena marcar, con la seguridad mínima exigida.
///
/// El resto se ignora: un nombre dudoso estorba más de lo que ayuda.
pub fn sound_name(label: &str, probability: f32) -> Option<&'static str> {
    let (name, minimum) = match label {
        "Music" => ("Música", 0.6),
        "Singing" | "Choir" | "A capella" => ("Canto", 0.6),
        "Laughter" | "Giggle" | "Belly laugh" => ("Risas", 0.5),
        "Applause" | "Clapping" => ("Aplausos", 0.5),
        "Cheering" | "Crowd" => ("Público", 0.6),
        "Baby cry, infant cry" | "Crying, sobbing" => ("Llanto", 0.6),
        "Cough" => ("Tos", 0.6),
        "Telephone bell ringing" | "Ringtone" => ("Teléfono", 0.6),
        "Doorbell" | "Ding-dong" => ("Timbre", 0.6),
        "Knock" => ("Golpes en la puerta", 0.6),
        "Alarm" | "Siren" | "Smoke detector, smoke alarm" => ("Alarma", 0.6),
        "Bark" | "Dog" => ("Perro", 0.6),
        "Cat" | "Meow" => ("Gato", 0.6),
        "Gunshot, gunfire" | "Machine gun" => ("Disparos", 0.7),
        "Explosion" => ("Explosión", 0.7),
        "Rain" | "Thunderstorm" | "Thunder" => ("Lluvia o tormenta", 0.6),
        "Car alarm" | "Vehicle horn, car horn, honking" => ("Bocina", 0.6),
        _ => return None,
    };
    (probability >= minimum).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traduce_solo_lo_claro() {
        assert_eq!(sound_name("Music", 0.79), Some("Música"));
        assert_eq!(sound_name("Music", 0.28), None);
        assert_eq!(sound_name("Speech", 1.0), None);
    }
}
