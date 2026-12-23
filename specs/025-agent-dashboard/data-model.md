# Data Model: Dashboard analítico a través del agente remoto

Sin tablas nuevas. `DashboardSummaryResponse` (respuesta, no persistida):

```
totalSpent, previousPeriodTotal?, changePercentage?, pendingCount,
categoryBreakdown: [{ categoryId, categoryName, amount, percentage }],
memberSplits: [{ memberId, memberName, contribution, expense, balance }],
topProducts: [{ productName, totalAmount, quantity }],
temporalEvolution: [{ date, amount }],
providerBreakdown: [{ providerId, providerName, amount, percentage }]
```

Mismos nombres/campos que `frontend/src/api/types.ts` (`DashboardSummaryResponse` y sub-tipos).
