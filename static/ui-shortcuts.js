(() => {
  "use strict";

  const THEME_STORAGE_KEY = "erp-color-scheme";
  const SIDEBAR_STORAGE_KEY = "erp-sidebar-collapsed";
  const DEFAULT_HID_BURST_MS = 65;
  let lastKeyTs = 0;

  function getHidBurstMs() {
    const el = document.querySelector("[data-hid-max-interval-ms]");
    if (el) {
      const n = Number(el.getAttribute("data-hid-max-interval-ms"));
      if (Number.isInteger(n) && n > 0) return n;
    }
    return DEFAULT_HID_BURST_MS;
  }

  function readStoredScheme() {
    try {
      const v = localStorage.getItem(THEME_STORAGE_KEY);
      return v === "light" || v === "dark" ? v : null;
    } catch (_) {
      return null;
    }
  }

  function getEffectiveScheme() {
    return readStoredScheme() || "dark";
  }

  function updateThemeUi(storedScheme) {
    const meta = document.querySelector('meta[name="color-scheme"]');
    const effective = storedScheme || "dark";
    if (meta) {
      meta.content = storedScheme || "light dark";
    }
    document.documentElement.dataset.theme = effective;
    document.documentElement.classList.toggle("dark", effective === "dark");
    const buttons = document.querySelectorAll("#btn-theme, #theme-toggle, [data-theme-toggle]");
    for (const btn of buttons) {
      const label = btn.querySelector("[data-theme-label], #theme-label");
      if (label) {
        label.textContent = effective === "dark" ? "Plano Nocturno" : "Papel Técnico";
      }
      btn.setAttribute("aria-pressed", effective === "dark" ? "true" : "false");
    }
  }

  function applySchemeWithTransition(storedScheme) {
    const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!reduced && typeof document.startViewTransition === "function") {
      document.startViewTransition(() => updateThemeUi(storedScheme));
    } else {
      updateThemeUi(storedScheme);
    }
  }

  function toggleTheme() {
    const next = getEffectiveScheme() === "dark" ? "light" : "dark";
    try {
      localStorage.setItem(THEME_STORAGE_KEY, next);
    } catch (_) {
      // ignore storage quota/privacy mode errors
    }
    applySchemeWithTransition(next);
  }

  function initShellControls() {
    updateThemeUi(readStoredScheme());

    const shell = document.getElementById("app-shell");
    const collapseBtn = document.getElementById("btn-collapse");
    if (shell && shell.classList.contains("app-shell")) {
      try {
        const collapsed = localStorage.getItem(SIDEBAR_STORAGE_KEY) === "true";
        shell.dataset.collapsed = collapsed ? "true" : "false";
        if (collapseBtn) {
          collapseBtn.setAttribute("aria-expanded", collapsed ? "false" : "true");
        }
      } catch (_) {
        // ignore storage errors
      }
    }
  }

  function parseDecimalToInt(raw, scale) {
    if (typeof raw !== "string") return null;
    const trimmed = raw.trim();
    if (!trimmed) return null;

    let negative = false;
    let body = trimmed;
    if (body[0] === "-") {
      negative = true;
      body = body.slice(1);
    } else if (body[0] === "+") {
      body = body.slice(1);
    }
    if (!body) return null;

    const hasDot = body.indexOf(".") !== -1;
    const hasComma = body.indexOf(",") !== -1;
    if (hasDot && hasComma) return null;

    const sep = hasComma ? "," : ".";
    const parts = body.split(sep);
    if (parts.length > 2) return null;

    const intPart = parts[0] === "" ? "0" : parts[0];
    const fracPart = parts.length === 2 ? parts[1] : "";
    if (!/^\d+$/.test(intPart) || (fracPart !== "" && !/^\d+$/.test(fracPart))) {
      return null;
    }

    const padded = (fracPart + "0".repeat(scale + 1)).slice(0, scale + 1);
    const mainFrac = padded.slice(0, scale);
    const roundDigit = Number(padded[scale] || "0");

    let value = Number(intPart) * Math.pow(10, scale) + Number(mainFrac || "0");
    if (roundDigit >= 5) {
      value += 1;
    }
    return negative ? -value : value;
  }

  function formatCentavosArs(centavos) {
    const n = Number.isFinite(centavos) ? Math.trunc(centavos) : 0;
    const sign = n < 0 ? "-" : "";
    const abs = Math.abs(n);
    const ent = Math.floor(abs / 100)
      .toString()
      .replace(/\B(?=(\d{3})+(?!\d))/g, ".");
    const dec = String(abs % 100).padStart(2, "0");
    return `${sign}$ ${ent},${dec}`;
  }

  function openModal(id) {
    const dlg = document.getElementById(id);
    if (!dlg) return;
    if (typeof dlg.showModal === "function") {
      if (!dlg.open) dlg.showModal();
    } else {
      dlg.setAttribute("open", "");
    }
    const safeBtn = dlg.querySelector("[data-modal-close]");
    if (safeBtn && typeof safeBtn.focus === "function") {
      safeBtn.focus();
    }
  }

  function closeModal(id) {
    const dlg = document.getElementById(id);
    if (!dlg) return;
    if (typeof dlg.close === "function") {
      if (dlg.open) dlg.close();
    } else {
      dlg.removeAttribute("open");
    }
  }

  function triggerShortcutTarget(el) {
    if (!el || el.disabled) return;
    const tag = el.tagName ? el.tagName.toUpperCase() : "";
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
      el.focus();
      if (typeof el.select === "function") el.select();
      return;
    }
    if (tag === "FORM") {
      if (typeof el.requestSubmit === "function") {
        el.requestSubmit();
      } else {
        el.submit();
      }
      return;
    }
    el.click();
  }

  document.addEventListener("click", (ev) => {
    const themeBtn = ev.target.closest("#btn-theme, #theme-toggle, [data-theme-toggle]");
    if (themeBtn) {
      ev.preventDefault();
      toggleTheme();
      return;
    }

    const collapseBtn = ev.target.closest("#btn-collapse");
    if (collapseBtn) {
      ev.preventDefault();
      const shell = document.getElementById("app-shell");
      if (shell) {
        const next = shell.dataset.collapsed !== "true";
        shell.dataset.collapsed = next ? "true" : "false";
        collapseBtn.setAttribute("aria-expanded", next ? "false" : "true");
        try {
          localStorage.setItem(SIDEBAR_STORAGE_KEY, next ? "true" : "false");
        } catch (_) {
          // ignore storage errors
        }
      }
      return;
    }

    const pwdToggle = ev.target.closest("[data-password-toggle]");
    if (pwdToggle) {
      ev.preventDefault();
      const inputId = pwdToggle.getAttribute("data-password-toggle");
      const input = inputId ? document.getElementById(inputId) : null;
      if (input) {
        const showing = input.type === "text";
        input.type = showing ? "password" : "text";
        pwdToggle.setAttribute("aria-pressed", showing ? "false" : "true");
        pwdToggle.setAttribute("aria-label", showing ? "Mostrar contraseña" : "Ocultar contraseña");
        const label = pwdToggle.querySelector("[data-password-toggle-label]");
        if (label) {
          label.textContent = showing ? "Mostrar" : "Ocultar";
        } else {
          pwdToggle.textContent = showing ? "Mostrar" : "Ocultar";
        }
        const eyeOpen = pwdToggle.querySelector("[data-eye-open]");
        const eyeClosed = pwdToggle.querySelector("[data-eye-closed]");
        if (eyeOpen && eyeClosed) {
          eyeOpen.classList.toggle("hidden", !showing);
          eyeClosed.classList.toggle("hidden", showing);
        }
      }
      return;
    }

    const openTrigger = ev.target.closest("[data-modal-open]");
    if (openTrigger) {
      ev.preventDefault();
      const dlgId = openTrigger.getAttribute("data-modal-open");
      const dlg = dlgId ? document.getElementById(dlgId) : null;
      if (dlg) {
        const actionUrl = openTrigger.getAttribute("data-action-url");
        if (actionUrl) {
          const form = dlg.querySelector("form");
          if (form) {
            form.setAttribute("action", actionUrl);
            if (form.hasAttribute("hx-post")) {
              form.setAttribute("hx-post", actionUrl);
              if (window.htmx && typeof window.htmx.process === "function") {
                window.htmx.process(form);
              }
            }
          }
        }
        const targetLabel = openTrigger.getAttribute("data-target-label");
        if (targetLabel) {
          const labelEl = dlg.querySelector("[data-modal-target-label]");
          if (labelEl) labelEl.textContent = targetLabel;
        }
        const targetActivo = openTrigger.getAttribute("data-target-activo");
        if (targetActivo !== null) {
          const activoInput = dlg.querySelector('input[name="activo"]');
          if (activoInput) activoInput.value = targetActivo;
        }
      }
      openModal(dlgId);
      return;
    }

    const closeTrigger = ev.target.closest("[data-modal-close], [data-close-dlg]");
    if (closeTrigger) {
      ev.preventDefault();
      const targetId =
        closeTrigger.getAttribute("data-modal-close") ||
        closeTrigger.getAttribute("data-close-dlg");
      closeModal(targetId);
      return;
    }

    const printTrigger = ev.target.closest("[data-print-trigger]");
    if (printTrigger) {
      ev.preventDefault();
      const dlg = document.getElementById("dlg-doc");
      const fmtSel = document.getElementById("doc-print-format");
      if (dlg && fmtSel) {
        dlg.setAttribute("data-print-format", fmtSel.value === "A4" ? "A4" : "80mm");
      }
      window.print();
      return;
    }

    const docOpenTrigger = ev.target.closest("[data-print-doc]");
    if (docOpenTrigger) {
      ev.preventDefault();
      openModal("dlg-doc");
      return;
    }

    const confirmTrigger = ev.target.closest("[data-modal-confirm]");
    if (confirmTrigger) {
      ev.preventDefault();
      const id = confirmTrigger.getAttribute("data-modal-confirm");
      const dlg = document.getElementById(id);
      const formId = confirmTrigger.getAttribute("data-confirm-form");
      closeModal(id);
      if (dlg) {
        dlg.dispatchEvent(new CustomEvent("erp:modal-confirm", { bubbles: true }));
      }
      if (formId) {
        const form = document.getElementById(formId);
        if (form) {
          if (typeof form.requestSubmit === "function") {
            form.requestSubmit();
          } else {
            form.submit();
          }
        }
      }
    }
  });

  document.addEventListener("keydown", (ev) => {
    const now = performance.now();
    const hidBurstMs = getHidBurstMs();
    const isBurst = lastKeyTs > 0 && now - lastKeyTs < hidBurstMs;
    lastKeyTs = now;

    if (ev.altKey && !ev.ctrlKey && !ev.metaKey) {
      const altMap = {
        "1": "/caja/panel",
        "2": "/pos/panel",
        "3": "/caja/clientes",
        "4": "/caja/cuentas-corrientes",
        "5": "/caja/devoluciones",
      };
      const href = altMap[ev.key];
      if (href) {
        const link =
          document.querySelector(`[data-shortcut-alt="${ev.key}"]`) ||
          document.querySelector(`.shell-nav a[href="${href}"]`);
        if (link) {
          ev.preventDefault();
          link.click();
        }
      }
      return;
    }

    if (ev.ctrlKey || ev.metaKey) return;

    if (window.__erpHidCapturing || isBurst) {
      if (
        ev.key === "F2" ||
        ev.key === "F4" ||
        ev.key === "F6" ||
        ev.key === "F8" ||
        ev.key === "F9" ||
        ev.key === "?" ||
        ev.key === "Escape"
      ) {
        ev.preventDefault();
      }
      return;
    }

    const openDialog = document.querySelector("dialog[open]");
    if (openDialog) {
      if (ev.key === "Escape") {
        ev.preventDefault();
        closeModal(openDialog.id);
      }
      return;
    }

    const active = document.activeElement;
    const tag = active && active.tagName ? active.tagName.toUpperCase() : "";
    const inEditable = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (active && active.isContentEditable);

    if (!inEditable && ev.key === "?") {
      const pop = document.getElementById("pop-shortcuts");
      if (pop) {
        ev.preventDefault();
        if (typeof pop.togglePopover === "function") {
          pop.togglePopover();
        } else {
          pop.hidden = !pop.hidden;
        }
      }
      return;
    }

    if (!inEditable && (ev.key === "t" || ev.key === "T")) {
      ev.preventDefault();
      toggleTheme();
      return;
    }

    const map = {
      F2: "[data-shortcut-f2]",
      F4: "[data-shortcut-f4]",
      F6: "[data-shortcut-f6]",
      F8: "[data-shortcut-f8]",
      F9: "[data-shortcut-f9]",
    };

    const selector = map[ev.key];
    if (!selector) return;

    const target = document.querySelector(selector);
    if (!target || target.disabled) return;

    ev.preventDefault();
    triggerShortcutTarget(target);
  });

  function initBillCalculator() {
    const inputs = document.querySelectorAll("[data-bill-denom]");
    if (!inputs.length) return;
    const targetInput = document.getElementById("caja-cierre-conteo");
    const previewEl = document.getElementById("arqueo-total-preview");

    function recalc() {
      let totalCentavos = 0;
      for (const inp of inputs) {
        const denom = Number(inp.getAttribute("data-bill-denom") || 0);
        const qty = Math.max(0, Math.trunc(Number(inp.value || 0)));
        if (Number.isInteger(denom) && denom > 0 && Number.isFinite(qty)) {
          totalCentavos += denom * qty * 100;
        }
      }
      if (previewEl) {
        previewEl.textContent = formatCentavosArs(totalCentavos);
      }
      if (targetInput && totalCentavos > 0) {
        const pesos = Math.floor(totalCentavos / 100);
        const restoDec = String(totalCentavos % 100).padStart(2, "0");
        targetInput.value = `${pesos},${restoDec}`;
      }
    }

    for (const inp of inputs) {
      inp.addEventListener("input", recalc);
    }
  }

  document.addEventListener("erp:close-dialog", () => {
    const openDialogs = document.querySelectorAll("dialog[open]");
    for (const dlg of openDialogs) {
      if (dlg.id) {
        closeModal(dlg.id);
      } else if (typeof dlg.close === "function") {
        dlg.close();
      }
    }
  });

  document.addEventListener("htmx:beforeSwap", (ev) => {
    const xhr = ev.detail && ev.detail.xhr;
    if (!xhr) return;
    const status = xhr.status || 0;
    if (
      status >= 400 &&
      typeof xhr.responseText === "string" &&
      xhr.responseText.includes("alert-danger")
    ) {
      ev.detail.shouldSwap = true;
      ev.detail.isError = false;
    }
  });

  window.addEventListener("storage", (ev) => {
    if (ev.key === THEME_STORAGE_KEY) {
      updateThemeUi(ev.newValue === "light" || ev.newValue === "dark" ? ev.newValue : null);
    }
  });

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => {
      initShellControls();
      initBillCalculator();
    }, { once: true });
  } else {
    initShellControls();
    initBillCalculator();
  }

  window.ErpUi = {
    parseDecimalToInt,
    formatCentavosArs,
    openModal,
    closeModal,
    toggleTheme,
  };
})();
