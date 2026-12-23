# Quickstart: validar la importación bancaria a través del agente remoto

1. Crear un banco y una cuenta con 2 miembros → `200` ambos.
2. Subir un CSV con 3 filas (cabecera + 3 movimientos, uno positivo dos negativos) codificado en
   Base64 → `200`, lote `Parsed`, `recordCount: 3`.
3. `GET .../review` → 3 registros, ninguno duplicado (primera importación).
4. `POST .../confirm` con los 3 confirmados, sin receptor explícito para el ingreso → `200`,
   `ticketsCreated: 3`; el ingreso genera reparto de aportación 100% para el subidor del extracto
   (si es miembro), los gastos generan reparto de gasto+aportación igualitario entre los 2
   miembros.
5. Volver a subir el mismo CSV (mismo hash) → `GET .../review` del nuevo lote marca los 3 como
   duplicados de los ya importados.
6. `GET /api/bankaccounts/{id}/balance` → `currentBalance = initialBalance + suma con signo` de
   los movimientos importados.
7. `dotnet test` sigue en verde.
