# Feature Specification: Un email de Keycloak no puede ser administrador de dos familias a la vez

**Feature Branch**: `046-family-keycloak-organizations`

**Created**: 2026-09-01

**Status**: Clarified

**Input**: User description original: "Cada familia (instancia del agente) debe corresponder a
una Organization de Keycloak, en vez de que todos los usuarios de todas las familias compartan el
mismo pool plano sin separación (situación actual, decidida en specs/037 pero que ahora causa un
problema real: colisiones de username/email entre familias distintas al aprovisionar el admin en
Keycloak)."

**Historia completa de esta spec (dos pivotes, mismo día)**:
1. Se planteó como "familia = Organization de Keycloak" + "eliminar el admin sembrado por
   defecto, exigir alta real en el primer arranque". Se implementó y verificó en vivo Keycloak
   Organizations en el realm real — funcionaba, pero el usuario decidió que era sobredimensionado
   (*"Unico control, no podemos tener mismo email o mismo nombre"*). Se sustituyó por un atributo
   simple (`familyInstanceId`) en el propio usuario de Keycloak.
2. Con esa base ya simplificada, el usuario reconsideró también la parte del alta obligatoria en
   el primer arranque: *"Volvamos al origen. Sembraremos el usuario admin con la contraseña. El
   problema solo esta al activar el mcp. Que es cuando validaremos el email y el password. Si no
   usan mcp, no hay registro."* Es decir: el admin local se sigue sembrando como siempre
   (`admin`/`admin123`, comportamiento original, sin ningún cambio) — el único control real que
   hacía falta es que, en el momento en que alguien activa la integración con Keycloak (y por
   tanto aporta un email real), ese email no pueda pertenecer ya a otra familia. Si nadie activa
   MCP, no hace falta ningún registro ni validación adicional.

Este documento describe el diseño final tras ambos pivotes: **una sola historia de usuario**.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Un email de Keycloak no puede ser administrador de dos familias a la vez (Priority: P1)

Si dos familias distintas intentan usar el mismo email al activar la integración con Keycloak
(vínculo MCP), el sistema lo rechaza con un mensaje explícito en vez de vincular en silencio la
segunda familia a la identidad de Keycloak de la primera.

**Why this priority**: Es el único control real que motivó esta spec tras los dos pivotes —
corrige el comportamiento anterior de `ensure_user` (reutilizaba en silencio un email ya
existente), que era un fallo silencioso peligroso ante una coincidencia real de emails entre dos
familias distintas activando MCP.

**Independent Test**: Con dos familias, activar la integración de Keycloak en la segunda usando
el mismo email que ya usó la primera y comprobar que se rechaza con un error explícito, sin crear
ningún vínculo cruzado.

**Acceptance Scenarios**:

1. **Given** un email de Keycloak ya vinculado como administrador de la familia A, **When** la
   familia B intenta aprovisionar su administrador con ese mismo email al activar MCP, **Then**
   la operación falla con un mensaje explícito de email en uso por otra familia, y no se crea
   ningún vínculo entre el administrador de B y el usuario de Keycloak de A.
2. **Given** ese mismo email, **When** pertenece a un miembro de la propia familia B que ya se
   vinculó antes (o a un usuario de Keycloak sin ninguna familia registrada todavía), **Then** la
   operación se comporta igual que hoy (reutiliza el vínculo existente, o lo reclama para la
   familia B) — el rechazo es solo entre familias distintas.
3. **Given** una familia que nunca activa la integración con Keycloak, **When** opera con el admin
   local sembrado por defecto, **Then** no se le exige ningún email real ni ningún registro
   adicional — el control de esta spec solo se activa en el momento de vincular MCP.

### Edge Cases

- ¿Qué pasa con un usuario de Keycloak que ya existiera antes de esta spec, sin ningún registro de
  a qué familia pertenece? Se trata como sin dueño — la primera familia que lo aprovisiona lo
  reclama, sin bloquear a nadie.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-006**: Si el email a aprovisionar en Keycloak (al activar MCP) ya pertenece a un usuario
  existente marcado como administrador de OTRA familia, el sistema MUST rechazar la operación con
  un error explícito ("email ya en uso por otra familia") en vez de reutilizar en silencio ese
  usuario.
- **FR-007**: Si el email a aprovisionar ya pertenece a un usuario existente marcado como de la
  MISMA familia (o sin ninguna familia registrada todavía), el sistema conserva el comportamiento
  actual de reutilizar/vincular ese usuario existente, reclamándolo para esta familia si no tenía
  dueño.
- **FR-011**: El control de unicidad (FR-006/FR-007) MUST implementarse mediante un atributo en el
  propio usuario de Keycloak que registra qué familia (`InstanceId`) lo dio de alta — sin crear
  ninguna agrupación/Organization ni ninguna infraestructura adicional en Keycloak.
- **FR-012**: El sistema MUST seguir sembrando un administrador local por defecto
  (`admin`/`admin123`, comportamiento ya existente desde antes de esta spec) en el primer
  arranque — esta spec NO introduce ningún alta obligatoria ni asistente de configuración
  inicial. El único punto donde se exige y valida un email real es al activar MCP.

*(Las FR de la primera versión de esta spec sobre Organizations, y las del alta obligatoria del
admin en el primer arranque, quedan retiradas por los dos pivotes — ver la historia completa al
inicio del documento.)*

### Key Entities *(include if feature involves data)*

- **Usuario de Keycloak (externo)**: gana un atributo nuevo, `familyInstanceId` — el `InstanceId`
  de la familia que lo dio de alta por primera vez; es el único dato nuevo que introduce esta
  spec en Keycloak.
- **member_keycloak_links (agente, existente)**: vínculo Member↔`sub` de Keycloak — sin cambios.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-003**: Un intento de usar, en una segunda familia, un email de administrador ya usado por
  otra familia se rechaza en el 100% de los casos con un mensaje explícito, nunca con un vínculo
  cruzado silencioso.
- **SC-005**: Ninguna familia que no active MCP se ve afectada por esta spec — cero cambios de
  comportamiento en el arranque, login, o uso normal del agente sin Keycloak.

## Assumptions

- No hay ninguna instancia en producción todavía (producto no liberado) — esta spec no necesita
  ningún plan de migración para usuarios de Keycloak preexistentes sin el atributo
  `familyInstanceId`.
