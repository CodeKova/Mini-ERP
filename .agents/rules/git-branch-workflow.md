---
trigger: always_on
---

# Flujo de Ramas e Integración a `main`

- Toda modificación debe realizarse en una rama dedicada creada desde `main` actualizado:
  - `feat/<change-id>` para cambios de `specs-workspace/changes/<change-id>/`
  - `fix/<id>` para correcciones puntuales o hotfixes
  - `docs/<slug>` para documentación exclusivamente
- Al finalizar `/spec-archive <change-id>` con todas las compuertas en verde (`lint --corpus`, `check-invariants`, `sync --update-lock`), **commitear los cambios pendientes en la rama del cambio, mergear automáticamente en `main` y pushear `main` a `origin`**.
- **Prohibido** hacer `force-push` sobre `main`.
- Mantener cada rama y worktree acotado a un único `change-id`.
- Durante `/spec-apply`, respetar estrictamente `.unchained/.apply-lock.json` y no modificar rutas protegidas definidas en `.unchained/invariants.yaml`.
