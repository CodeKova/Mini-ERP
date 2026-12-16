(() => {
  "use strict";

  function newUuid() {
    if (window.crypto && typeof window.crypto.randomUUID === "function") {
      return window.crypto.randomUUID();
    }
    return "dev-" + Date.now() + "-" + Math.random().toString(16).slice(2);
  }

  function parseMili(raw) {
    if (window.ErpUi && typeof window.ErpUi.parseDecimalToInt === "function") {
      return window.ErpUi.parseDecimalToInt(String(raw ?? ""), 3);
    }
    const trimmed = String(raw ?? "").trim();
    if (!trimmed || (trimmed.includes(".") && trimmed.includes(","))) return null;
    const sep = trimmed.includes(",") ? "," : ".";
    const parts = trimmed.split(sep);
    if (parts.length > 2) return null;
    const intPart = parts[0] === "" ? "0" : parts[0];
    const fracPart = parts.length === 2 ? parts[1] : "";
    if (!/^\d+$/.test(intPart) || (fracPart !== "" && !/^\d+$/.test(fracPart))) return null;
    const padded = (fracPart + "0000").slice(0, 4);
    let val = Number(intPart) * 1000 + Number(padded.slice(0, 3));
    if (Number(padded[3] || "0") >= 5) val += 1;
    return val;
  }

  document.addEventListener("DOMContentLoaded", () => {
    const form = document.getElementById("devolucion-form");
    const destinoEl = document.getElementById("dev-destino");
    const boletaGroup = document.getElementById("dev-boleta-group");
    const cambioGroup = document.getElementById("dev-cambio-group");
    const addItemBtn = document.getElementById("dev-add-item");
    const addCambioBtn = document.getElementById("dev-add-cambio-item");
    const itemsList = document.getElementById("dev-items-list");
    const cambioList = document.getElementById("dev-cambio-items-list");
    const feedback = document.getElementById("devolucion-feedback");
    const openConfirmBtn = document.getElementById("dev-open-confirm");
    const modalEl = document.getElementById("modal-confirmar-devolucion");
    if (!form || !destinoEl) return;

    let idempotencyKey = newUuid();

    function syncVisibility() {
      const val = destinoEl.value;
      if (boletaGroup) boletaGroup.hidden = val !== "REDUCCION_CC";
      if (cambioGroup) cambioGroup.hidden = val !== "CAMBIO";
    }

    destinoEl.addEventListener("change", syncVisibility);
    syncVisibility();

    if (addItemBtn && itemsList) {
      addItemBtn.addEventListener("click", () => {
        const row = document.createElement("div");
        row.className = "dev-item-row actions-row";
        row.innerHTML =
          '<label>Producto ID <input class="num" type="number" min="1" name="dev_producto_id" required></label>' +
          '<label>Cantidad <input class="num" type="text" inputmode="decimal" name="dev_cantidad" value="1,000" required></label>';
        itemsList.appendChild(row);
      });
    }

    if (addCambioBtn && cambioList) {
      addCambioBtn.addEventListener("click", () => {
        const row = document.createElement("div");
        row.className = "dev-cambio-row actions-row";
        row.innerHTML =
          '<label>Producto reemplazo ID <input class="num" type="number" min="1" name="cambio_producto_id"></label>' +
          '<label>Cantidad <input class="num" type="text" inputmode="decimal" name="cambio_cantidad" value="1,000"></label>';
        cambioList.appendChild(row);
      });
    }

    async function submitDevolucion() {
      if (openConfirmBtn && openConfirmBtn.disabled) return;
      if (openConfirmBtn) openConfirmBtn.disabled = true;

      try {
        const destino = destinoEl.value;
        const ventaRaw = document.getElementById("dev-venta-id")?.value?.trim() || "";
        const boletaRaw = document.getElementById("dev-boleta-id")?.value?.trim() || "";
        const motivo = document.getElementById("dev-motivo")?.value?.trim() || "";
        const supUser = document.getElementById("dev-supervisor-username")?.value?.trim() || "";
        const supPin = document.getElementById("dev-supervisor-pin")?.value?.trim() || "";

        if (!motivo) {
          if (feedback) feedback.textContent = "Ingresá un motivo para la Devolución.";
          return;
        }
        if (destino === "REDUCCION_CC" && !boletaRaw) {
          if (feedback) feedback.textContent = "REDUCCION_CC requiere indicar el ID de Boleta de Cuenta Corriente.";
          return;
        }

        const items = [];
        const rows = itemsList ? itemsList.querySelectorAll(".dev-item-row") : [];
        for (const r of rows) {
          const pid = Number(r.querySelector('input[name="dev_producto_id"]')?.value || 0);
          const cantMili = parseMili(r.querySelector('input[name="dev_cantidad"]')?.value || "");
          if (!pid || cantMili === null || cantMili <= 0) {
            if (feedback) feedback.textContent = "Revisá los ítems a devolver: formato numérico inválido.";
            return;
          }
          items.push({ producto_id: pid, cantidad_mili: cantMili });
        }

        let cambioVenta = null;
        if (destino === "CAMBIO") {
          const itemsNuevos = [];
          const cRows = cambioList ? cambioList.querySelectorAll(".dev-cambio-row") : [];
          for (const cr of cRows) {
            const pid = Number(cr.querySelector('input[name="cambio_producto_id"]')?.value || 0);
            const cantMili = parseMili(cr.querySelector('input[name="cambio_cantidad"]')?.value || "");
            if (pid > 0) {
              if (cantMili === null || cantMili <= 0) {
                if (feedback) feedback.textContent = "Cantidad inválida en ítems de reemplazo.";
                return;
              }
              itemsNuevos.push({ producto_id: pid, cantidad_mili: cantMili, descuento_bp: 0 });
            }
          }
          if (itemsNuevos.length === 0) {
            if (feedback) feedback.textContent = "La modalidad CAMBIO requiere al menos un ítem de reemplazo.";
            return;
          }
          cambioVenta = { items_nuevos: itemsNuevos };
        }

        const payload = {
          idempotency_key: idempotencyKey,
          venta_id: ventaRaw ? Number(ventaRaw) : null,
          boleta_id: boletaRaw ? Number(boletaRaw) : null,
          destino_monetario: destino,
          motivo,
          items,
          cambio_venta: cambioVenta,
          supervisor_auth: supUser && supPin ? { username: supUser, pin: supPin } : null,
        };

        const resp = await fetch("/caja/devoluciones", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(payload),
        });

        if (resp.ok) {
          const res = await resp.json();
          idempotencyKey = newUuid();
          if (feedback) {
            feedback.textContent = `Devolución #${res.devolucion_id} registrada correctamente (${destino}).`;
          }
          form.reset();
          syncVisibility();
        } else {
          const errMsg = await resp.text();
          if (feedback) feedback.textContent = "Error al registrar devolución: " + errMsg;
        }
      } catch (_) {
        if (feedback) feedback.textContent = "Error de conexión al registrar la Devolución.";
      } finally {
        if (openConfirmBtn) openConfirmBtn.disabled = false;
      }
    }

    if (modalEl) {
      modalEl.addEventListener("erp:modal-confirm", submitDevolucion);
    }
  });
})();
