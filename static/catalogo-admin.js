(() => {
  "use strict";

  document.addEventListener("click", (ev) => {
    const trigger = ev.target.closest("[data-modal-open]");
    if (!trigger) return;

    const dlgId = trigger.getAttribute("data-modal-open");
    const dlg = dlgId ? document.getElementById(dlgId) : null;
    if (!dlg) return;

    const form = dlg.querySelector("form");
    const rowTarget = trigger.getAttribute("data-row-target");
    if (form && rowTarget) {
      form.setAttribute("hx-target", rowTarget);
      if (window.htmx && typeof window.htmx.process === "function") {
        window.htmx.process(form);
      }
    }

    if (dlgId === "dlg-editar-producto" && form) {
      const setVal = (name, val) => {
        const el = form.querySelector(`[name="${name}"]`);
        if (el) el.value = val ?? "";
      };
      setVal("nombre", trigger.getAttribute("data-prod-nombre"));
      setVal("precio", trigger.getAttribute("data-prod-precio"));
      setVal("modalidad", trigger.getAttribute("data-prod-modalidad") || "UN");
      setVal("stock", trigger.getAttribute("data-prod-stock") || "0");
      setVal("stock_minimo", trigger.getAttribute("data-prod-stock-min") || "0");
      setVal("rubro_id", trigger.getAttribute("data-prod-rubro-id") || "");
      setVal("marca_id", trigger.getAttribute("data-prod-marca-id") || "");
      setVal("activo", trigger.getAttribute("data-prod-activo") || "true");
    }

    if (dlgId === "dlg-editar-codigo" && form) {
      const codEl = form.querySelector('[name="codigo"]');
      const tipoEl = form.querySelector('[name="tipo"]');
      if (codEl) codEl.value = trigger.getAttribute("data-codigo") || "";
      if (tipoEl) tipoEl.value = trigger.getAttribute("data-tipo") || "SKU";
    }
  });
})();
