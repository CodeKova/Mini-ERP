((root, factory) => {
  const api = factory();
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  } else {
    root.ErpBusquedaHid = api;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, () => {
  "use strict";

  const DEFAULT_MAX_INTERVAL_MS = 65;
  const DEFAULT_MIN_LENGTH = 4;
  const STORAGE_KEY = "erp_hid_max_interval_ms";
  const BALANZA_MODO_STORAGE_KEY = "erp_balanza_modo";
  const CART_STORAGE_KEY = "erp_pos_cart_v1";

  function resolveBalanzaModo(configModo, storage) {
    if (storage && typeof storage.getItem === "function") {
      try {
        const raw = storage.getItem(BALANZA_MODO_STORAGE_KEY);
        if (raw && String(raw).trim().toLowerCase() === "importe") {
          return "importe";
        }
        if (raw && String(raw).trim().toLowerCase() === "gramos") {
          return "gramos";
        }
      } catch (_) {
        // Ignorar errores de acceso a storage
      }
    }
    if (configModo && String(configModo).trim().toLowerCase() === "importe") {
      return "importe";
    }
    return "gramos";
  }

  function validarDigitoVerificadorEan13(code) {
    if (typeof code !== "string" || !/^\d{13}$/.test(code)) {
      return false;
    }
    let suma = 0;
    for (let i = 0; i < 12; i += 1) {
      const d = code.charCodeAt(i) - 48;
      suma += i % 2 === 0 ? d : d * 3;
    }
    const esperado = (10 - (suma % 10)) % 10;
    return code.charCodeAt(12) - 48 === esperado;
  }

  function parseEan13Balanza(code, options = {}) {
    const trimmed = String(code || "").trim();
    if (!/^\d{13}$/.test(trimmed) || !trimmed.startsWith("2")) {
      return null;
    }
    if (!validarDigitoVerificadorEan13(trimmed)) {
      return {
        valid: false,
        error: "Dígito verificador EAN-13 de balanza inválido.",
      };
    }
    const prefijo = trimmed.slice(0, 2);
    const plu = trimmed.slice(2, 6);
    const valor = Number.parseInt(trimmed.slice(6, 12), 10);
    if (!Number.isInteger(valor) || valor <= 0) {
      return {
        valid: false,
        error: "El peso o importe del código de balanza debe ser mayor a cero.",
      };
    }
    const modoDefault =
      options && String(options.modoDefault || "").toLowerCase() === "importe"
        ? "importe"
        : "gramos";
    const modo = prefijo === "21" ? "importe" : modoDefault;
    return {
      valid: true,
      prefijo,
      plu,
      valor,
      modo,
    };
  }

  function calcularCantidadMiliBalanza(parsed, precioVentaCentavos) {
    if (!parsed || !parsed.valid) return null;
    const valor = Math.trunc(Number(parsed.valor || 0));
    if (!Number.isInteger(valor) || valor <= 0) return null;
    if (parsed.modo === "gramos") {
      return valor;
    }
    const precio = Math.trunc(Number(precioVentaCentavos || 0));
    if (!Number.isInteger(precio) || precio <= 0) return null;
    // MidpointAwayFromZero entero puro sin punto flotante (INV-MONEY-01/02)
    const cantidad = Math.trunc((valor * 1000 + Math.trunc(precio / 2)) / precio);
    return cantidad > 0 ? cantidad : null;
  }

  function resolveMaxIntervalMs(configMs, storage) {
    if (storage && typeof storage.getItem === "function") {
      try {
        const raw = storage.getItem(STORAGE_KEY);
        if (raw !== null && raw !== "") {
          const parsed = Number(raw);
          if (Number.isInteger(parsed) && parsed > 0) {
            return parsed;
          }
        }
      } catch (_) {
        // Ignorar errores de acceso a storage
      }
    }
    const cfg = Number(configMs);
    if (Number.isInteger(cfg) && cfg > 0) {
      return cfg;
    }
    return DEFAULT_MAX_INTERVAL_MS;
  }

  function parseDecimalToScaledInt(raw, decimals) {
    if (raw === null || raw === undefined) return null;
    let s = String(raw).trim();
    if (!s) return null;
    s = s.replace(/\s+/g, "").replace(/\$/g, "");
    if (!s) return null;
    let negative = false;
    if (s.startsWith("-")) {
      negative = true;
      s = s.slice(1);
    } else if (s.startsWith("+")) {
      s = s.slice(1);
    }
    if (!/^[0-9.,]+$/.test(s)) return null;

    const lastComma = s.lastIndexOf(",");
    const lastDot = s.lastIndexOf(".");
    let intPart = s;
    let fracPart = "";
    const sepIdx = Math.max(lastComma, lastDot);
    if (sepIdx >= 0) {
      const after = s.slice(sepIdx + 1);
      const before = s.slice(0, sepIdx);
      const hasOnlySep = (lastComma === -1 || lastDot === -1) && after.length <= decimals;
      const hasBothSep = lastComma >= 0 && lastDot >= 0;
      if (hasBothSep || hasOnlySep || after.length !== 3) {
        intPart = before.replace(/[.,]/g, "");
        fracPart = after.replace(/[.,]/g, "");
      } else {
        intPart = s.replace(/[.,]/g, "");
      }
    } else {
      intPart = s.replace(/[.,]/g, "");
    }

    if (!intPart && !fracPart) return null;
    const intVal = intPart ? Number.parseInt(intPart, 10) : 0;
    if (!Number.isFinite(intVal)) return null;
    const paddedFrac = (fracPart + "0".repeat(decimals)).slice(0, decimals);
    const fracVal = decimals > 0 ? Number.parseInt(paddedFrac || "0", 10) : 0;
    const scale = Math.pow(10, decimals);
    const total = intVal * scale + fracVal;
    return negative ? -total : total;
  }

  function parsePesosToCentavos(raw) {
    return parseDecimalToScaledInt(raw, 2);
  }

  function parsePorcentajeToBp(raw) {
    return parseDecimalToScaledInt(raw, 2);
  }

  function formatCentavosArs(centavos) {
    if (
      typeof window !== "undefined" &&
      window.ErpUi &&
      typeof window.ErpUi.formatCentavosArs === "function"
    ) {
      return window.ErpUi.formatCentavosArs(centavos);
    }
    const n = Math.trunc(Number(centavos || 0));
    const sign = n < 0 ? "-" : "";
    const abs = Math.abs(n);
    const pesos = Math.trunc(abs / 100);
    const dec = String(abs % 100).padStart(2, "0");
    const pesosFmt = String(pesos).replace(/\B(?=(\d{3})+(?!\d))/g, ".");
    return `${sign}$ ${pesosFmt},${dec}`;
  }

  function calcularSubtotalItemCentavos(item) {
    const precio = Math.trunc(Number(item.precio_venta_centavos || 0));
    const qty = Math.trunc(Number(item.cantidad_mili || 0));
    if (precio <= 0 || qty <= 0) return 0;
    const bruto = Math.round((precio * qty) / 1000);
    const descBp = Math.trunc(Number(item.descuento_bp || 0));
    if (descBp <= 0) return bruto;
    const desc = Math.round((bruto * descBp) / 10000);
    return Math.max(0, bruto - desc);
  }

  function calcularTotalesCarrito(items, descuentoGlobalBp, medioPago) {
    let subtotalBruto = 0;
    for (const it of items) {
      subtotalBruto += calcularSubtotalItemCentavos(it);
    }
    const descBp = Math.max(0, Math.min(10000, Math.trunc(Number(descuentoGlobalBp || 0))));
    const descuentoCentavos = Math.round((subtotalBruto * descBp) / 10000);
    const subtotalNeto = Math.max(0, subtotalBruto - descuentoCentavos);

    let recargoCentavos = 0;
    if (subtotalNeto > 0 && medioPago) {
      const recBp = Math.trunc(Number(medioPago.recargo_bp || 0));
      const fijo = Math.trunc(Number(medioPago.costo_fijo_centavos || 0));
      recargoCentavos = Math.round((subtotalNeto * recBp) / 10000) + fijo;
    }
    const totalACobrar = Math.max(0, subtotalNeto + recargoCentavos);

    return {
      subtotal_bruto_centavos: subtotalBruto,
      descuento_centavos: descuentoCentavos,
      subtotal_neto_centavos: subtotalNeto,
      recargo_centavos: recargoCentavos,
      total_a_cobrar_centavos: totalACobrar,
    };
  }

  function calcularVueltoCentavos(pagaConCentavos, totalACobrarCentavos) {
    const paga = Math.trunc(Number(pagaConCentavos || 0));
    const total = Math.trunc(Number(totalACobrarCentavos || 0));
    if (paga <= 0 || total <= 0) return 0;
    return Math.max(0, paga - total);
  }

  function escapeHtml(text) {
    return String(text || "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function buildNuevoClientePayload(input) {
    const nombre = String((input && input.nombre) || "").trim();
    if (!nombre) {
      return {
        ok: false,
        field: "nombre",
        error: "El nombre del cliente es obligatorio.",
      };
    }
    const documentoRaw = String((input && input.documento) || "").trim();
    const telefonoRaw = String((input && input.telefono) || "").trim();
    const limiteRaw = String((input && input.limitePesos) || "").trim();
    let limiteCentavos = 0;
    if (limiteRaw !== "") {
      const parsed = parsePesosToCentavos(limiteRaw);
      if (parsed === null || parsed < 0) {
        return {
          ok: false,
          field: "limite",
          error: "El límite de crédito debe ser un monto válido mayor o igual a cero.",
        };
      }
      limiteCentavos = parsed;
    }
    return {
      ok: true,
      payload: {
        nombre,
        documento: documentoRaw || null,
        telefono: telefonoRaw || null,
        limite_credito_centavos: limiteCentavos,
      },
    };
  }

  function formatClienteOptionLabel(cliente) {
    const nombre = String((cliente && cliente.nombre) || "").trim();
    const doc = String((cliente && cliente.documento) || "").trim();
    return doc ? `${nombre} (${doc})` : nombre;
  }

  function serializarItemsPedidoPayload(cartItems) {
    const list = Array.isArray(cartItems) ? cartItems : [];
    return list
      .map((it) => ({
        producto_id: Math.trunc(Number(it.producto_id || 0)),
        cantidad_mili: Math.trunc(Number(it.cantidad_mili || 0)),
        descuento_bp: Math.trunc(Number(it.descuento_bp || 0)),
      }))
      .filter((it) => it.producto_id > 0 && it.cantidad_mili > 0)
      .sort((a, b) => a.producto_id - b.producto_id);
  }

  function hidratarItemsDesdePedido(detalle) {
    const rawItems =
      detalle && Array.isArray(detalle.items) ? detalle.items : [];
    const items = [];
    for (const it of rawItems) {
      const id = Math.trunc(Number(it.producto_id || 0));
      const qty = Math.trunc(Number(it.cantidad_mili || 0));
      const precio = Math.trunc(Number(it.precio_unitario_centavos || 0));
      if (id <= 0 || qty <= 0 || precio <= 0) continue;
      const permiteFraccion =
        typeof it.permite_fraccion === "boolean"
          ? it.permite_fraccion
          : qty % 1000 !== 0;
      items.push({
        producto_id: id,
        nombre: String(it.producto_nombre || it.nombre || ""),
        precio_venta_centavos: precio,
        permite_fraccion: permiteFraccion,
        cantidad_mili: qty,
        descuento_bp: Math.trunc(Number(it.descuento_bp || 0)),
        es_original: true,
      });
    }
    return {
      items,
      descuento_bp: 0,
      snapshot: JSON.stringify(serializarItemsPedidoPayload(items)),
    };
  }

  function pedidoItemsCambiaron(snapshot, cartItems) {
    const actual = JSON.stringify(serializarItemsPedidoPayload(cartItems));
    return String(snapshot || "") !== actual;
  }

  function formatDocInternoVentaHtml(snapshot) {
    const s = snapshot || {};
    const ventaId = Math.trunc(Number(s.venta_id || 0));
    const totalTxt = formatCentavosArs(s.total_centavos || 0);
    const medio = escapeHtml(s.medio_nombre || "Efectivo");
    const cliente = s.cliente_nombre ? escapeHtml(s.cliente_nombre) : "";
    const vuelto = Math.trunc(Number(s.vuelto_centavos || 0));
    const items = Array.isArray(s.items) ? s.items : [];

    const rowsHtml = items
      .map((it) => {
        const cant = it.permite_fraccion
          ? `${Math.trunc(Number(it.cantidad_mili || 0))} g`
          : `${Math.trunc(Number(it.cantidad_mili || 0) / 1000)} UN`;
        const sub = formatCentavosArs(calcularSubtotalItemCentavos(it));
        return `<tr><td>${escapeHtml(it.nombre)}</td><td class="num">${cant}</td><td class="num">${sub}</td></tr>`;
      })
      .join("");

    return [
      `<div class="row-between"><span>Venta:</span><strong>#${ventaId}</strong></div>`,
      `<div class="row-between"><span>Medio:</span><span>${medio}</span></div>`,
      cliente
        ? `<div class="row-between"><span>Cliente CC:</span><span>${cliente}</span></div>`
        : "",
      items.length > 0
        ? `<table class="doc-items-table"><thead><tr><th>Ítem</th><th class="num">Cant.</th><th class="num">Subtotal</th></tr></thead><tbody>${rowsHtml}</tbody></table>`
        : "",
      `<div class="row-between"><strong>Total:</strong><strong class="mono num">${totalTxt}</strong></div>`,
      vuelto > 0
        ? `<div class="row-between"><span>Vuelto:</span><span class="mono num">${formatCentavosArs(vuelto)}</span></div>`
        : "",
    ].join("");
  }

  function createHidStateMachine(options = {}) {
    const maxIntervalMs =
      Number.isInteger(options.maxIntervalMs) && options.maxIntervalMs > 0
        ? options.maxIntervalMs
        : DEFAULT_MAX_INTERVAL_MS;
    const minLength =
      Number.isInteger(options.minLength) && options.minLength > 0
        ? options.minLength
        : DEFAULT_MIN_LENGTH;

    let buffer = "";
    let lastKeyMs = null;
    let capturing = false;

    function reset() {
      buffer = "";
      lastKeyMs = null;
      capturing = false;
    }

    function handleKey(event, nowMs) {
      const key = event && event.key ? String(event.key) : "";
      const isEditable = Boolean(event && event.isEditable);
      const hasModifier = Boolean(
        event && (event.ctrlKey || event.altKey || event.metaKey)
      );

      if (!hasModifier) {
        if (key === "F2") {
          return { action: "FOCUS_SEARCH", preventDefault: true };
        }
        if (key === "F4") {
          return { action: "FOCUS_QTY", preventDefault: true };
        }
        if (key === "F9") {
          return { action: "SUBMIT_PRIMARY", preventDefault: true };
        }
        if (key === "Escape") {
          reset();
          return { action: "ESCAPE", preventDefault: true };
        }
      }

      if (key === "Enter") {
        const delta = lastKeyMs === null ? Infinity : nowMs - lastKeyMs;
        if (buffer.length >= minLength && delta <= maxIntervalMs) {
          const code = buffer;
          reset();
          return { action: "SCAN_COMPLETE", code, preventDefault: true };
        }
        reset();
        return { action: "NONE", preventDefault: false };
      }

      if (key.length === 1 && !hasModifier) {
        const delta = lastKeyMs === null ? Infinity : nowMs - lastKeyMs;
        if (lastKeyMs === null || delta > maxIntervalMs) {
          buffer = key;
          capturing = false;
        } else {
          buffer += key;
          capturing = true;
        }
        lastKeyMs = nowMs;
        return {
          action: "BUFFER",
          buffer,
          capturing,
          preventDefault: !isEditable && capturing,
        };
      }

      if (key !== "Shift") {
        reset();
      }
      return { action: "NONE", preventDefault: false };
    }

    function getState() {
      return { buffer, lastKeyMs, capturing, maxIntervalMs, minLength };
    }

    return { handleKey, reset, getState };
  }

  function createCartState() {
    const items = [];
    let descuentoBp = 0;

    function addOrIncrement(producto, cantidadMiliOpcional) {
      const precio = Math.trunc(Number(producto && producto.precio_venta_centavos));
      if (!Number.isInteger(precio) || precio <= 0) {
        return { rejectedZeroPrice: true, focusQty: false, item: null };
      }

      const cantidadBalanza = Math.trunc(Number(cantidadMiliOpcional || 0));
      const tieneCantidadBalanza =
        Number.isInteger(cantidadBalanza) && cantidadBalanza > 0;

      const id = Number(producto.id);
      const permiteFraccion = Boolean(producto.permite_fraccion);
      const existing = items.find((i) => i.producto_id === id);

      if (existing && !permiteFraccion) {
        existing.cantidad_mili += tieneCantidadBalanza ? cantidadBalanza : 1000;
        return { rejectedZeroPrice: false, focusQty: false, item: existing };
      }

      if (existing && permiteFraccion) {
        if (tieneCantidadBalanza) {
          existing.cantidad_mili += cantidadBalanza;
          return { rejectedZeroPrice: false, focusQty: false, item: existing };
        }
        return { rejectedZeroPrice: false, focusQty: true, item: existing };
      }

      const cantidadInicial = tieneCantidadBalanza ? cantidadBalanza : 1000;
      const focusQty = permiteFraccion && !tieneCantidadBalanza;

      const item = {
        producto_id: id,
        nombre: String(producto.nombre || ""),
        precio_venta_centavos: precio,
        permite_fraccion: permiteFraccion,
        cantidad_mili: cantidadInicial,
        descuento_bp: 0,
      };
      items.push(item);
      return { rejectedZeroPrice: false, focusQty, item };
    }

    function updateQuantity(productoId, cantidadMili) {
      const target = items.find((i) => i.producto_id === Number(productoId));
      if (!target) return false;
      const qty = Math.trunc(Number(cantidadMili));
      if (!Number.isInteger(qty) || qty <= 0) return false;
      if (!target.permite_fraccion && qty % 1000 !== 0) return false;
      target.cantidad_mili = qty;
      return true;
    }

    function incrementBy(productoId, deltaMili) {
      const target = items.find((i) => i.producto_id === Number(productoId));
      if (!target) return false;
      const minQty = target.permite_fraccion ? 1 : 1000;
      const step = Math.trunc(Number(deltaMili || 0));
      let next = target.cantidad_mili + step;
      if (next < minQty) next = minQty;
      if (!target.permite_fraccion) {
        next = Math.max(1000, Math.round(next / 1000) * 1000);
      }
      target.cantidad_mili = next;
      return true;
    }

    function removeItem(productoId) {
      const idx = items.findIndex((i) => i.producto_id === Number(productoId));
      if (idx < 0) return false;
      items.splice(idx, 1);
      return true;
    }

    function setDiscountBp(bp) {
      const val = Math.trunc(Number(bp || 0));
      if (!Number.isInteger(val) || val < 0 || val > 10000) return false;
      descuentoBp = val;
      return true;
    }

    function getDiscountBp() {
      return descuentoBp;
    }

    function clear() {
      items.length = 0;
      descuentoBp = 0;
    }

    function getItems() {
      return items.map((i) => ({ ...i }));
    }

    function serialize() {
      return JSON.stringify({ items, descuento_bp: descuentoBp });
    }

    function hydrate(raw) {
      if (!raw) return false;
      try {
        const parsed = typeof raw === "string" ? JSON.parse(raw) : raw;
        if (!parsed || !Array.isArray(parsed.items)) return false;
        const valid = [];
        for (const it of parsed.items) {
          const id = Math.trunc(Number(it.producto_id));
          const precio = Math.trunc(Number(it.precio_venta_centavos));
          const qty = Math.trunc(Number(it.cantidad_mili));
          if (id > 0 && precio > 0 && qty > 0) {
            valid.push({
              producto_id: id,
              nombre: String(it.nombre || ""),
              precio_venta_centavos: precio,
              permite_fraccion: Boolean(it.permite_fraccion),
              cantidad_mili: qty,
              descuento_bp: Math.trunc(Number(it.descuento_bp || 0)),
            });
          }
        }
        items.length = 0;
        items.push(...valid);
        const desc = Math.trunc(Number(parsed.descuento_bp || 0));
        descuentoBp = desc >= 0 && desc <= 10000 ? desc : 0;
        return true;
      } catch (_) {
        return false;
      }
    }

    return {
      addOrIncrement,
      updateQuantity,
      incrementBy,
      removeItem,
      setDiscountBp,
      getDiscountBp,
      clear,
      getItems,
      serialize,
      hydrate,
    };
  }

  let activeCart = null;

  function getActiveCart() {
    if (!activeCart) {
      activeCart = createCartState();
    }
    return activeCart;
  }

  if (typeof document !== "undefined") {
    document.addEventListener("DOMContentLoaded", () => {
      const root = document.getElementById("erp-busqueda-root");
      if (!root) return;

      const searchInput = document.getElementById("erp-busqueda-input");
      const resultsBox = document.getElementById("erp-busqueda-resultados");
      const prodIdInput = document.getElementById("pos-producto-id");
      const qtyInput = document.getElementById("pos-cantidad-mili");
      const cartTbody = document.getElementById("pos-carrito-tbody");
      const descuentoInput = document.getElementById("pos-descuento-pct");
      const pagaConInput = document.getElementById("pos-paga-con");
      const feedback =
        document.getElementById("pos-feedback") ||
        document.getElementById("caja-feedback");
      const errorAlert = document.getElementById("pos-error-alert");

      const maxIntervalMs = resolveMaxIntervalMs(
        root.dataset.hidMaxIntervalMs,
        typeof window !== "undefined" ? window.localStorage : null
      );
      const machine = createHidStateMachine({ maxIntervalMs, minLength: 4 });
      const cart = getActiveCart();
      let selectedIndex = -1;

      try {
        if (typeof window !== "undefined" && window.sessionStorage) {
          const saved = window.sessionStorage.getItem(CART_STORAGE_KEY);
          if (saved) cart.hydrate(saved);
        }
      } catch (_) {
        // Ignorar errores de sessionStorage
      }

      function persistCart() {
        try {
          if (typeof window !== "undefined" && window.sessionStorage) {
            window.sessionStorage.setItem(CART_STORAGE_KEY, cart.serialize());
          }
        } catch (_) {
          // Ignorar errores de sessionStorage
        }
      }

      function announce(msg) {
        if (errorAlert) {
          errorAlert.hidden = true;
          errorAlert.textContent = "";
        }
        if (feedback) feedback.textContent = msg;
      }

      function announceAlert(msg) {
        if (errorAlert) {
          errorAlert.textContent = msg;
          errorAlert.hidden = false;
        } else if (feedback) {
          feedback.textContent = msg;
        }
      }

      function getSelectedMedioPago() {
        const checked = document.querySelector('input[name="pos_medio_pago"]:checked');
        if (!checked) return null;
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

      function updatePaymentUiAndTotals() {
        const items = cart.getItems();
        const medio = getSelectedMedioPago();
        const totales = calcularTotalesCarrito(items, cart.getDiscountBp(), medio);

        const subEl = document.getElementById("pos-subtotal-bruto");
        const recEl = document.getElementById("pos-recargo-monto");
        const totEl = document.getElementById("pos-total-cobrar");
        if (subEl) subEl.textContent = formatCentavosArs(totales.subtotal_bruto_centavos);
        if (recEl) recEl.textContent = formatCentavosArs(totales.recargo_centavos);
        if (totEl) totEl.textContent = formatCentavosArs(totales.total_a_cobrar_centavos);

        const clienteWrap = document.getElementById("pos-cliente-wrap");
        if (clienteWrap && medio) {
          clienteWrap.hidden = !medio.requiere_cliente;
        }

        const efectivoWrap = document.getElementById("pos-efectivo-wrap");
        const isEfectivo = !medio || medio.tipo_base === "EFECTIVO";
        if (efectivoWrap) {
          efectivoWrap.hidden = !isEfectivo;
        }

        const vueltoEl = document.getElementById("pos-vuelto-preview");
        if (vueltoEl && pagaConInput) {
          const pagaCent = parsePesosToCentavos(pagaConInput.value);
          const vuelto = calcularVueltoCentavos(
            pagaCent || 0,
            totales.total_a_cobrar_centavos
          );
          vueltoEl.textContent = formatCentavosArs(vuelto);
        }

        const panel = document.querySelector(".panel[data-turno-estado]");
        const turnoAbierto = panel && panel.dataset.turnoEstado === "ABIERTO";
        const cobrarBtn = document.getElementById("pos-cobrar-directo-btn");
        if (cobrarBtn) {
          const shouldDisable = !turnoAbierto || items.length === 0 || totales.total_a_cobrar_centavos <= 0;
          cobrarBtn.disabled = shouldDisable;
          cobrarBtn.setAttribute("aria-disabled", shouldDisable ? "true" : "false");
        }
      }

      function renderCart() {
        if (!cartTbody) return;
        const items = cart.getItems();
        cartTbody.innerHTML = "";
        if (items.length === 0) {
          const tr = document.createElement("tr");
          tr.className = "empty-row";
          const td = document.createElement("td");
          td.colSpan = 5;
          td.className = "empty-state";
          td.textContent = "Sin ítems escaneados todavía.";
          tr.appendChild(td);
          cartTbody.appendChild(tr);
          updatePaymentUiAndTotals();
          return;
        }

        for (const it of items) {
          const tr = document.createElement("tr");
          tr.dataset.productoId = String(it.producto_id);

          const tdNombre = document.createElement("td");
          tdNombre.textContent = it.nombre;

          const tdQty = document.createElement("td");
          const ctrl = document.createElement("div");
          ctrl.className = "pos-qty-control";

          const btnMinus = document.createElement("button");
          btnMinus.type = "button";
          btnMinus.className = "btn btn--sm btn-ghost";
          btnMinus.textContent = "−";
          btnMinus.setAttribute("aria-label", `Restar cantidad de ${it.nombre}`);
          btnMinus.dataset.cartAction = "dec";
          btnMinus.dataset.productoId = String(it.producto_id);

          const qtyInputCell = document.createElement("input");
          qtyInputCell.type = "number";
          qtyInputCell.className = "num pos-qty-input";
          qtyInputCell.min = "1";
          qtyInputCell.step = it.permite_fraccion ? "1" : "1";
          qtyInputCell.value = it.permite_fraccion
            ? String(it.cantidad_mili)
            : String(Math.trunc(it.cantidad_mili / 1000));
          qtyInputCell.setAttribute("aria-label", `Cantidad de ${it.nombre}`);
          qtyInputCell.dataset.cartQtyInput = String(it.producto_id);

          const unitSpan = document.createElement("span");
          unitSpan.className = "text-muted";
          unitSpan.textContent = it.permite_fraccion ? "g" : "UN";

          const btnPlus = document.createElement("button");
          btnPlus.type = "button";
          btnPlus.className = "btn btn--sm btn-ghost";
          btnPlus.textContent = "+";
          btnPlus.setAttribute("aria-label", `Sumar cantidad de ${it.nombre}`);
          btnPlus.dataset.cartAction = "inc";
          btnPlus.dataset.productoId = String(it.producto_id);

          ctrl.append(btnMinus, qtyInputCell, unitSpan, btnPlus);
          tdQty.appendChild(ctrl);

          const tdPrecio = document.createElement("td");
          tdPrecio.className = "num mono";
          tdPrecio.textContent = formatCentavosArs(it.precio_venta_centavos);

          const tdSub = document.createElement("td");
          tdSub.className = "num mono";
          tdSub.textContent = formatCentavosArs(calcularSubtotalItemCentavos(it));

          const tdRemove = document.createElement("td");
          const btnDel = document.createElement("button");
          btnDel.type = "button";
          btnDel.className = "btn btn--sm btn-ghost";
          btnDel.textContent = "×";
          btnDel.setAttribute("aria-label", `Quitar ${it.nombre} del carrito`);
          btnDel.dataset.cartAction = "remove";
          btnDel.dataset.productoId = String(it.producto_id);
          tdRemove.appendChild(btnDel);

          tr.append(tdNombre, tdQty, tdPrecio, tdSub, tdRemove);
          cartTbody.appendChild(tr);
        }

        updatePaymentUiAndTotals();
      }

      if (cartTbody) {
        cartTbody.addEventListener("click", (ev) => {
          const btn = ev.target.closest("button[data-cart-action]");
          if (!btn) return;
          const id = Number.parseInt(btn.dataset.productoId || "0", 10);
          const action = btn.dataset.cartAction;
          const it = cart.getItems().find((x) => x.producto_id === id);
          if (!it) return;
          const step = it.permite_fraccion ? 100 : 1000;
          if (action === "inc") {
            cart.incrementBy(id, step);
          } else if (action === "dec") {
            cart.incrementBy(id, -step);
          } else if (action === "remove") {
            cart.removeItem(id);
          }
          persistCart();
          hidePostCobroCardIfCartNotEmpty();
          renderCart();
        });

        cartTbody.addEventListener("change", (ev) => {
          const input = ev.target.closest("input[data-cart-qty-input]");
          if (!input) return;
          const id = Number.parseInt(input.dataset.cartQtyInput || "0", 10);
          const it = cart.getItems().find((x) => x.producto_id === id);
          if (!it) return;
          const parsed = Number.parseInt(input.value, 10);
          if (!Number.isInteger(parsed) || parsed <= 0) {
            renderCart();
            return;
          }
          const newMili = it.permite_fraccion ? parsed : parsed * 1000;
          cart.updateQuantity(id, newMili);
          persistCart();
          hidePostCobroCardIfCartNotEmpty();
          renderCart();
        });
      }

      if (descuentoInput) {
        descuentoInput.addEventListener("input", () => {
          const bp = parsePorcentajeToBp(descuentoInput.value);
          cart.setDiscountBp(bp !== null && bp >= 0 && bp <= 10000 ? bp : 0);
          persistCart();
          updatePaymentUiAndTotals();
        });
      }

      if (pagaConInput) {
        pagaConInput.addEventListener("input", updatePaymentUiAndTotals);
      }

      document.querySelectorAll('input[name="pos_medio_pago"]').forEach((radio) => {
        radio.addEventListener("change", updatePaymentUiAndTotals);
      });

      function hidePostCobroCardIfCartNotEmpty() {
        if (cart.getItems().length === 0) return;
        const postCobroCard = document.getElementById("pos-post-cobro-card");
        if (postCobroCard && !postCobroCard.hidden) {
          postCobroCard.hidden = true;
          const postCobroResumen = document.getElementById("pos-post-cobro-resumen");
          if (postCobroResumen) postCobroResumen.textContent = "";
        }
      }

      window.addEventListener("erp:pos-cart-updated", () => {
        persistCart();
        hidePostCobroCardIfCartNotEmpty();
        renderCart();
      });

      renderCart();

      function selectProduct(producto, cantidadMiliOpcional) {
        const res = cart.addOrIncrement(producto, cantidadMiliOpcional);
        if (res.rejectedZeroPrice) {
          announceAlert(
            "Producto sin precio cargado — asignar precio en Catálogo antes de vender"
          );
          if (searchInput) searchInput.focus();
          return;
        }
        persistCart();
        hidePostCobroCardIfCartNotEmpty();
        if (prodIdInput) prodIdInput.value = String(res.item.producto_id);
        if (qtyInput) qtyInput.value = String(res.item.cantidad_mili);
        renderCart();
        if (res.focusQty && cartTbody) {
          const rowQty = cartTbody.querySelector(
            `input[data-cart-qty-input="${res.item.producto_id}"]`
          );
          if (rowQty) {
            rowQty.focus();
            if (typeof rowQty.select === "function") rowQty.select();
          }
        } else if (searchInput) {
          searchInput.value = "";
          searchInput.focus();
        }
        announce(`Agregado: ${res.item.nombre}`);
      }

      async function lookupExactCode(code) {
        try {
          const modoBalanza = resolveBalanzaModo(
            null,
            typeof window !== "undefined" ? window.localStorage : null
          );
          const querySuffix =
            modoBalanza === "importe" ? "?balanza_modo=importe" : "";
          const resp = await fetch(
            `/pos/productos/codigo/${encodeURIComponent(code)}${querySuffix}`
          );
          if (resp.status === 404) {
            announceAlert(`Código '${code}' no encontrado o producto inactivo.`);
            if (searchInput) searchInput.focus();
            return;
          }
          if (resp.status === 422) {
            let msg = `Código '${code}' inválido.`;
            try {
              const errBody = await resp.json();
              if (errBody && errBody.error) msg = errBody.error;
            } catch (_) {
              // Ignorar error de parseo JSON
            }
            announceAlert(msg);
            if (searchInput) searchInput.focus();
            return;
          }
          if (!resp.ok) {
            announceAlert("Error al consultar código.");
            return;
          }
          const producto = await resp.json();
          const cantidadSugerida =
            Number.isInteger(producto.cantidad_mili_sugerida) &&
            producto.cantidad_mili_sugerida > 0
              ? producto.cantidad_mili_sugerida
              : undefined;
          selectProduct(producto, cantidadSugerida);
        } catch (_) {
          announceAlert("Sin conexión al consultar código.");
        }
      }

      function getResultRows() {
        if (!resultsBox) return [];
        return Array.from(resultsBox.querySelectorAll(".search-item"));
      }

      function highlightRow(idx) {
        const rows = getResultRows();
        if (rows.length === 0) {
          selectedIndex = -1;
          return;
        }
        selectedIndex = Math.max(0, Math.min(idx, rows.length - 1));
        rows.forEach((row, i) => {
          const active = i === selectedIndex;
          row.classList.toggle("is-selected", active);
          row.setAttribute("aria-selected", active ? "true" : "false");
        });
      }

      function activateRow(row) {
        if (!row) return;
        selectProduct({
          id: Number(row.dataset.productoId),
          nombre: row.dataset.nombre || "",
          precio_venta_centavos: Number(row.dataset.precioCentavos || 0),
          permite_fraccion: row.dataset.permiteFraccion === "1",
        });
        if (resultsBox) resultsBox.innerHTML = "";
        selectedIndex = -1;
      }

      if (resultsBox) {
        resultsBox.addEventListener("click", (ev) => {
          const row = ev.target.closest(".search-item");
          if (row) activateRow(row);
        });
      }

      const clearBtn = document.getElementById("pos-clear-cart-btn");
      if (clearBtn) {
        clearBtn.addEventListener("click", () => {
          cart.clear();
          if (descuentoInput) descuentoInput.value = "0";
          if (pagaConInput) pagaConInput.value = "";
          persistCart();
          renderCart();
          announce("Carrito limpiado.");
          if (searchInput) searchInput.focus();
        });
      }

      document.addEventListener("keydown", (ev) => {
        if (document.querySelector("dialog[open]")) return;
        const target = ev.target;
        const tag = target && target.tagName ? target.tagName.toUpperCase() : "";
        const isEditable =
          tag === "INPUT" ||
          tag === "TEXTAREA" ||
          tag === "SELECT" ||
          Boolean(target && target.isContentEditable);

        if (target === searchInput) {
          if (ev.key === "ArrowDown") {
            ev.preventDefault();
            highlightRow(selectedIndex + 1);
            return;
          }
          if (ev.key === "ArrowUp") {
            ev.preventDefault();
            highlightRow(selectedIndex - 1);
            return;
          }
          if (ev.key === "Enter" && selectedIndex >= 0) {
            const rows = getResultRows();
            if (rows[selectedIndex]) {
              ev.preventDefault();
              machine.reset();
              activateRow(rows[selectedIndex]);
              return;
            }
          }
        }

        const outcome = machine.handleKey(
          {
            key: ev.key,
            isEditable,
            ctrlKey: ev.ctrlKey,
            altKey: ev.altKey,
            metaKey: ev.metaKey,
          },
          Date.now()
        );

        window.__erpHidCapturing = Boolean(machine.getState().capturing);

        if (outcome.preventDefault) {
          ev.preventDefault();
        }

        if (outcome.action === "FOCUS_SEARCH" && searchInput) {
          searchInput.focus();
          if (typeof searchInput.select === "function") searchInput.select();
        } else if (outcome.action === "FOCUS_QTY") {
          const f4Btn = document.querySelector("[data-shortcut-f4]");
          if (f4Btn && f4Btn !== qtyInput) {
            if (!f4Btn.disabled) f4Btn.click();
          } else if (qtyInput) {
            qtyInput.focus();
            if (typeof qtyInput.select === "function") qtyInput.select();
          }
        } else if (outcome.action === "SUBMIT_PRIMARY") {
          const f9Btn = document.querySelector("[data-shortcut-f9]");
          if (f9Btn && f9Btn.id === "pos-clear-cart-btn") {
            f9Btn.click();
          } else {
            const posForm = document.getElementById("pos-nuevo-pedido-form");
            if (posForm) {
              posForm.requestSubmit();
            } else {
              const cobrarBtn = document.querySelector(
                '#caja-pedidos-cola button[data-action="cobrar"]'
              );
              if (cobrarBtn) cobrarBtn.click();
            }
          }
        } else if (outcome.action === "ESCAPE") {
          if (searchInput) searchInput.value = "";
          if (resultsBox) resultsBox.innerHTML = "";
          selectedIndex = -1;
          announce("");
        } else if (outcome.action === "SCAN_COMPLETE") {
          lookupExactCode(outcome.code);
        }
      });
    });
  }

  return {
    DEFAULT_MAX_INTERVAL_MS,
    DEFAULT_MIN_LENGTH,
    STORAGE_KEY,
    BALANZA_MODO_STORAGE_KEY,
    CART_STORAGE_KEY,
    resolveMaxIntervalMs,
    resolveBalanzaModo,
    validarDigitoVerificadorEan13,
    parseEan13Balanza,
    calcularCantidadMiliBalanza,
    parsePesosToCentavos,
    parsePorcentajeToBp,
    formatCentavosArs,
    calcularSubtotalItemCentavos,
    calcularTotalesCarrito,
    calcularVueltoCentavos,
    buildNuevoClientePayload,
    formatClienteOptionLabel,
    serializarItemsPedidoPayload,
    hidratarItemsDesdePedido,
    pedidoItemsCambiaron,
    formatDocInternoVentaHtml,
    createHidStateMachine,
    createCartState,
    getActiveCart,
  };
});
