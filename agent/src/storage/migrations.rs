//! Runner de migraciones — ficheros SQL versionados embebidos en el binario (research.md R4).
//! Mismo espíritu que Evolve en el sistema .NET actual (Principio II de la constitución): siempre
//! aditivas, sin rollback, aplicadas en orden y registradas en una tabla de changelog propia.

use rusqlite::Connection;
use std::collections::HashSet;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema",
        sql: include_str!("../../migrations/V1__initial_schema.sql"),
    },
    Migration {
        version: 2,
        name: "tickets_minimal",
        sql: include_str!("../../migrations/V2__tickets_minimal.sql"),
    },
    Migration {
        version: 3,
        name: "tickets_full",
        sql: include_str!("../../migrations/V3__tickets_full.sql"),
    },
    Migration {
        version: 4,
        name: "members_full",
        sql: include_str!("../../migrations/V4__members_full.sql"),
    },
    Migration {
        version: 5,
        name: "providers_locations",
        sql: include_str!("../../migrations/V5__providers_locations.sql"),
    },
    Migration {
        version: 6,
        name: "product_catalog",
        sql: include_str!("../../migrations/V6__product_catalog.sql"),
    },
    Migration {
        version: 7,
        name: "settings",
        sql: include_str!("../../migrations/V7__settings.sql"),
    },
    Migration {
        version: 8,
        name: "periodic_expenses",
        sql: include_str!("../../migrations/V8__periodic_expenses.sql"),
    },
    Migration {
        version: 9,
        name: "bank_import",
        sql: include_str!("../../migrations/V9__bank_import.sql"),
    },
    Migration {
        version: 10,
        name: "vision_processing",
        sql: include_str!("../../migrations/V10__vision_processing.sql"),
    },
    Migration {
        version: 11,
        name: "mcp_keycloak_link",
        sql: include_str!("../../migrations/V11__mcp_keycloak_link.sql"),
    },
    Migration {
        version: 12,
        name: "bank_reconciliation",
        sql: include_str!("../../migrations/V12__bank_reconciliation.sql"),
    },
    Migration {
        version: 13,
        name: "advanced_bank_reconciliation",
        sql: include_str!("../../migrations/V13__advanced_bank_reconciliation.sql"),
    },
    Migration {
        version: 14,
        name: "family_contributions",
        sql: include_str!("../../migrations/V14__family_contributions.sql"),
    },
    Migration {
        version: 15,
        name: "mcp_prompts",
        sql: include_str!("../../migrations/V15__mcp_prompts.sql"),
    },
];

pub fn run_migrations(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    INTEGER PRIMARY KEY,
            name       TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );",
    )?;

    let applied: HashSet<i64> = {
        let mut stmt = conn.prepare("SELECT version FROM schema_migrations")?;
        let rows = stmt.query_map([], |row| row.get::<_, i64>(0))?;
        rows.collect::<Result<_, _>>()?
    };

    for m in MIGRATIONS {
        if applied.contains(&m.version) {
            continue;
        }
        conn.execute_batch(m.sql)?;
        conn.execute(
            "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
            rusqlite::params![m.version, m.name],
        )?;
        tracing::info!(version = m.version, name = m.name, "Migración aplicada");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aplica_todas_las_migraciones_y_es_idempotente_en_reejecuciones() {
        let conn = Connection::open_in_memory().unwrap();

        run_migrations(&conn).unwrap();
        run_migrations(&conn).unwrap(); // segunda pasada no debe fallar ni duplicar

        let applied_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(applied_count, MIGRATIONS.len() as i64);

        // Confirma que la tabla de V1 realmente se creó.
        conn.execute("INSERT INTO agent_meta (key, value) VALUES ('x', 'y')", [])
            .unwrap();
    }
}
