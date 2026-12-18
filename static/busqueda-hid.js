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

    function addOrIncrement(producto) {
      const id = Number(producto.id);
      const permiteFraccion = Boolean(producto.permite_fraccion);
      const existing = items.find((i) => i.producto_id === id);

      if (existing && !permiteFraccion) {
        existing.cantidad_mili += 1000;
        return { focusQty: false, item: existing };
      }

      if (existing && permiteFraccion) {
        return { focusQty: true, item: existing };
      }

      const item = {
        producto_id: id,
        nombre: String(producto.nombre || ""),
        precio_venta_centavos: Number(producto.precio_venta_centavos || 0),
        permite_fraccion: permiteFraccion,
        cantidad_mili: 1000,
        descuento_bp: 0,
      };
      items.push(item);
      return { focusQty: permiteFraccion, item };
    }

    function updateQuantity(productoId, cantidadMili) {
      const target = items.find((i) => i.producto_id === Number(productoId));
      if (!target) return false;
      const qty = Number(cantidadMili);
      if (!Number.isInteger(qty) || qty <= 0) return false;
      target.cantidad_mili = qty;
      return true;
    }

    function clear() {
      items.length = 0;
    }

    function getItems() {
      return items.map((i) => ({ ...i }));
    }

    return { addOrIncrement, updateQuantity, clear, getItems };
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
      const cartList = document.getElementById("pos-carrito-lista");
      const feedback =
        document.getElementById("pos-feedback") ||
        document.getElementById("caja-feedback");

      const maxIntervalMs = resolveMaxIntervalMs(
        root.dataset.hidMaxIntervalMs,
        typeof window !== "undefined" ? window.localStorage : null
      );
      const machine = createHidStateMachine({ maxIntervalMs, minLength: 4 });
      const cart = getActiveCart();
      let selectedIndex = -1;

      function announce(msg) {
        if (feedback) feedback.textContent = msg;
      }

      function renderCart() {
        if (!cartList) return;
        const items = cart.getItems();
        cartList.innerHTML = "";
        if (items.length === 0) {
          const li = document.createElement("li");
          li.className = "empty-state";
          li.textContent = "Sin ítems escaneados todavía.";
          cartList.appendChild(li);
          return;
        }
        for (const it of items) {
          const li = document.createElement("li");
          const cantTxt = it.permite_fraccion
            ? `${it.cantidad_mili} g`
            : `${Math.trunc(Number(it.cantidad_mili || 0) / 1000)} UN`;
          const precioTxt =
            window.ErpUi && typeof window.ErpUi.formatCentavosArs === "function"
              ? window.ErpUi.formatCentavosArs(it.precio_venta_centavos)
              : `$ ${(Number(it.precio_venta_centavos || 0) / 100).toFixed(2).replace(".", ",")}`;
          li.textContent = `#${it.producto_id} ${it.nombre} — ${cantTxt} (${precioTxt})`;
          cartList.appendChild(li);
        }
      }

      function selectProduct(producto) {
        const res = cart.addOrIncrement(producto);
        if (prodIdInput) prodIdInput.value = String(res.item.producto_id);
        if (qtyInput) qtyInput.value = String(res.item.cantidad_mili);
        renderCart();
        if (res.focusQty && qtyInput) {
          qtyInput.focus();
          if (typeof qtyInput.select === "function") qtyInput.select();
        } else if (searchInput) {
          searchInput.value = "";
          searchInput.focus();
        }
        announce(`Seleccionado: ${res.item.nombre}`);
      }

      async function lookupExactCode(code) {
        try {
          const resp = await fetch(
            `/pos/productos/codigo/${encodeURIComponent(code)}`
          );
          if (resp.status === 404) {
            announce(`Código '${code}' no encontrado o producto inactivo.`);
            if (searchInput) searchInput.focus();
            return;
          }
          if (!resp.ok) {
            announce("Error al consultar código.");
            return;
          }
          const producto = await resp.json();
          selectProduct(producto);
        } catch (_) {
          announce("Sin conexión al consultar código.");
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
    resolveMaxIntervalMs,
    createHidStateMachine,
    createCartState,
    getActiveCart,
  };
});
