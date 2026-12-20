(function (global) {
  "use strict";

  function formatAsignacionFeedback(status, payload) {
    if (status >= 200 && status < 300 && payload && typeof payload === "object") {
      if (payload.ya_asignado) {
        return {
          ok: true,
          yaAsignado: true,
          message: "Ya asignado: " + payload.nombre + " (" + payload.codigo + ")",
        };
      }
      return {
        ok: true,
        yaAsignado: false,
        message: "Asignado: " + payload.nombre + " (" + payload.codigo + ")",
      };
    }
    if (status === 404) {
      return {
        ok: false,
        yaAsignado: false,
        message: "Código no encontrado o producto inactivo.",
      };
    }
    if (status === 422) {
      return {
        ok: false,
        yaAsignado: false,
        message: "Ingresá un código válido para asignar.",
      };
    }
    return {
      ok: false,
      yaAsignado: false,
      message: "No se pudo asignar el código (HTTP " + String(status) + ").",
    };
  }

  async function submitHidScan(deps) {
    var proveedorId = deps.proveedorId;
    var input = deps.input;
    var feedback = deps.feedback;
    var fetchImpl = deps.fetchImpl;
    var onAssigned = deps.onAssigned;

    var codigo = input && typeof input.value === "string" ? input.value.trim() : "";
    if (!proveedorId || !codigo) {
      if (feedback) {
        feedback.textContent = "Seleccioná un proveedor y escaneá un código.";
      }
      if (input) {
        input.value = "";
        if (typeof input.focus === "function") input.focus();
      }
      return { ok: false, skipped: true };
    }

    try {
      var res = await fetchImpl(
        "/admin/proveedores/" + encodeURIComponent(String(proveedorId)) + "/productos/asignar-codigo",
        {
          method: "POST",
          headers: { "Content-Type": "application/json", Accept: "application/json" },
          body: JSON.stringify({ codigo: codigo }),
        }
      );
      var payload = null;
      try {
        payload = await res.json();
      } catch (_err) {
        payload = null;
      }
      var outcome = formatAsignacionFeedback(res.status, payload);
      if (feedback) {
        feedback.textContent = outcome.message;
      }
      if (outcome.ok && typeof onAssigned === "function") {
        await onAssigned(proveedorId, payload);
      }
      return outcome;
    } catch (_err) {
      if (feedback) {
        feedback.textContent = "Error de conexión al asignar el código.";
      }
      return { ok: false, networkError: true };
    } finally {
      if (input) {
        input.value = "";
        if (typeof input.focus === "function") input.focus();
      }
    }
  }

  function initProveedoresPage() {
    if (typeof document === "undefined") return;

    var dlg = document.getElementById("dlg-proveedor");
    var dlgTitle = document.getElementById("dlg-proveedor-title");
    var dlgForm = document.getElementById("dlg-proveedor-form");
    var dlgError = document.getElementById("dlg-proveedor-error");
    var btnNuevo = document.getElementById("btn-nuevo-proveedor");
    var btnCancel = document.getElementById("dlg-proveedor-cancel");

    var fieldId = document.getElementById("prov-id");
    var fieldRazon = document.getElementById("prov-razon-social");
    var fieldCuit = document.getElementById("prov-cuit");
    var fieldContacto = document.getElementById("prov-contacto-nombre");
    var fieldTelefono = document.getElementById("prov-telefono");
    var fieldEmail = document.getElementById("prov-email");
    var fieldDireccion = document.getElementById("prov-direccion");
    var fieldNotas = document.getElementById("prov-notas");

    function openDialog(data) {
      if (!dlg) return;
      if (dlgError) dlgError.textContent = "";
      if (data) {
        if (dlgTitle) dlgTitle.textContent = "Editar proveedor";
        fieldId.value = data.id || "";
        fieldRazon.value = data.razonSocial || "";
        fieldCuit.value = data.cuit || "";
        fieldContacto.value = data.contactoNombre || "";
        fieldTelefono.value = data.telefono || "";
        fieldEmail.value = data.email || "";
        fieldDireccion.value = data.direccion || "";
        fieldNotas.value = data.notas || "";
      } else {
        if (dlgTitle) dlgTitle.textContent = "Nuevo proveedor";
        fieldId.value = "";
        fieldRazon.value = "";
        fieldCuit.value = "";
        fieldContacto.value = "";
        fieldTelefono.value = "";
        fieldEmail.value = "";
        fieldDireccion.value = "";
        fieldNotas.value = "";
      }
      if (typeof dlg.showModal === "function") {
        dlg.showModal();
      }
    }

    if (btnNuevo) {
      btnNuevo.addEventListener("click", function () {
        openDialog(null);
      });
    }

    if (btnCancel && dlg) {
      btnCancel.addEventListener("click", function () {
        dlg.close();
      });
    }

    document.querySelectorAll(".js-editar-proveedor").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var row = btn.closest("tr");
        if (!row) return;
        openDialog({
          id: row.getAttribute("data-proveedor-id"),
          razonSocial: row.getAttribute("data-razon-social"),
          cuit: row.getAttribute("data-cuit"),
          telefono: row.getAttribute("data-telefono"),
          email: row.getAttribute("data-email"),
          direccion: row.getAttribute("data-direccion"),
          contactoNombre: row.getAttribute("data-contacto-nombre"),
          notas: row.getAttribute("data-notas"),
        });
      });
    });

    if (dlgForm) {
      dlgForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        if (dlgError) dlgError.textContent = "";
        var id = fieldId.value.trim();
        var payload = {
          razon_social: fieldRazon.value.trim(),
          cuit: fieldCuit.value.trim() || null,
          contacto_nombre: fieldContacto.value.trim() || null,
          telefono: fieldTelefono.value.trim() || null,
          email: fieldEmail.value.trim() || null,
          direccion: fieldDireccion.value.trim() || null,
          notas: fieldNotas.value.trim() || null,
        };
        var url = id ? "/admin/proveedores/" + encodeURIComponent(id) : "/admin/proveedores";
        var method = id ? "PUT" : "POST";
        try {
          var res = await fetch(url, {
            method: method,
            headers: { "Content-Type": "application/json", Accept: "application/json" },
            body: JSON.stringify(payload),
          });
          if (!res.ok) {
            var msg = await res.text();
            if (dlgError) dlgError.textContent = msg || "Error al guardar el proveedor.";
            return;
          }
          if (dlg && typeof dlg.close === "function") dlg.close();
          window.location.reload();
        } catch (_err) {
          if (dlgError) dlgError.textContent = "Error de red al guardar el proveedor.";
        }
      });
    }

    var selectProv = document.getElementById("hid-proveedor-select");
    var hidForm = document.getElementById("hid-asignar-form");
    var hidInput = document.getElementById("hid-codigo-input");
    var hidFeedback = document.getElementById("hid-feedback");

    function refreshProductos(provId) {
      if (!provId || !window.htmx) return;
      window.htmx.ajax("GET", "/admin/proveedores/" + encodeURIComponent(String(provId)) + "/productos", {
        target: "#proveedor-productos-lista",
        swap: "innerHTML",
      });
    }

    if (selectProv) {
      selectProv.addEventListener("change", function () {
        refreshProductos(selectProv.value);
        if (hidInput) hidInput.focus();
      });
      if (selectProv.value) {
        refreshProductos(selectProv.value);
      }
    }

    document.querySelectorAll(".js-seleccionar-hid").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var id = btn.getAttribute("data-proveedor-id");
        if (selectProv && id) {
          selectProv.value = id;
          refreshProductos(id);
        }
        if (hidInput) hidInput.focus();
      });
    });

    if (hidForm) {
      hidForm.addEventListener("submit", async function (ev) {
        ev.preventDefault();
        var provId = selectProv ? selectProv.value : "";
        await submitHidScan({
          proveedorId: provId,
          input: hidInput,
          feedback: hidFeedback,
          fetchImpl: window.fetch.bind(window),
          onAssigned: async function (id) {
            refreshProductos(id);
          },
        });
      });
    }
  }

  var api = {
    formatAsignacionFeedback: formatAsignacionFeedback,
    submitHidScan: submitHidScan,
    initProveedoresPage: initProveedoresPage,
  };

  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  } else {
    global.ProveedoresHid = api;
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", initProveedoresPage);
    } else {
      initProveedoresPage();
    }
  }
})(typeof window !== "undefined" ? window : globalThis);
