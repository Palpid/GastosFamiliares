# Implementation Plan: Importación de extractos bancarios a través del agente remoto

**Branch**: `024-agent-bank-import` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

Bancos + cuentas bancarias (+ saldo) + lotes de importación con parseo CSV simplificado + revisión
con detección de duplicados + confirmación que genera tickets con reparto, todo por el despacho
RPC genérico.

## Technical Context

**Storage**: `V9__bank_import.sql` — `banks`, `bank_accounts`, `bank_account_members`,
`bank_statement_imports`, `bank_statement_records`. `tickets` gana una columna
`bank_statement_record_id` (vínculo 1:1, FR-004).

**Transporte del fichero**: el CSV viaja como texto plano en el JSON cifrado (`contentBase64` o
directamente como string, ya que el canal ya está cifrado de extremo a extremo — no hace falta
Base64 salvo por si el CSV no es UTF-8 válido; se usa Base64 por consistencia con el patrón ya
establecido de imágenes en `specs/018` R3), no multipart/form-data — mismo motivo que la imagen de
ticket: el transporte del agente es JSON, no HTTP binario.

**Testing**: `cargo test` (dominio, incluida la lógica de reparto igualitario con remanente) + test
`dispatch()` de extremo a extremo.

## Constitution Check

Sin violaciones — mismo análisis que rondas anteriores.

## Project Structure

```text
agent/
├── migrations/V9__bank_import.sql
├── src/domain/
│   ├── banks.rs             # nuevo: Bank + BankAccount (+ miembros, saldo)
│   └── bank_import.rs       # nuevo: parseo CSV simplificado, import/record CRUD, revisión, confirmación
└── src/rpc/dispatch.rs      # + rutas /api/banks*, /api/bankaccounts*, /api/bank-imports*
```
