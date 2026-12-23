-- V4 -- gestión completa de miembros (specs/019-agent-member-management), extiende la tabla
-- `members` ya creada en V1 (id/username/password_hash/role/is_active para el login). Puramente
-- aditiva -- nunca toca las columnas ya usadas por agent/src/auth/login.rs.

ALTER TABLE members ADD COLUMN name TEXT NOT NULL DEFAULT '';
ALTER TABLE members ADD COLUMN type TEXT NOT NULL DEFAULT 'Adult';
ALTER TABLE members ADD COLUMN telegram_id INTEGER;
ALTER TABLE members ADD COLUMN permissions TEXT NOT NULL DEFAULT '';
ALTER TABLE members ADD COLUMN monthly_income REAL NOT NULL DEFAULT 0;
