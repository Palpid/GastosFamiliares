# Research: Gastos periódicos a través del agente remoto

## R1 — Tarea en segundo plano sin compartir la conexión SQLite de la red

**Decisión**: `main.rs` lanza `tokio::spawn(periodic_expenses::run_hourly_loop(db_path))` una vez,
al arrancar, en paralelo al bucle de reconexión con el control plane. La tarea abre su propia
`storage::open(&db_path)` (mismo fichero, modo WAL ya activado) y llama a
`generate_due_expenses` cada hora con `tokio::time::interval`.

**Rationale**: `rusqlite::Connection` no es `Sync` — no se puede compartir entre tareas de tokio
sin un `Arc<Mutex<Connection>>`, que obligaría a tocar la firma de `rpc::dispatch::dispatch` y de
todo `run_connection` (usada en cada operación de negocio). Abrir una segunda conexión al mismo
fichero es la opción de menor superficie de cambio, y SQLite en modo WAL (ya activado en
`storage::open`) soporta exactamente este patrón: un escritor y lectores concurrentes desde
conexiones distintas, sin corrupción.

**Alternatives considered**: pasar la conexión ya abierta como `Arc<Mutex<Connection>>` a todo el
sistema — descartado por el alcance del cambio (afecta a cada handler ya escrito en las 5 rondas
anteriores) frente a la ganancia (una única conexión en vez de dos, irrelevante en este volumen de
datos doméstico).

## R2 — "Hoy" inyectable para poder testear FR-002 de forma determinista

**Decisión**: `generate_due_expenses(conn: &Connection, today: NaiveDate, registered_by_member_id: i64)`
recibe la fecha "de hoy" como parámetro en vez de llamar a `chrono::Local::now()` internamente — el
bucle de producción (`run_hourly_loop`) se la pasa; los tests unitarios pasan una fecha fija.

**Rationale**: sin este parámetro, testear "vencido si `nextDate` ≤ hoy" (FR-002) exigiría
manipular el reloj del sistema o esperar horas reales — inyectar la fecha es el patrón estándar
para lógica dependiente del tiempo, sin añadir ninguna dependencia nueva (ya existe `time` en
`Cargo.toml`, se usa `time::Date` en vez de añadir `chrono`).
