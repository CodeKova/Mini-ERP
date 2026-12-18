(() => {
  "use strict";

  const LOCK_STORAGE_KEY = "erp_terminal_lock_id";
  const HEARTBEAT_INTERVAL_MS = 60000;
  const LOCK_TTL_SECS = 600;

  function getTerminalLockId() {
    let id = window.sessionStorage.getItem(LOCK_STORAGE_KEY);
    if (!id) {
      if (window.crypto && typeof window.crypto.randomUUID === "function") {
        id = window.crypto.randomUUID();
      } else {
        id = "term-" + Date.now() + "-" + Math.random().toString(16).slice(2);
      }
      window.sessionStorage.setItem(LOCK_STORAGE_KEY, id);
    }
    return id;
  }

  const terminalLockId = getTerminalLockId();
  let activePedidoId = null;
  let heartbeatTimer = null;
  let eventSource = null;

  function stopHeartbeat() {
    if (heartbeatTimer !== null) {
      window.clearInterval(heartbeatTimer);
      heartbeatTimer = null;
    }
  }

  function startHeartbeat(pedidoId) {
    stopHeartbeat();
    activePedidoId = pedidoId;
    if (!activePedidoId) return;
    heartbeatTimer = window.setInterval(async () => {
      try {
        const resp = await fetch(`/caja/pedidos/${activePedidoId}/heartbeat`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ terminal_lock_id: terminalLockId }),
        });
        if (!resp.ok) {
          stopHeartbeat();
          activePedidoId = null;
        }
      } catch (_) {
        // Reintento en el siguiente ciclo
      }
    }, HEARTBEAT_INTERVAL_MS);
  }

  async function refreshCajaCola() {
    const container = document.getElementById("caja-pedidos-cola");
    if (!container) return;
    try {
      const resp = await fetch("/caja/pedidos");
      if (!resp.ok) return;
      const pedidos = await resp.json();
      container.innerHTML = "";
      if (!Array.isArray(pedidos) || pedidos.length === 0) {
        container.textContent = "Sin pedidos activos en cola.";
        return;
      }
      for (const p of pedidos) {
        const row = document.createElement("div");
        row.className = "pedido-row";
        row.dataset.pedidoId = String(p.id);
        const esMio = p.estado === "EN_PROCESO" && p.terminal_lock_id === terminalLockId;
        const nowSecs = Math.floor(Date.now() / 1000);
        const lockVencido =
          p.estado === "EN_PROCESO" &&
          !esMio &&
          p.locked_at !== null &&
          p.locked_at !== undefined &&
          nowSecs - Number(p.locked_at) >= LOCK_TTL_SECS;
        if (esMio) {
          row.setAttribute("data-lock-propio", "true");
        }
        if (lockVencido) {
          row.setAttribute("data-lock-vencido", "true");
        }
        const totalTxt =
          window.ErpUi && typeof window.ErpUi.formatCentavosArs === "function"
            ? window.ErpUi.formatCentavosArs(p.total_centavos)
            : `$ ${(Number(p.total_centavos || 0) / 100).toFixed(2).replace(".", ",")}`;
        const lockBadge = lockVencido
          ? ` <span class="badge badge-danger">Bloqueo vencido (&ge; 600 s)</span>`
          : p.estado === "EN_PROCESO" && !esMio
            ? ` <span class="badge badge-warning">Bloqueo vigente</span>`
            : "";
        row.innerHTML =
          `<span>#${p.id} — ${p.estado}${lockBadge} — Total: <strong class="num">${totalTxt}</strong></span> ` +
          (p.estado === "PENDIENTE"
            ? `<button type="button" class="btn btn-secondary" data-action="tomar" data-id="${p.id}">Tomar</button>`
            : esMio
              ? `<button type="button" class="btn btn-ghost" data-action="liberar" data-id="${p.id}">Liberar</button> ` +
                `<button type="button" class="btn btn-primary" data-action="cobrar" data-id="${p.id}" data-total="${p.total_centavos}">Cobrar Efectivo</button>`
              : `<button type="button" class="btn btn-secondary" data-action="retomar" data-id="${p.id}">Liberar y retomar</button>`);
        container.appendChild(row);
      }
    } catch (_) {
      // Silencioso en fallo transitorio de red
    }
  }

  function updateSseBadge(state) {
    const label = document.getElementById("sse-status-label");
    if (!label) return;
    if (state === "open") {
      label.textContent = "SSE Activo";
      label.className = "badge badge-success";
    } else if (state === "paused") {
      label.textContent = "SSE Pausado";
      label.className = "badge badge-warning";
    } else {
      label.textContent = "SSE Inactivo";
      label.className = "badge";
    }
  }

  function closeStream() {
    if (eventSource !== null) {
      eventSource.close();
      eventSource = null;
    }
    updateSseBadge(document.hidden ? "paused" : "closed");
  }

  function openStream() {
    if (document.hidden || !document.getElementById("caja-pedidos-cola")) return;
    closeStream();
    eventSource = new EventSource("/caja/pedidos/stream");
    updateSseBadge("open");
    eventSource.addEventListener("pedido", () => {
      refreshCajaCola();
    });
    eventSource.onerror = () => {
      updateSseBadge("paused");
    };
  }

  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      closeStream();
    } else {
      refreshCajaCola();
      openStream();
    }
  });

  document.addEventListener("DOMContentLoaded", () => {
    const cajaCola = document.getElementById("caja-pedidos-cola");
    if (cajaCola) {
      refreshCajaCola();
      openStream();

      cajaCola.addEventListener("click", async (ev) => {
        const btn = ev.target.closest("button[data-action]");
        if (!btn) return;
        const id = Number(btn.dataset.id);
        const action = btn.dataset.action;
        const feedback = document.getElementById("caja-feedback");

        if (action === "tomar") {
          const r = await fetch(`/caja/pedidos/${id}/tomar`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ terminal_lock_id: terminalLockId }),
          });
          if (r.ok) startHeartbeat(id);
          else if (feedback) feedback.textContent = await r.text();
          refreshCajaCola();
        } else if (action === "liberar") {
          const r = await fetch(`/caja/pedidos/${id}/liberar`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ terminal_lock_id: terminalLockId }),
          });
          if (r.ok) stopHeartbeat();
          else if (feedback) feedback.textContent = await r.text();
          refreshCajaCola();
        } else if (action === "retomar") {
          const r = await fetch(`/caja/pedidos/${id}/liberar-y-retomar`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ terminal_lock_id: terminalLockId }),
          });
          if (r.ok) startHeartbeat(id);
          else if (feedback) feedback.textContent = await r.text();
          refreshCajaCola();
        } else if (action === "cobrar") {
          const total = Number(btn.dataset.total || 0);
          const key =
            window.crypto && typeof window.crypto.randomUUID === "function"
              ? window.crypto.randomUUID()
              : "cobro-" + Date.now();
          const r = await fetch(`/caja/pedidos/${id}/cobrar`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              idempotency_key: key,
              terminal_lock_id: terminalLockId,
              pagos: [{ medio: "EFECTIVO", monto_centavos: total }],
            }),
          });
          if (r.ok) {
            stopHeartbeat();
            if (feedback) feedback.textContent = `Pedido #${id} cobrado.`;
          } else if (feedback) {
            feedback.textContent = await r.text();
          }
          refreshCajaCola();
        }
      });
    }

    const posForm = document.getElementById("pos-nuevo-pedido-form");
    if (posForm) {
      posForm.addEventListener("submit", async (ev) => {
        ev.preventDefault();
        const submitBtn = posForm.querySelector('button[type="submit"]');
        if (submitBtn && submitBtn.disabled) return;
        if (submitBtn) submitBtn.disabled = true;

        try {
          const cartApi =
            window.ErpBusquedaHid && typeof window.ErpBusquedaHid.getActiveCart === "function"
              ? window.ErpBusquedaHid.getActiveCart()
              : null;
          const cartItems = cartApi ? cartApi.getItems() : [];
          let itemsPayload;
          if (cartItems.length > 0) {
            itemsPayload = cartItems.map((it) => ({
              producto_id: it.producto_id,
              cantidad_mili: it.cantidad_mili,
              descuento_bp: it.descuento_bp || 0,
            }));
          } else {
            const fd = new FormData(posForm);
            const producto_id = Number(fd.get("producto_id"));
            const cantidad_mili = Number(fd.get("cantidad_mili"));
            const descuento_bp = Number(fd.get("descuento_bp") || 0);
            itemsPayload = [{ producto_id, cantidad_mili, descuento_bp }];
          }
          const r = await fetch("/pos/pedidos", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ items: itemsPayload }),
          });
          const fb = document.getElementById("pos-feedback");
          if (r.ok && cartApi) {
            cartApi.clear();
          }
          if (fb) fb.textContent = r.ok ? "Pedido POS enviado a Caja." : await r.text();
        } finally {
          if (submitBtn) submitBtn.disabled = false;
        }
      });
    }
  });
})();
