(() => {
  "use strict";

  const DRAFT_KEY = "erp_mini_compra_draft_v1";

  function newUuid() {
    if (window.crypto && typeof window.crypto.randomUUID === "function") {
      return window.crypto.randomUUID();
    }
    return "compra-" + Date.now() + "-" + Math.random().toString(16).slice(2);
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
        `<label>Producto ID <input type="number" min="1" data-idx="${idx}" data-field="producto_id" value="${item.producto_id}"></label>` +
        `<label>Bultos <input type="number" min="1" data-idx="${idx}" data-field="cantidad_bultos" value="${item.cantidad_bultos}"></label>` +
        `<label>Unid/Bulto <input type="number" min="1" data-idx="${idx}" data-field="unidades_por_bulto" value="${item.unidades_por_bulto}"></label>` +
        `<label>Costo Neto (c) <input type="number" min="0" data-idx="${idx}" data-field="costo_neto_centavos" value="${item.costo_neto_centavos}"></label>` +
        `<label>IVA (bp) <input type="number" min="0" data-idx="${idx}" data-field="iva_bp" value="${item.iva_bp}"></label>` +
        `<label>Flete (bp) <input type="number" min="0" data-idx="${idx}" data-field="flete_bp" value="${item.flete_bp}"></label>`;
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

    grid.addEventListener("input", (event) => {
      const target = event.target;
      if (!(target instanceof HTMLInputElement)) return;
      const idx = Number(target.dataset.idx);
      const field = target.dataset.field;
      if (!Number.isInteger(idx) || !field || !draft.items[idx]) return;
      draft.items[idx][field] = Number(target.value || 0);
      saveDraft();
    });

    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      const proveedorEl = document.getElementById("compra-proveedor");
      const tipoEl = document.getElementById("compra-tipo");
      const nroEl = document.getElementById("compra-nro");
      const ganEl = document.getElementById("compra-ganancia");
      const percEl = document.getElementById("compra-percepciones");

      const payload = {
        idempotency_key: draft.idempotency_key,
        proveedor_id: Number(proveedorEl ? proveedorEl.value : 0),
        tipo_comp: tipoEl ? tipoEl.value : "A",
        nro_comp: nroEl ? nroEl.value : "",
        ganancia_encabezado_bp: Number(ganEl ? ganEl.value : 0),
        percepciones_centavos: Number(percEl ? percEl.value : 0),
        items: draft.items,
      };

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
      } catch (err) {
        if (feedback) {
          feedback.textContent = "Error de red; el borrador local se conserva.";
        }
      }
    });
  });
})();
