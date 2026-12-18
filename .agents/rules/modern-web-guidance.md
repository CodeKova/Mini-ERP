---
trigger: model_decision
description: Uso obligatorio de /modern-web-guidance al iniciar cualquier tarea, propuesta o consulta sobre interfaz (UI) o experiencia de usuario (UX)
---

# Uso Obligatorio de `/modern-web-guidance` en Interfaz y UX

- Siempre que la tarea, propuesta, diseño, implementación o revisión involucre **interfaz (UI) o experiencia de usuario (UX)** —incluyendo plantillas `templates/` (MiniJinja/HTML), estilos `static/` (CSS), interacciones HTMX o Isla JS Vanilla, modales/diálogos/popovers, tablas, formularios, validación, accesibilidad, modo oscuro, transiciones, layout responsive o rendimiento visual (LCP/INP/CLS)— es **obligatorio comenzar usando `/modern-web-guidance`** antes de proponer patrones ad-hoc, escribir HTML/CSS/JS o sumar dependencias.
- **Flujo obligatorio al inicio:**
  1. Ejecutar búsquedas enfocadas de 2–5 palabras en inglés orientadas al componente o capacidad web (`npx.cmd -y modern-web-guidance@latest search "<query>"`), separando tareas compuestas en búsquedas individuales y sin ruido de framework o dominio.
  2. Recuperar las guías relevantes con `npx.cmd -y modern-web-guidance@latest retrieve "<id>"` (incluyendo guías de disciplina aplicables como `html`, `css`, `js`, `forms`, `accessibility`, `performance`).
  3. Adaptar las mejores prácticas recuperadas al stack de `Mini-ERP` (**MiniJinja + HTML semántico + CSS moderno + HTMX + Isla JS Vanilla**, sin introducir frameworks SPA ni violar `source_of_truth.md`), respetando los fallbacks indicados para funcionalidades fuera de *Baseline Widely available*.
  4. Al cerrar, contrastar lo implementado/propuesto contra las guías recuperadas y mencionar brevemente en una línea que se aplicó **Modern Web Guidance** cuando haya guiado los cambios.
- **No activar** en tareas puramente de backend (SQLite, repositorios Rust, migraciones, CLI, tests de dominio) ni infraestructura/CI sin componente de interfaz o UX.
