# Contrato de `delta.yaml` y Archivado Seguro

- En `specs-workspace/changes/<change-id>/delta.yaml`, el campo `targets[].operations[].content` debe contener siempre el **texto Gherkin literal completo** en bloque multilínea YAML (`content: |`), **nunca** una ruta de archivo como `"features/<archivo>.feature"`.
- El contenido embebido en `content: |` debe coincidir exactamente con el archivo `.feature` correspondiente en `specs-workspace/changes/<change-id>/features/`.
- Antes de cerrar `/spec-propose` (o antes de archivar), validar con `npx unchained archive <change-id> --dry-run` que no existan `[parse-error]` ni conflictos de merge.
- Al archivar un cambio hacia `specs-workspace/specs/`, asegurar que el harness BDD (`tests/bdd.rs`) apunte a `"specs-workspace/specs"` para ejecutar las especificaciones vivas.
