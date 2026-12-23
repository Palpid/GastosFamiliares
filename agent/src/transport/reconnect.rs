//! Backoff exponencial para la reconexión automática (FR-018, objetivo ≤30s — SC-008).

use std::time::Duration;

const INITIAL_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(16);

/// Con tope de 16s, incluso el peor caso (primer reintento falla justo tras recuperarse la red)
/// deja el segundo reintento muy por debajo del objetivo de 30s de SC-008. Se reinicia a
/// `INITIAL_DELAY` en cuanto una conexión se autentica correctamente (`reset`), para que una
/// caída posterior vuelva a reintentar rápido en vez de arrastrar el backoff de la anterior.
pub struct ReconnectBackoff {
    current: Duration,
}

impl Default for ReconnectBackoff {
    fn default() -> Self {
        Self::new()
    }
}

impl ReconnectBackoff {
    pub fn new() -> Self {
        Self {
            current: INITIAL_DELAY,
        }
    }

    pub fn next_delay(&mut self) -> Duration {
        let delay = self.current;
        self.current = (self.current * 2).min(MAX_DELAY);
        delay
    }

    pub fn reset(&mut self) {
        self.current = INITIAL_DELAY;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crece_exponencialmente_hasta_el_tope() {
        let mut backoff = ReconnectBackoff::new();
        assert_eq!(backoff.next_delay(), Duration::from_secs(1));
        assert_eq!(backoff.next_delay(), Duration::from_secs(2));
        assert_eq!(backoff.next_delay(), Duration::from_secs(4));
        assert_eq!(backoff.next_delay(), Duration::from_secs(8));
        assert_eq!(backoff.next_delay(), Duration::from_secs(16));
        assert_eq!(backoff.next_delay(), Duration::from_secs(16)); // tope, no sigue creciendo
    }

    #[test]
    fn reset_vuelve_al_delay_inicial() {
        let mut backoff = ReconnectBackoff::new();
        backoff.next_delay();
        backoff.next_delay();
        backoff.reset();
        assert_eq!(backoff.next_delay(), Duration::from_secs(1));
    }

    #[test]
    fn la_suma_de_los_primeros_reintentos_queda_muy_por_debajo_de_30s_sc008() {
        let mut backoff = ReconnectBackoff::new();
        let total: Duration = (0..4).map(|_| backoff.next_delay()).sum();
        assert!(
            total < Duration::from_secs(30),
            "1+2+4+8=15s, cumple el objetivo de SC-008"
        );
    }
}
