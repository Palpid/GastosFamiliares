# Quickstart: validar el dashboard a través del agente remoto

1. Con al menos un ticket validado + reparto creado (de rondas anteriores), consultar el resumen
   para un rango que lo cubra → `200`, `totalSpent` y `memberSplits` reflejan los datos reales.
2. Consultar un rango sin ningún dato → `200`, todo en cero/listas vacías (SC-001).
3. `dotnet test` sigue en verde.
