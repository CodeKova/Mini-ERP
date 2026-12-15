---
trigger: always_on
---

# Semántica Gherkin y Lenguaje Ubicuo

- Escribir todas las palabras clave Gherkin en **inglés exacto**: `Feature`, `Rule`, `Scenario`, `Scenario Outline`, `Background`, `Given`, `When`, `Then`, `And`, `But`, `Examples`.
- Redactar títulos de `Feature`/`Rule`/`Scenario` y descripciones de pasos en **`es-AR`**, empleando los términos del glosario `bdd.ubiquitous_glossary` de `.unchained/project-profile.yaml` (`Turno de Caja`, `Arqueo Ciego`, `Boleta de Cuenta Corriente`, `Ledger`, `Asiento Compensatorio`, `Devolución`, `Ganancia Objetivo`, `Costo Aterrizado`, `Mili-unidad`, `Basis Points`, `Pedido POS`, `Documento Interno`).
- Mantener los pasos **declarativos**: expresar intención de negocio y resultados observables, nunca selectores CSS, consultas SQL ni detalles internos de transporte HTTP.
- Evitar pasos casi duplicados (`near_duplicate_step_threshold: 0.85`); reutilizar pasos existentes antes de introducir variantes.
