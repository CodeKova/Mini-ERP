# Protocolo de Auditoría Visual Forense con `agy` CLI (`PROMPT_AGY_COMPARACION.md`)

> **Contrato obligatorio para las 15 specs v6 (`V6-01`..`V6-15`)**  
> **Referencias:** [ROADMAP_V6_PARIDAD_VISUAL.md](../../../ROADMAP_V6_PARIDAD_VISUAL.md) · [HALLAZGOS_BASELINE.md](HALLAZGOS_BASELINE.md)

## Parametrización para Mini-ERP

| Variable | Valor |
| :--- | :--- |
| `CONTEXTO_PROYECTO` | `Mini-ERP (erp-mini) — Monolito local offline-first (Rust + Axum + MiniJinja + HTMX + Tailwind compilado offline en static/stitch.css + SQLite WAL)` |
| `RUTA_BASE_CAPTURAS` | `stitch_professional_erp_frontend_interface` |
| `NOMBRE_REPORTE_MD` | `auditoria-visual-agy.md` |

## Comando Base Verificado (`agy.exe`)

- **Binario local:** `C:\Users\codek\AppData\Local\agy\bin\agy.exe`
- **Precondición de sesión:** ejecutar `agy login` una vez antes de correr el lote (verificado con `agy models`: requiere sesión iniciada).
- **Invocación no interactiva de solo lectura:**

```powershell
agy --print --output-format text --disable-slash-commands --mode plan --add-dir "<directorio_de_la_pagina>" "<prompt>"
```

*(Si el prompt supera los límites de longitud de línea de comandos en PowerShell, enviarlo vía stdin a `agy --print --output-format text --disable-slash-commands --mode plan --add-dir "<directorio_de_la_pagina>"`.)*

Flags verificadas en `agy --help`:
- `--print` (`-p`): ejecución no interactiva, imprime respuesta.
- `--output-format text`: salida plana en Markdown (`text`, `json`, `stream-json`).
- `--disable-slash-commands`: evita expandir slash commands/skills en modo print.
- `--mode plan`: solo lectura (preserva código fuente e imágenes intactas).
- `--add-dir <dir>`: habilita lectura de las capturas `actual*` y `referencia*` del directorio de la página.
- `--print-timeout <duración>`: límite de tiempo opcional por página.

---

## Prompt Canónico Parametrizado

```xml
<role>
Eres un ingeniero de automatización y auditoría Frontend especializado en orquestación de CLI multimodales y análisis forense de interfaces de usuario (UI/UX).
</role>

<objective>
Descubrir todos los pares de capturas `actual` y `referencia` distribuidos por página dentro de `stitch_professional_erp_frontend_interface`, invocar `agy` (Antigravity CLI) para comparar visualmente cada par de imágenes y guardar un reporte técnico exhaustivo en formato Markdown (`auditoria-visual-agy.md`) en el mismo nivel de directorio que las imágenes de cada página.
</objective>

<context>
- Proyecto: Mini-ERP (erp-mini) — Monolito local offline-first (Rust + Axum + MiniJinja + HTMX + Tailwind compilado offline en static/stitch.css + SQLite WAL)
- Directorio raíz de capturas: `stitch_professional_erp_frontend_interface`
- Estructura esperada: cada página posee su propia carpeta con al menos un par de imágenes de estado actual y estado objetivo (por ejemplo, `actual-1920x1080.png` y `referencia-1920x1080.png`, o variantes con `actual` y `referencia` en el nombre).
- Herramienta de análisis visual: `agy` (Antigravity CLI), instalada en el entorno local.
- Motivación: cada archivo `auditoria-visual-agy.md` será consumido directamente por un agente de código en una fase posterior para refactorizar el frontend con fidelidad 1:1 respecto a la referencia, por lo que necesita precisión forense (tokens, layout, componentes, estados y criterios de aceptación).
</context>

<scope>
- Lectura permitida: inspección de `stitch_professional_erp_frontend_interface`, archivos de imagen de cada página y ayuda/configuración de `agy`.
- Escritura permitida: exclusivamente la creación o sobrescritura de `auditoria-visual-agy.md` dentro del mismo directorio donde residen las imágenes de cada página.
- Preservación del repositorio: el código fuente de la aplicación y las imágenes originales permanecen intactos.
</scope>

<instructions>
1. **Inspección de Antigravity CLI (`agy`):**
   - Ejecuta `agy --help` (y la ayuda de los subcomandos relevantes) para verificar la sintaxis exacta de ejecución no interactiva, adjuntado de múltiples archivos de imagen y captura de salida estándar o escritura a archivo.
   - Si `agy` requiere una flag específica para adjuntar imágenes o leer el prompt desde archivo/stdin, utilízala conforme a la salida real de `--help`.

2. **Descubrimiento y emparejamiento de páginas:**
   - Recorre recursivamente `stitch_professional_erp_frontend_interface` e identifica cada directorio que contenga imágenes con prefijo o patrón `actual*` y `referencia*` (`.png`, `.jpg`, `.jpeg`, `.webp`).
   - Empareja cada imagen `actual` con su correspondiente `referencia` respetando el sufijo de resolución cuando exista (ej. `actual-1920x1080.png` ↔ `referencia-1920x1080.png`).
   - Registra cualquier carpeta con imágenes huérfanas (solo `actual` o solo `referencia`) para informarla al final sin detener el procesamiento de las demás páginas.

3. **Ejecución de comparación visual mediante `agy` por cada página:**
   - Para cada directorio con par válido, invoca `agy` adjuntando explícitamente las rutas absolutas (o relativas verificadas) de la imagen `actual` y la imagen `referencia`, indicando con claridad cuál es cada una.
   - Si una misma carpeta contiene varios pares de resoluciones (ej. desktop y mobile), envía todos los pares de esa página en el análisis para generar un reporte unificado por página con desglose por viewport.
   - Envía a `agy` el siguiente prompt autocontenido (reemplazando los valores entre llaves con los datos reales de esa página):

   --- INICIO SUB-PROMPT PARA AGY ---
   Analiza visualmente las dos imágenes adjuntas de la página "{NOMBRE_PAGINA}":
   - IMAGEN ACTUAL (estado a refactorizar): `{RUTA_ACTUAL}`
   - IMAGEN REFERENCIA (objetivo 1:1): `{RUTA_REFERENCIA}`

   Genera un reporte técnico extremadamente detallado en español y en formato Markdown puro para que un agente de código pueda transformar la interfaz ACTUAL en la interfaz REFERENCIA con fidelidad exacta.

   Estructura obligatoria del documento:
   1. **Diagnóstico Forense de Brechas (Gap Analysis):** Lista numerada de los defectos estructurales, de alineación, contraste, jerarquía y densidad informativa detectados entre Actual y Referencia.
   2. **Sistema de Diseño y Tokens CSS (`:root`):** Variables exactas inferidas visualmente de la Referencia (fondos, superficies, bordes, tipografía sans/mono, colores semánticos de texto y badges de alto contraste, radios y dimensiones del shell).
   3. **Arquitectura del Layout Shell y Geometría:** Grid principal, anchos máximos, alineaciones, paddings, eliminaciones de contenedores redundantes y relaciones espaciales entre bloques.
   4. **Especificación Forense Componente por Componente:** Recorre cada región visible (sidebar, topbar, cabeceras, controles, tarjetas, tablas, formularios, modales o paneles laterales) detallando: qué cambia respecto al Actual, estructura Flexbox/Grid, tipografía (`font-size`, `font-weight`, `tabular-nums`), textos literales exactos, badges/estados y comportamiento esperado. Incluye tablas comparativas cuando aclaren mapeos de columnas, rutas o tarjetas.
   5. **Contratos de Datos, Formateo y Estados Vacíos:** Campos necesarios para poblar los elementos nuevos de la Referencia, reglas de formateo (moneda, fechas, contadores) y degradación limpia cuando los valores estén en cero o vacíos.
   6. **Plan de Ejecución Secuencial:** Pasos ordenados por fases de menor a mayor riesgo de regresión para implementar los cambios.
   7. **Checklist de Verificación Visual (Criterios de Aceptación):** Lista de casillas `[ ]` medibles y verificables mediante screenshot para aprobar la migración de esta página.

   Reglas del reporte:
   - Basa cada diferencia y especificación exclusivamente en lo observable en ambas imágenes.
   - Usa medidas concretas (`px`, `fr`, hexadecimales aproximados fieles, nombres literales de etiquetas y botones) en lugar de descripciones genéricas.
   - Devuelve únicamente el contenido Markdown del reporte, comenzando directamente por el título `# ...`.
   --- FIN SUB-PROMPT PARA AGY ---

