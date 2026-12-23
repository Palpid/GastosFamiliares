-- V10 -- captura y extracción de tickets por IA de visión (specs/031-agent-ticket-capture-vision).
-- Puramente aditiva: los campos "Detected*" del ticket (proveedor no encontrado en catálogo,
-- FR-007) no existían — el resto de columnas que esta capacidad necesita (tax_base, vat_total,
-- confidence, ticket_lines fiscales) ya las añadió V3__tickets_full.sql.

ALTER TABLE tickets ADD COLUMN detected_provider_type TEXT;
ALTER TABLE tickets ADD COLUMN detected_address TEXT;
ALTER TABLE tickets ADD COLUMN detected_city TEXT;
ALTER TABLE tickets ADD COLUMN detected_postal_code TEXT;
ALTER TABLE tickets ADD COLUMN detected_nif TEXT;
ALTER TABLE tickets ADD COLUMN detected_phone TEXT;
ALTER TABLE tickets ADD COLUMN detected_email TEXT;
ALTER TABLE tickets ADD COLUMN detected_website TEXT;
