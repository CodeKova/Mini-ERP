(() => {
  "use strict";

  const THEME_STORAGE_KEY = "erp-color-scheme";
  const SIDEBAR_STORAGE_KEY = "erp-sidebar-collapsed";
  const HID_BURST_MS = 65;
  let lastKeyTs = 0;

  function getSystemScheme() {
    if (window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches) {
      return "dark";
    }
    return "light";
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
    return readStoredScheme() || getSystemScheme();
  }

  function updateThemeUi(storedScheme) {
    const meta = document.querySelector('meta[name="color-scheme"]');
    const effective = storedScheme || getSystemScheme();
    if (meta) {
      meta.content = storedScheme || "light dark";
    }
    if (storedScheme) {
      document.documentElement.dataset.theme = storedScheme;
    } else {
      delete document.documentElement.dataset.theme;
    }
    const btn = document.getElementById("btn-theme");
    if (btn) {
      const label = btn.querySelector("[data-theme-label]");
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
    const target = getEffectiveScheme() === "dark" ? "light" : "dark";
    const sys = getSystemScheme();
    const nextStored = target === sys ? null : target;
    try {
      if (nextStored) {
        localStorage.setItem(THEME_STORAGE_KEY, nextStored);
      } else {
        localStorage.removeItem(THEME_STORAGE_KEY);
      }
    } catch (_) {
      // ignore storage quota/privacy mode errors
    }
    applySchemeWithTransition(nextStored);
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
    const themeBtn = ev.target.closest("#btn-theme");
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
        pwdToggle.textContent = showing ? "Mostrar" : "Ocultar";
      }
      return;
    }

    const openTrigger = ev.target.closest("[data-modal-open]");
    if (openTrigger) {
      ev.preventDefault();
      openModal(openTrigger.getAttribute("data-modal-open"));
      return;
    }

    const closeTrigger = ev.target.closest("[data-modal-close]");
    if (closeTrigger) {
      ev.preventDefault();
      closeModal(closeTrigger.getAttribute("data-modal-close"));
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
    const isBurst = lastKeyTs > 0 && now - lastKeyTs < HID_BURST_MS;
    lastKeyTs = now;

    if (ev.ctrlKey || ev.altKey || ev.metaKey) return;

    const openDialog = document.querySelector("dialog.modal[open]");
    if (openDialog) {
      if (ev.key === "Escape") {
        ev.preventDefault();
        closeModal(openDialog.id);
      }
      return;
    }

    if (window.__erpHidCapturing || isBurst) {
      if (ev.key === "F2" || ev.key === "F4" || ev.key === "F8" || ev.key === "F9") {
        ev.preventDefault();
      }
      return;
    }

    const active = document.activeElement;
    const tag = active && active.tagName ? active.tagName.toUpperCase() : "";
    const inEditable = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (active && active.isContentEditable);

    if (!inEditable && (ev.key === "t" || ev.key === "T")) {
      ev.preventDefault();
      toggleTheme();
      return;
    }

    const map = {
      F2: "[data-shortcut-f2]",
      F4: "[data-shortcut-f4]",
      F8: "[data-shortcut-f8]",
      F9: "[data-shortcut-f9]",
    };

    const selector = map[ev.key];
    if (!selector) return;

    const target = document.querySelector(selector);
    if (!target) return;

    ev.preventDefault();
    triggerShortcutTarget(target);
  });

  window.addEventListener("storage", (ev) => {
    if (ev.key === THEME_STORAGE_KEY) {
      updateThemeUi(ev.newValue === "light" || ev.newValue === "dark" ? ev.newValue : null);
    }
  });

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", initShellControls, { once: true });
  } else {
    initShellControls();
  }

  window.ErpUi = {
    parseDecimalToInt,
    formatCentavosArs,
    openModal,
    closeModal,
    toggleTheme,
  };
})();
