(() => {
  "use strict";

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
    if (ev.ctrlKey || ev.altKey || ev.metaKey) return;

    const openDialog = document.querySelector("dialog.modal[open]");
    if (openDialog) {
      if (ev.key === "Escape") {
        ev.preventDefault();
        closeModal(openDialog.id);
      }
      return;
    }

    if (window.__erpHidCapturing) {
      if (ev.key === "F2" || ev.key === "F4" || ev.key === "F8" || ev.key === "F9") {
        ev.preventDefault();
      }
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

  window.ErpUi = {
    parseDecimalToInt,
    formatCentavosArs,
    openModal,
    closeModal,
  };
})();
