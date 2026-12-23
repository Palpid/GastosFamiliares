# Quickstart: validar gastos periódicos a través del agente remoto

1. Crear un gasto periódico mensual con `nextDate` de hoy y un reparto → `200`.
2. (Test unitario, no en vivo) Llamar a `generate_due_expenses` con "hoy" = la fecha del paso 1 →
   se crea un ticket con el reparto copiado, y `nextDate` avanza un mes.
3. Editar el gasto periódico (importe, repartos) → cambios persisten.
4. Borrar el gasto periódico → `GET` posterior → `404`.
5. `dotnet test` sigue en verde.

Nota: el ciclo horario real (FR-001) no se valida en vivo en este quickstart — un ciclo de una hora
no es practicable en una sesión de validación manual; su lógica (`generate_due_expenses`) sí queda
cubierta por tests unitarios deterministas (research.md R2).