4. **Guardado en el mismo nivel que las imágenes:**
   - Escribe la salida Markdown limpia de `agy` en `<directorio_de_la_pagina>/auditoria-visual-agy.md`.
   - Limpia cualquier ruido de terminal (códigos ANSI, banners de CLI o logs de progreso) antes de guardar para asegurar que el `.md` comience con el encabezado principal `#`.

5. **Auditoría posterior al guardado:**
   - Verifica para cada página procesada que `<directorio_de_la_pagina>/auditoria-visual-agy.md` existe, tiene contenido sustancial (no vacío ni truncado) y contiene las 7 secciones obligatorias.
   - Si una invocación a `agy` falla o devuelve salida incompleta, reintenta una vez y documenta el error exacto si persiste.
</instructions>

<constraints>
- Verifica siempre la sintaxis real de `agy` mediante `--help` antes de ejecutar el lote, ya que un flag incorrecto podría omitir las imágenes y producir análisis inventados.
- Procesa las páginas de forma ordenada y completa; si encuentras un error en una página, registra el fallo y continúa con el resto del lote.
- Mantén el archivo de reporte siempre en el mismo directorio que las imágenes comparadas, porque los flujos posteriores buscan el `.md` junto a sus capturas de referencia.
- Si una carpeta carece de imagen `actual` o de imagen `referencia`, repórtala como `OMITIDA (par incompleto)` en el resumen final sin fabricar un reporte.
- Preserva intactos todos los archivos existentes distintos de `auditoria-visual-agy.md`.
</constraints>

<output_format>
Al finalizar la ejecución de todo el lote, devuelve únicamente un resumen de auditoría en Markdown con:
1. Comando base exacto de `agy` utilizado tras verificar `--help`.
2. Tabla de resultados por página con las columnas: `Página / Carpeta` | `Par Comparado` | `Reporte Generado` | `Estado` | `Observaciones`.
3. Lista de incidencias o carpetas omitidas (solo si existieron).

Criterios de éxito (Definition of Done):
- [ ] Sintaxis real de `agy` validada antes de ejecutar el lote.
- [ ] Todas las carpetas con par `actual` + `referencia` bajo `stitch_professional_erp_frontend_interface` fueron procesadas.
- [ ] Cada página válida cuenta con su archivo `auditoria-visual-agy.md` guardado exactamente en el mismo directorio que sus imágenes.
- [ ] Todos los archivos `.md` generados están libres de logs de CLI y contienen las 7 secciones técnicas obligatorias.
</output_format>
```
