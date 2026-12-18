(() => {
  "use strict";

  const DRAFT_KEY = "erp_mini_compra_draft_v1";

  function newUuid() {
    if (window.crypto && typeof window.crypto.randomUUID === "function") {
      return window.crypto.randomUUID();
    }
    return "compra-" + Date.now() + "-" + Math.random().toString(16).slice(2);
  }

  function parseDecimalInt(raw, scale) {
    if (window.ErpUi && typeof window.ErpUi.parseDecimalToInt === "function") {
      return window.ErpUi.parseDecimalToInt(String(raw ?? ""), scale);
    }
    const trimmed = String(raw ?? "").trim();
    if (!trimmed) return null;
    if (trimmed.includes(".") && trimmed.includes(",")) return null;
    const sep = trimmed.includes(",") ? "," : ".";
    const parts = trimmed.split(sep);
    if (parts.length > 2) return null;
    const intPart = parts[0] === "" ? "0" : parts[0];
    const fracPart = parts.length === 2 ? parts[1] : "";
    if (!/^\d+$/.test(intPart) || (fracPart !== "" && !/^\d+$/.test(fracPart))) {
      return null;
    }
    const padded = (fracPart + "0".repeat(scale + 1)).slice(0, scale + 1);
    let val = Number(intPart) * Math.pow(10, scale) + Number(padded.slice(0, scale));
    if (Number(padded[scale] || "0") >= 5) val += 1;
    return val;
  }

  function formatIntDecimal(val, scale) {
    const n = Number.isFinite(val) ? Math.trunc(val) : 0;
    const factor = Math.pow(10, scale);
    const ent = Math.floor(Math.abs(n) / factor);
    const dec = String(Math.abs(n) % factor).padStart(scale, "0");
    return `${n < 0 ? "-" : ""}${ent},${dec}`;
  }

  function loadDraft() {
    try {
      const raw = window.localStorage.getItem(DRAFT_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (parsed && typeof parsed.idempotency_key === "string" && Array.isArray(parsed.items)) {
          return parsed;
        }
      }
    } catch (_) {
      // Ignorar borrador corrupto
    }
    return {
      idempotency_key: newUuid(),
      proveedor_id: null,
      tipo_comp: "A",
      nro_comp: "",
      ganancia_encabezado_bp: 3000,
      percepciones_centavos: 0,
      items: [],
    };
  }

  let draft = loadDraft();

  function saveDraft() {
    try {
      window.localStorage.setItem(DRAFT_KEY, JSON.stringify(draft));
    } catch (_) {
      // Ignorar cuota localStorage
    }
  }

  function clearDraft() {
    try {
      window.localStorage.removeItem(DRAFT_KEY);
    } catch (_) {
      // Ignorar error de limpieza
    }
    draft = {
      idempotency_key: newUuid(),
      proveedor_id: null,
      tipo_comp: "A",
      nro_comp: "",
      ganancia_encabezado_bp: 3000,
      percepciones_centavos: 0,
      items: [],
    };
  }

  function hasPendingItems() {
    return Array.isArray(draft.items) && draft.items.length > 0;
  }

  window.addEventListener("beforeunload", (event) => {
    if (hasPendingItems()) {
      event.preventDefault();
      event.returnValue = "";
    }
  });

  function renderGrid() {
    const grid = document.getElementById("compra-items-grid");
    if (!grid) return;
    grid.innerHTML = "";
    draft.items.forEach((item, idx) => {
      const row = document.createElement("div");
      row.className = "compra-item-row";
      row.innerHTML =
        `<label>Producto ID <input class="ctrl num" type="number" min="1" data-idx="${idx}" data-field="producto_id" value="${item.producto_id}"></label>` +
        `<label>Bultos <input class="ctrl num" type="number" min="1" data-idx="${idx}" data-field="cantidad_bultos" value="${item.cantidad_bultos}"></label>` +
        `<label>Unid/Bulto <input class="ctrl num" type="number" min="1" data-idx="${idx}" data-field="unidades_por_bulto" value="${item.unidades_por_bulto}"></label>` +
        `<label>Costo Neto ($) <input class="ctrl num" type="text" inputmode="decimal" data-idx="${idx}" data-field="costo_neto_centavos" data-scale="2" value="${formatIntDecimal(item.costo_neto_centavos, 2)}"></label>` +
        `<label>IVA (%) <input class="ctrl num" type="text" inputmode="decimal" data-idx="${idx}" data-field="iva_bp" data-scale="2" value="${formatIntDecimal(item.iva_bp, 2)}"></label>` +
        `<label>Flete (%) <input class="ctrl num" type="text" inputmode="decimal" data-idx="${idx}" data-field="flete_bp" data-scale="2" value="${formatIntDecimal(item.flete_bp, 2)}"></label>`;
      grid.appendChild(row);
    });
  }

  document.addEventListener("DOMContentLoaded", () => {
    const form = document.getElementById("compra-factura-form");
    const addBtn = document.getElementById("compra-add-item");
    const grid = document.getElementById("compra-items-grid");
    const feedback = document.getElementById("compra-feedback");
    if (!form || !addBtn || !grid) return;

    renderGrid();

    addBtn.addEventListener("click", () => {
      draft.items.push({
        producto_id: 1,
        cantidad_bultos: 1,
        unidades_por_bulto: 1,
        costo_neto_centavos: 0,
        iva_bp: 2100,
        flete_bp: 0,
      });
      saveDraft();
      renderGrid();
    });

    grid.addEventListener("change", (event) => {
      const target = event.target;
      if (!(target instanceof HTMLInputElement)) return;
      const idx = Number(target.dataset.idx);
      const field = target.dataset.field;
      if (!Number.isInteger(idx) || !field || !draft.items[idx]) return;

      const scale = Number(target.dataset.scale || 0);
      if (scale > 0) {
        const parsed = parseDecimalInt(target.value, scale);
        if (parsed === null || parsed < 0) {
          target.setAttribute("aria-invalid", "true");
          if (feedback) {
            feedback.textContent = "Formato numérico inválido: usá punto o coma decimal, no ambos.";
          }
          return;
        }
        target.removeAttribute("aria-invalid");
        draft.items[idx][field] = parsed;
      } else {
        draft.items[idx][field] = Number(target.value || 0);
      }
      saveDraft();
    });

    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      const submitBtn = document.getElementById("compra-submit-btn");
      if (submitBtn && submitBtn.disabled) return;

      const proveedorEl = document.getElementById("compra-proveedor");
      const tipoEl = document.getElementById("compra-tipo");
      const nroEl = document.getElementById("compra-nro");
      const ganEl = document.getElementById("compra-ganancia");
      const percEl = document.getElementById("compra-percepciones");

      const gananciaBp = parseDecimalInt(ganEl ? ganEl.value : "0", 2);
      const percepcionesCentavos = parseDecimalInt(percEl ? percEl.value : "0", 2);
      if (gananciaBp === null || gananciaBp < 0 || percepcionesCentavos === null || percepcionesCentavos < 0) {
        if (feedback) {
          feedback.textContent = "Formato numérico inválido en ganancia o percepciones: usá punto o coma decimal, no ambos.";
        }
        return;
      }

      const payload = {
        idempotency_key: draft.idempotency_key,
        proveedor_id: Number(proveedorEl ? proveedorEl.value : 0),
        tipo_comp: tipoEl ? tipoEl.value : "A",
        nro_comp: nroEl ? nroEl.value : "",
        ganancia_encabezado_bp: gananciaBp,
        percepciones_centavos: percepcionesCentavos,
        items: draft.items,
      };

      if (submitBtn) submitBtn.disabled = true;
      try {
        const resp = await fetch("/admin/compras/facturas", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(payload),
        });
        if (resp.status === 200 || resp.status === 201) {
          clearDraft();
          renderGrid();
          if (feedback) {
            feedback.textContent = "Factura confirmada correctamente.";
          }
          window.location.reload();
        } else {
          const msg = await resp.text();
          if (feedback) {
            feedback.textContent = "Error al confirmar factura: " + msg;
          }
        }
      } catch (_) {
        if (feedback) {
          feedback.textContent = "Error de conexión al confirmar factura.";
        }
      } finally {
        if (submitBtn) submitBtn.disabled = false;
      }
    });
  });
})();
