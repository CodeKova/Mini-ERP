---
trigger: always_on
---

# Apego a `source_of_truth.md` y Actualización Documental

- **Apego estricto a `source_of_truth.md`:** Toda propuesta, diseño, especificación Gherkin e implementación debe respetar el stack tecnológico, las invariantes (`INV-DB-*`, `INV-MONEY-*`, `INV-PERF-*`, `INV-SEC-*`), las reglas de negocio y el alcance definidos en `source_of_truth.md`.
- **Actualización con confirmación:** Si una decisión técnica o de negocio exige modificar `source_of_truth.md`, detenerse y pedir **confirmación explícita del usuario** antes de editarlo. Está prohibido introducir divergencias silenciosas entre el código y `source_of_truth.md`.
- **Documentación siempre actualizada:** Tras cada cambio relevante (nuevas funcionalidades, subcomandos CLI, variables de entorno, rutas HTTP, invariantes, reglas o archivados), actualizar siempre la documentación pertinente (`README.md`, `AGENTS.md`, `specs-workspace/roadmap.md`, `.unchained/invariants.yaml` y `source_of_truth.md` si el usuario lo aprueba).
- **Consistencia con especificaciones vivas:** Mantener alineación sin contradicciones entre `specs-workspace/specs/`, `.unchained/invariants.yaml`, `source_of_truth.md` y `README.md`.
