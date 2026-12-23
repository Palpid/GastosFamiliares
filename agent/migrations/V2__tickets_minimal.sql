-- V2 -- subconjunto MÍNIMO de specs/001-ticket-capture-vision / specs/002-ticket-review-lifecycle
-- necesario para portar UNA capacidad de negocio de referencia de extremo a extremo (Fase 6, US4,
-- T040) -- no es el port completo de esas specs (sin líneas, sin repartos, sin proveedores; eso
-- queda para T044, una spec de implementación por capacidad restante).
CREATE TABLE IF NOT EXISTS tickets (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    description  TEXT NOT NULL,
    ticket_date  TEXT NOT NULL, -- formato ISO 8601 (YYYY-MM-DD)
    total        REAL NOT NULL
);
