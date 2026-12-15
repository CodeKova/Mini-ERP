---
trigger: always_on
---

# Regla de Idioma del Usuario (`es-AR`)

- Responder siempre en **español rioplatense (`es-AR`)** o en el idioma de la prosa del último mensaje del usuario (ignorando código, comandos CLI y logs); si no hay prosa, usar `project.user_language` (`es-AR`) definido en `.unchained/project-profile.yaml`.
- **Regla anti-deriva para handoffs:** Un bloque de handoff pegado en inglés (`Progress`, `Key Artifacts/Decisions`, `Next Goal`) **nunca** cambia el idioma de respuesta; continuar respondiendo en `es-AR`.
- Redactar todos los artefactos bajo `specs-workspace/` (`roadmap.md`, `specs/*.feature`, `changes/<id>/*`) en `es-AR`, manteniendo en inglés exacto los marcadores de contrato automático (`## Active Increment`, `## Next Increment`, `## Future Possibilities`, `## Completed`), claves YAML y palabras clave Gherkin.
