---
trigger: model_decision
description: Sincronización documental tras completar /spec-verify y /spec-archive
---

# Sincronización Post-Verificación (`post-verify-docs-sync`)

- Al finalizar `/spec-verify` en verde y archivar con `/spec-archive`, revisar si requieren actualización:
  - `specs-workspace/roadmap.md`: mover ítems completados, actualizar `Open Questions` resueltas o promover capacidades de `next` a `now`.
  - `.unchained/invariants.yaml`: registrar nuevos comandos reales verificables cuando se incorporen al proyecto (por ejemplo, `cargo test` y `cargo clippy` tras `core-bootstrap-sqlite`).
  - `source_of_truth.md` y `README.md`: reflejar decisiones arquitectónicas consolidadas o comandos operativos nuevos.
- Nunca contradecir las especificaciones vivas en `specs-workspace/specs/`; las especificaciones archivadas y `.unchained/invariants.yaml` son la fuente autoritativa del comportamiento implementado.
