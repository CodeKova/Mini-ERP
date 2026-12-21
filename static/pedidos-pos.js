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
            ? `<button type="button" class="btn btn-secondary" data-action="tomar" data-id="${p.id}">Tomar</button> ` +
              `<button type="button" class="btn btn-primary" data-action="tomar-editar" data-id="${p.id}">Tomar y editar</button> ` +
              `<button type="button" class="btn btn-ghost" data-action="papelera" data-id="${p.id}">Enviar a papelera</button>`
            : esMio
              ? `<button type="button" class="btn btn-ghost" data-action="liberar" data-id="${p.id}">Liberar</button> ` +
                `<button type="button" class="btn btn-secondary" data-action="editar" data-id="${p.id}">Editar en POS</button> ` +
                `<button type="button" class="btn btn-primary" data-action="cobrar" data-id="${p.id}" data-total="${p.total_centavos}">Cobrar Efectivo</button> ` +
                `<button type="button" class="btn btn-ghost" data-action="papelera" data-id="${p.id}">Enviar a papelera</button>`
              : `<button type="button" class="btn btn-secondary" data-action="retomar" data-id="${p.id}">Liberar y retomar</button> ` +
                `<button type="button" class="btn btn-ghost" data-action="papelera" data-id="${p.id}">Enviar a papelera</button>`);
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
        } else if (action === "tomar-editar") {
          const r = await fetch(`/caja/pedidos/${id}/tomar`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ terminal_lock_id: terminalLockId }),
          });
          if (r.ok) {
            window.location.href = `/pos/panel?pedido_id=${id}`;
            return;
          }
          if (feedback) feedback.textContent = await r.text();
          refreshCajaCola();
        } else if (action === "editar") {
          window.location.href = `/pos/panel?pedido_id=${id}`;
          return;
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
        } else if (action === "papelera") {
          const motivoRaw = window.prompt(
            `Motivo para enviar el Pedido #${id} a la papelera (3 a 240 caracteres):`,
            ""
          );
          if (motivoRaw === null) return;
          const motivo = motivoRaw.trim();
          if (motivo.length < 3 || motivo.length > 240) {
            if (feedback) {
              feedback.textContent = "El motivo de envío a papelera debe tener entre 3 y 240 caracteres.";
            }
            return;
          }
          const r = await fetch(`/caja/pedidos/${id}/papelera`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              motivo,
              terminal_lock_id: terminalLockId,
            }),
          });
          if (r.ok) {
            if (activePedidoId === id) {
              stopHeartbeat();
              activePedidoId = null;
            }
            if (feedback) {
              feedback.textContent = `Pedido #${id} enviado a la papelera para revisión de ADMIN.`;
            }
          } else if (feedback) {
            feedback.textContent = await r.text();
          }
          refreshCajaCola();
        }
      });
    }

    const posForm = document.getElementById("pos-nuevo-pedido-form");
    if (posForm) {
      const fb = document.getElementById("pos-feedback");
      const errAlert = document.getElementById("pos-error-alert");
      const postCobroCard = document.getElementById("pos-post-cobro-card");
      const postCobroResumen = document.getElementById("pos-post-cobro-resumen");
      const editBanner = document.getElementById("pos-editando-pedido-banner");
      const editLabel = document.getElementById("pos-editando-pedido-label");
      const guardarPedidoBtn = document.getElementById("pos-guardar-pedido-btn");
      const liberarPedidoBtn = document.getElementById("pos-liberar-pedido-btn");

      let editingPedidoId = null;
      let savedPedidoSnapshot = "";

      function exitEditMode(clearCart) {
        stopHeartbeat();
        editingPedidoId = null;
        activePedidoId = null;
        savedPedidoSnapshot = "";
        if (editBanner) editBanner.hidden = true;
        if (clearCart) {
          const cartApi =
            window.ErpBusquedaHid && typeof window.ErpBusquedaHid.getActiveCart === "function"
              ? window.ErpBusquedaHid.getActiveCart()
              : null;
          if (cartApi) cartApi.clear();
          window.dispatchEvent(new CustomEvent("erp:pos-cart-updated"));
        }
        if (window.history && typeof window.history.replaceState === "function") {
          const url = new URL(window.location.href);
          if (url.searchParams.has("pedido_id")) {
            url.searchParams.delete("pedido_id");
            window.history.replaceState({}, "", url.pathname + (url.search ? url.search : ""));
          }
        }
      }

      async function saveEditingPedidoItems() {
        if (!editingPedidoId) return { ok: false, error: "Sin pedido en edición." };
        const hidApi = window.ErpBusquedaHid;
        const cartApi =
          hidApi && typeof hidApi.getActiveCart === "function"
            ? hidApi.getActiveCart()
            : null;
        const cartItems = cartApi ? cartApi.getItems() : [];
        if (cartItems.length === 0) {
          showPosError("El pedido debe incluir al menos un ítem.");
          return { ok: false, error: "Pedido vacío." };
        }
        const itemsPayload = cartItems.map((it) => ({
          producto_id: it.producto_id,
          cantidad_mili: it.cantidad_mili,
          descuento_bp: it.descuento_bp || 0,
        }));
        const resp = await fetch(`/caja/pedidos/${editingPedidoId}/items`, {
          method: "PUT",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            terminal_lock_id: terminalLockId,
            items: itemsPayload,
          }),
        });
        if (!resp.ok) {
          const msg = await resp.text();
          showPosError(msg || "No se pudieron guardar los cambios del pedido.");
          return { ok: false, error: msg };
        }
        const detalle = await resp.json();
        const hidratado = hidApi.hidratarItemsDesdePedido(detalle);
        if (cartApi) {
          cartApi.hydrate(hidratado);
          window.dispatchEvent(new CustomEvent("erp:pos-cart-updated"));
        }
        savedPedidoSnapshot = hidratado.snapshot;
        showPosOk(`Cambios guardados en Pedido POS #${editingPedidoId}.`);
        return { ok: true, detalle };
      }

      async function initEditPedidoFromQuery() {
        const params = new URLSearchParams(window.location.search || "");
        const rawId = params.get("pedido_id");
        if (!rawId) return;
        const pedidoId = Number.parseInt(rawId, 10);
        if (!Number.isInteger(pedidoId) || pedidoId <= 0) {
          showPosError("Identificador de Pedido POS inválido.");
          return;
        }
        try {
          const resp = await fetch(`/caja/pedidos/${pedidoId}`);
          if (!resp.ok) {
            showPosError(await resp.text() || "No se pudo cargar el Pedido POS para editar.");
            return;
          }
          const detalle = await resp.json();
          const ped = detalle && detalle.pedido;
          if (!ped || ped.en_papelera || ped.estado !== "EN_PROCESO") {
            showPosError("El Pedido POS no está en proceso o fue enviado a papelera.");
            return;
          }
          if (ped.terminal_lock_id !== terminalLockId) {
            showPosError("El Pedido POS está tomado por otra terminal y no puede editarse desde aquí.");
            return;
          }
          const hidApi = window.ErpBusquedaHid;
          const cartApi =
            hidApi && typeof hidApi.getActiveCart === "function"
              ? hidApi.getActiveCart()
              : null;
          const hidratado = hidApi.hidratarItemsDesdePedido(detalle);
          if (cartApi) {
            cartApi.hydrate(hidratado);
            window.dispatchEvent(new CustomEvent("erp:pos-cart-updated"));
          }
          editingPedidoId = pedidoId;
          savedPedidoSnapshot = hidratado.snapshot;
          startHeartbeat(pedidoId);
          if (editLabel) editLabel.textContent = `Editando Pedido POS #${pedidoId}`;
          if (editBanner) editBanner.hidden = false;
          showPosOk(`Editando Pedido POS #${pedidoId}.`);
        } catch (_) {
          showPosError("Error de conexión al cargar el Pedido POS.");
        }
      }

      if (guardarPedidoBtn) {
        guardarPedidoBtn.addEventListener("click", async () => {
          if (guardarPedidoBtn.disabled || !editingPedidoId) return;
          guardarPedidoBtn.disabled = true;
          try {
            await saveEditingPedidoItems();
          } finally {
            guardarPedidoBtn.disabled = false;
          }
        });
      }

      if (liberarPedidoBtn) {
        liberarPedidoBtn.addEventListener("click", async () => {
          if (liberarPedidoBtn.disabled || !editingPedidoId) return;
          liberarPedidoBtn.disabled = true;
          const idToRelease = editingPedidoId;
          try {
            const resp = await fetch(`/caja/pedidos/${idToRelease}/liberar`, {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify({ terminal_lock_id: terminalLockId }),
            });
            if (!resp.ok) {
              showPosError(await resp.text() || "No se pudo liberar el Pedido POS.");
              return;
            }
            exitEditMode(true);
            showPosOk(`Pedido POS #${idToRelease} liberado a la cola pendiente.`);
          } finally {
            liberarPedidoBtn.disabled = false;
          }
        });
      }

      initEditPedidoFromQuery();

      function showPosError(msg) {
        if (errAlert) {
          errAlert.textContent = msg;
          errAlert.hidden = false;
        } else if (fb) {
          fb.textContent = msg;
        }
      }

      function showPosOk(msg) {
        if (errAlert) {
          errAlert.hidden = true;
          errAlert.textContent = "";
        }
        if (fb) fb.textContent = msg;
      }

      function readSelectedRadio() {
        const checked = document.querySelector('input[name="pos_medio_pago"]:checked');
        if (!checked) {
          return {
            id: 0,
            codigo: "EFECTIVO",
            tipo_base: "EFECTIVO",
            recargo_bp: 0,
            costo_fijo_centavos: 0,
            cuotas: null,
            requiere_cliente: false,
            requiere_cuenta: false,
          };
        }
        return {
          id: Number.parseInt(checked.value, 10) || 0,
          codigo: checked.dataset.codigo || "EFECTIVO",
          tipo_base: checked.dataset.tipoBase || "EFECTIVO",
          recargo_bp: Number.parseInt(checked.dataset.recargoBp || "0", 10) || 0,
          costo_fijo_centavos:
            Number.parseInt(checked.dataset.costoFijoCentavos || "0", 10) || 0,
          cuotas: checked.dataset.cuotas
            ? Number.parseInt(checked.dataset.cuotas, 10)
            : null,
          requiere_cliente: checked.dataset.requiereCliente === "1",
          requiere_cuenta: checked.dataset.requiereCuenta === "1",
        };
      }

      const combinarBtn = document.getElementById("pos-combinar-pago-btn");
      const combinadosBox = document.getElementById("pos-pagos-combinados");
      if (combinarBtn && combinadosBox) {
        combinarBtn.addEventListener("click", () => {
          if (!combinadosBox.hidden) {
            combinadosBox.hidden = true;
            combinadosBox.innerHTML = "";
            combinarBtn.textContent = "+ Combinar otro medio de pago";
            return;
          }
          const radios = Array.from(
            document.querySelectorAll('input[name="pos_medio_pago"]')
          );
          const optionsHtml = radios
            .map((r) => {
              const nameEl = r.closest("label")?.querySelector(".pos-medio-nombre");
              const label = nameEl ? nameEl.textContent : r.dataset.codigo || "Medio";
              return `<option value="${r.value}" data-tipo-base="${r.dataset.tipoBase || "EFECTIVO"}" data-cuotas="${r.dataset.cuotas || ""}">${label}</option>`;
            })
            .join("");
          combinadosBox.innerHTML = `
            <div class="pos-combinado-row">
              <div class="field">
                <label for="pos-segundo-medio">Segundo medio</label>
                <select id="pos-segundo-medio">${optionsHtml}</select>
              </div>
              <div class="field">
                <label for="pos-segundo-monto">Monto ($)</label>
                <input id="pos-segundo-monto" class="num" type="text" inputmode="decimal" placeholder="0,00">
              </div>
            </div>
          `;
          combinadosBox.hidden = false;
          combinarBtn.textContent = "Quitar segundo medio";
        });
      }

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
          if (cartItems.length === 0) {
            showPosError("Agregá al menos un producto al carrito antes de enviar a cola.");
            return;
          }
          const itemsPayload = cartItems.map((it) => ({
            producto_id: it.producto_id,
            cantidad_mili: it.cantidad_mili,
            descuento_bp: it.descuento_bp || 0,
          }));
          const r = await fetch("/pos/pedidos", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ items: itemsPayload }),
          });
          if (r.ok) {
            if (cartApi) cartApi.clear();
            window.dispatchEvent(new CustomEvent("erp:pos-cart-updated"));
            showPosOk("Pedido POS enviado a Caja.");
          } else {
            showPosError(await r.text());
          }
        } finally {
          if (submitBtn) submitBtn.disabled = false;
        }
      });

      const cobrarDirectoBtn = document.getElementById("pos-cobrar-directo-btn");
      if (cobrarDirectoBtn) {
        cobrarDirectoBtn.addEventListener("click", async () => {
          if (cobrarDirectoBtn.disabled) return;
          const panel = document.querySelector(".panel[data-turno-estado]");
          if (!panel || panel.dataset.turnoEstado !== "ABIERTO") {
            showPosError("Necesitás abrir un Turno de Caja (F8) para cobrar directo.");
            return;
          }

          const hidApi = window.ErpBusquedaHid;
          const cartApi =
            hidApi && typeof hidApi.getActiveCart === "function"
              ? hidApi.getActiveCart()
              : null;
          const cartItems = cartApi ? cartApi.getItems() : [];
          if (cartItems.length === 0) {
            showPosError("Agregá al menos un producto antes de cobrar.");
            return;
          }

          const medio = readSelectedRadio();
          const descuentoBp = cartApi ? cartApi.getDiscountBp() : 0;
          const totales = hidApi.calcularTotalesCarrito(cartItems, descuentoBp, medio);
          if (totales.total_a_cobrar_centavos <= 0 || totales.subtotal_neto_centavos <= 0) {
            showPosError("El total de la venta debe ser mayor a cero.");
            return;
          }

          const clienteSelect = document.getElementById("pos-cliente-id");
          const clienteIdVal = clienteSelect && clienteSelect.value
            ? Number.parseInt(clienteSelect.value, 10)
            : null;
          if (medio.requiere_cliente && !clienteIdVal) {
            showPosError("Seleccioná un cliente para cobrar en Cuenta Corriente.");
            return;
          }
          const clienteNombre =
            clienteIdVal && clienteSelect && clienteSelect.selectedIndex >= 0
              ? clienteSelect.options[clienteSelect.selectedIndex].textContent
              : "";
          const checkedRadio = document.querySelector('input[name="pos_medio_pago"]:checked');
          const medioLabelEl = checkedRadio
            ? checkedRadio.closest("label")?.querySelector(".pos-medio-nombre")
            : null;
          const medioNombre = medioLabelEl ? medioLabelEl.textContent : medio.codigo;
          const itemsSnapshot = cartItems.map((it) => ({ ...it }));

          const pagos = [];
          const segundoSelect = document.getElementById("pos-segundo-medio");
          const segundoMontoInput = document.getElementById("pos-segundo-monto");
          let montoPrincipalBase = totales.subtotal_neto_centavos;

          if (
            combinadosBox &&
            !combinadosBox.hidden &&
            segundoSelect &&
            segundoMontoInput
          ) {
            const montoSeg = hidApi.parsePesosToCentavos(segundoMontoInput.value) || 0;
            if (montoSeg > 0) {
              if (montoSeg >= totales.subtotal_neto_centavos) {
                showPosError("El segundo medio debe ser menor al total neto.");
                return;
              }
              montoPrincipalBase = totales.subtotal_neto_centavos - montoSeg;
              const segOpt = segundoSelect.options[segundoSelect.selectedIndex];
              const segId = Number.parseInt(segundoSelect.value, 10) || 0;
              pagos.push({
                medio: segOpt ? segOpt.dataset.tipoBase || "EFECTIVO" : "EFECTIVO",
                medio_pago_id: segId > 0 ? segId : null,
                monto_centavos: montoSeg,
                cuotas: segOpt && segOpt.dataset.cuotas
                  ? Number.parseInt(segOpt.dataset.cuotas, 10)
                  : null,
              });
            }
          }

          pagos.unshift({
            medio: medio.tipo_base,
            medio_pago_id: medio.id > 0 ? medio.id : null,
            monto_centavos: montoPrincipalBase,
            cuotas: medio.cuotas,
          });

          const idempotencyKey =
            window.crypto && typeof window.crypto.randomUUID === "function"
              ? window.crypto.randomUUID()
              : "pos-venta-" + Date.now();

          cobrarDirectoBtn.disabled = true;
          try {
            let endpoint = "/caja/ventas";
            let payload;
            if (editingPedidoId) {
              if (hidApi.pedidoItemsCambiaron(savedPedidoSnapshot, cartItems)) {
                const saveRes = await saveEditingPedidoItems();
                if (!saveRes.ok) return;
              }
              endpoint = `/caja/pedidos/${editingPedidoId}/cobrar`;
              payload = {
                idempotency_key: idempotencyKey,
                terminal_lock_id: terminalLockId,
                cliente_id: clienteIdVal,
                descuento_total_bp: descuentoBp,
                pagos,
              };
            } else {
              payload = {
                idempotency_key: idempotencyKey,
                cliente_id: clienteIdVal,
                descuento_total_bp: descuentoBp,
                items: cartItems.map((it) => ({
                  producto_id: it.producto_id,
                  cantidad_mili: it.cantidad_mili,
                  descuento_bp: it.descuento_bp || 0,
                })),
                pagos,
              };
            }
            const resp = await fetch(endpoint, {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify(payload),
            });

            if (!resp.ok) {
              const errMsg = await resp.text();
              showPosError(errMsg || "No se pudo confirmar el cobro.");
              return;
            }

            const venta = await resp.json();
            const pagaConInput = document.getElementById("pos-paga-con");
            const pagaCent = pagaConInput
              ? hidApi.parsePesosToCentavos(pagaConInput.value) || 0
              : 0;
            const vueltoCent =
              medio.tipo_base === "EFECTIVO"
                ? hidApi.calcularVueltoCentavos(pagaCent, venta.total_centavos)
                : 0;

            if (editingPedidoId) {
              exitEditMode(true);
            } else if (cartApi) {
              cartApi.clear();
            }
            const descInput = document.getElementById("pos-descuento-pct");
            if (descInput) descInput.value = "0";
            if (pagaConInput) pagaConInput.value = "";
            if (combinadosBox) {
              combinadosBox.hidden = true;
              combinadosBox.innerHTML = "";
            }
            if (combinarBtn) combinarBtn.textContent = "+ Combinar otro medio de pago";
            window.dispatchEvent(new CustomEvent("erp:pos-cart-updated"));

            const totalTxt = hidApi.formatCentavosArs(venta.total_centavos);
            const vueltoTxt = hidApi.formatCentavosArs(vueltoCent);
            if (postCobroCard && postCobroResumen) {
              const partes = [`Venta #${venta.venta_id} confirmada por ${totalTxt} (${medioNombre}).`];
              if (clienteNombre) partes.push(`Cliente: ${clienteNombre}.`);
              if (vueltoCent > 0) partes.push(`Vuelto: ${vueltoTxt}.`);
              postCobroResumen.textContent = partes.join(" ");
              postCobroCard.hidden = false;
            }
            const docDetalle = document.getElementById("dlg-doc-detalle");
            if (docDetalle && typeof hidApi.formatDocInternoVentaHtml === "function") {
              docDetalle.innerHTML = hidApi.formatDocInternoVentaHtml({
                venta_id: venta.venta_id,
                total_centavos: venta.total_centavos,
                medio_nombre: medioNombre,
                vuelto_centavos: vueltoCent,
                cliente_nombre: clienteNombre,
                items: itemsSnapshot,
              });
            }
            showPosOk(`Cobro confirmado: Venta #${venta.venta_id} (${totalTxt}).`);
            const searchInput = document.getElementById("erp-busqueda-input");
            if (searchInput) searchInput.focus();
          } catch (_) {
            showPosError("Error de conexión al confirmar cobro.");
          } finally {
            cobrarDirectoBtn.disabled = false;
          }
        });
      }

      const nuevoClienteForm = document.getElementById("pos-nuevo-cliente-form");
      if (nuevoClienteForm) {
        const cliNombre = document.getElementById("pos-cli-nombre");
        const cliDoc = document.getElementById("pos-cli-documento");
        const cliTel = document.getElementById("pos-cli-telefono");
        const cliLimite = document.getElementById("pos-cli-limite-pesos");
        const cliFeedback = document.getElementById("pos-nuevo-cliente-feedback");
        const cliSubmit = document.getElementById("pos-nuevo-cliente-submit");
        const cliModal = document.getElementById("modal-pos-nuevo-cliente");
        const clienteSelect = document.getElementById("pos-cliente-id");

        function resetCliErrors() {
          if (cliFeedback) {
            cliFeedback.hidden = true;
            cliFeedback.textContent = "";
          }
          [cliNombre, cliDoc, cliLimite].forEach((el) => {
            if (el) el.setAttribute("aria-invalid", "false");
          });
        }

        function showCliError(msg, targetInput) {
          if (cliFeedback) {
            cliFeedback.textContent = msg;
            cliFeedback.hidden = false;
          }
          if (targetInput) {
            targetInput.setAttribute("aria-invalid", "true");
            targetInput.focus();
          }
        }

        nuevoClienteForm.addEventListener("submit", async (ev) => {
          ev.preventDefault();
          resetCliErrors();

          const hidApi = window.ErpBusquedaHid;
          const built = hidApi.buildNuevoClientePayload({
            nombre: cliNombre ? cliNombre.value : "",
            documento: cliDoc ? cliDoc.value : "",
            telefono: cliTel ? cliTel.value : "",
            limitePesos: cliLimite ? cliLimite.value : "0",
          });
          if (!built.ok) {
            const target = built.field === "limite" ? cliLimite : cliNombre;
            showCliError(built.error, target);
            return;
          }

          if (cliSubmit) cliSubmit.disabled = true;
          try {
            const resp = await fetch("/caja/clientes", {
              method: "POST",
              headers: {
                "Content-Type": "application/json",
                Accept: "application/json",
              },
              body: JSON.stringify(built.payload),
            });
            if (!resp.ok) {
              const errMsg = (await resp.text()).trim();
              const target = resp.status === 409 ? cliDoc : cliNombre;
              showCliError(errMsg || "No se pudo registrar el cliente.", target);
              return;
            }
            const cli = await resp.json();
            if (clienteSelect) {
              const opt = document.createElement("option");
              opt.value = String(cli.id);
              opt.textContent = hidApi.formatClienteOptionLabel(cli);
              clienteSelect.appendChild(opt);
              clienteSelect.value = String(cli.id);
            }
            nuevoClienteForm.reset();
            resetCliErrors();
            if (cliModal && typeof cliModal.close === "function") {
              cliModal.close();
            }
            showPosOk(`Cliente "${cli.nombre}" registrado y seleccionado.`);
            if (clienteSelect) clienteSelect.focus();
          } catch (_) {
            showCliError("Error de conexión al registrar cliente.", cliNombre);
          } finally {
            if (cliSubmit) cliSubmit.disabled = false;
          }
        });
      }

      document.addEventListener("click", (ev) => {
        const chip = ev.target.closest(".cash-chip");
        if (!chip) return;
        const pagaConInput = document.getElementById("pos-paga-con");
        if (!pagaConInput) return;

        let formatted = null;
        if (chip.dataset.cashExact === "1") {
          const totEl = document.getElementById("pos-total-cobrar");
          const hidApi = window.ErpBusquedaHid;
          const cent =
            totEl && hidApi && typeof hidApi.parsePesosToCentavos === "function"
              ? hidApi.parsePesosToCentavos(totEl.textContent)
              : null;
          if (cent === null || cent < 0) return;
          const abs = Math.trunc(cent);
          const pesos = Math.trunc(abs / 100);
          const dec = String(abs % 100).padStart(2, "0");
          formatted = `${pesos},${dec}`;
        } else if (chip.dataset.cashAmt !== undefined) {
          const rawAmt = String(chip.dataset.cashAmt).trim();
          if (!/^\d+$/.test(rawAmt)) return;
          const pesos = Number.parseInt(rawAmt, 10);
          if (!Number.isSafeInteger(pesos) || pesos < 0) return;
          formatted = `${pesos},00`;
        }

        if (formatted === null) return;
        pagaConInput.value = formatted;
        pagaConInput.dispatchEvent(new Event("input", { bubbles: true }));
        pagaConInput.focus();
      });

      function updateCarritoCountBadge() {
        const badge = document.getElementById("pos-carrito-count");
        if (!badge) return;
        const cartApi =
          window.ErpBusquedaHid && typeof window.ErpBusquedaHid.getActiveCart === "function"
            ? window.ErpBusquedaHid.getActiveCart()
            : null;
        let count = 0;
        if (cartApi && typeof cartApi.getItems === "function") {
          const items = cartApi.getItems();
          count = Array.isArray(items) ? items.length : 0;
        } else {
          const tbody = document.getElementById("pos-carrito-tbody");
          if (tbody) {
            count = tbody.querySelectorAll("tr:not(.empty-row)").length;
          }
        }
        badge.textContent = count === 1 ? "1 ítem" : `${count} ítems`;
      }

      updateCarritoCountBadge();
      window.addEventListener("erp:pos-cart-updated", updateCarritoCountBadge);
      const cartTbodyForBadge = document.getElementById("pos-carrito-tbody");
      if (cartTbodyForBadge && typeof MutationObserver === "function") {
        const badgeObserver = new MutationObserver(updateCarritoCountBadge);
        badgeObserver.observe(cartTbodyForBadge, { childList: true });
      }
    }
  });
})();
